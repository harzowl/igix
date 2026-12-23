//! Loaded `TASKTYPE_AISTATIONARYGUN` tracking kinematics.

use igix_core::RenderPosition;
use igix_mission::{MagicObjectParameters, OrientationAngles};

use crate::geometry::{SceneRotation, SceneTransform};

use super::sample_motion::wrap_angle;
use super::vehicle_runtime::{SIMULATION_HZ, WorldSoundState};

/// Maximum aiming error that keeps the turret movement loop sound active.
const AIM_SOUND_THRESHOLD_RADIANS: f32 = 2.0_f32.to_radians();

/// Live state for one loaded AI stationary gun attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGunState {
    /// Placement index of the rotating gun model.
    pub placement_index: usize,

    /// Raw mission task index owning the gun holder.
    pub raw_task_index: usize,

    /// Current yaw angle in degrees relative to the initial pose.
    pub yaw_degrees: f32,

    /// Current pitch angle in degrees relative to the initial pose.
    pub pitch_degrees: f32,

    /// Authored absolute yaw limit in degrees.
    pub yaw_limit_degrees: f32,

    /// Authored signed lower pitch bound in degrees.
    pub min_pitch_degrees: f32,

    /// Authored signed upper pitch bound in degrees.
    pub max_pitch_degrees: f32,

    /// Authored yaw speed in degrees per second.
    pub yaw_speed_degrees_per_second: f32,

    /// Authored pitch speed in degrees per second.
    pub pitch_speed_degrees_per_second: f32,

    /// Authored turret movement loop sound definition name.
    pub sound_name: String,

    /// Whether the movement loop sound is active for the current error.
    pub sound_active: bool,

    /// Live loaded-ammo and firing state for this AI stationary gun.
    pub firing: AiGunFiringState,
}

/// Live loaded-ammo and firing state for one AI stationary gun.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGunFiringState {
    /// Remaining loaded rounds for this AI stationary gun.
    pub ammo_remaining: i32,

    /// Whether the gun fired during the latest 30 Hz tick.
    pub fired_this_tick: bool,

    /// Accumulated per-fire return rotation in degrees.
    pub recoil_degrees: f32,
}

/// Immutable authored aiming configuration for one AI stationary gun.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AiGunConfig {
    /// Maximum absolute yaw deviation in radians.
    yaw_limit: f32,

    /// Signed lower pitch bound in radians.
    pitch_min: f32,

    /// Signed upper pitch bound in radians.
    pitch_max: f32,

    /// Yaw speed in radians per second.
    yaw_speed: f32,

    /// Pitch speed in radians per second.
    pitch_speed: f32,

    /// Authored turret movement loop sound definition name.
    sound_name: String,

    /// Authored weapon pickup round count.
    ammo_capacity: i32,

    /// Per-fire extra rotation step in radians.
    return_step: f32,

    /// Minimum target distance required before firing, in metres.
    return_scale: f32,
}

impl AiGunConfig {
    /// Converts one validated magic-object behavior into aiming configuration.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::AiStationaryGun {
            yaw_limit_degrees,
            max_up_degrees,
            max_down_degrees,
            pitch_speed_degrees_per_second,
            yaw_speed_degrees_per_second,
            sound_name,
            range,
            return_speed,
            return_scale,
            ..
        } = behavior
        else {
            return None;
        };

        let valid = yaw_limit_degrees.is_finite()
            && *yaw_limit_degrees >= 0.0
            && max_up_degrees.is_finite()
            && max_down_degrees.is_finite()
            && max_down_degrees <= max_up_degrees
            && pitch_speed_degrees_per_second.is_finite()
            && *pitch_speed_degrees_per_second >= 0.0
            && yaw_speed_degrees_per_second.is_finite()
            && *yaw_speed_degrees_per_second >= 0.0
            && *range >= 0
            && return_speed.is_finite()
            && *return_speed >= 0.0
            && return_scale.is_finite()
            && *return_scale >= 0.0;

        if !valid {
            return None;
        }

        let yaw_limit = if *yaw_limit_degrees > 360.0 {
            std::f32::consts::PI
        } else {
            yaw_limit_degrees.to_radians()
        };

        Some(Self {
            yaw_limit,
            pitch_min: max_down_degrees.to_radians(),
            pitch_max: max_up_degrees.to_radians(),
            yaw_speed: yaw_speed_degrees_per_second.to_radians(),
            pitch_speed: pitch_speed_degrees_per_second.to_radians(),
            sound_name: sound_name.clone(),
            ammo_capacity: *range,
            return_step: return_speed.to_radians() / SIMULATION_HZ,
            return_scale: *return_scale,
        })
    }
}

/// Clamped yaw and pitch aim targets in radians.
struct AimTargets {
    /// Target yaw deviation from the initial pose.
    yaw: f32,

    /// Target pitch relative to the initial pose.
    pitch: f32,
}

/// Mutable per-gun aiming state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
struct AiGunMotion {
    /// Authored aiming configuration.
    config: AiGunConfig,

    /// Initial world yaw in radians.
    initial_yaw: f32,

    /// Current render-interpolated yaw in radians.
    yaw: f32,

    /// Previous fixed-tick yaw in radians.
    previous_yaw: f32,

    /// Current pitch in radians.
    pitch: f32,

    /// Previous fixed-tick pitch in radians.
    previous_pitch: f32,

    /// Whether the movement loop sound is active.
    sound_active: bool,

    /// Remaining loaded rounds.
    ammo_remaining: i32,

    /// Whether the latest tick fired.
    fired_this_tick: bool,

    /// Accumulated return rotation in radians.
    recoil: f32,
}

impl AiGunMotion {
    /// Builds idle aiming state facing the authored initial orientation.
    fn new(config: AiGunConfig, initial: SceneTransform) -> Self {
        let initial_yaw =
            super::ForwardAxes::from_transform(initial).map_or(0.0, |axes| (-axes.z).atan2(axes.x));
        let ammo_remaining = config.ammo_capacity;

        Self {
            config,
            initial_yaw,
            yaw: 0.0,
            previous_yaw: 0.0,
            pitch: 0.0,
            previous_pitch: 0.0,
            sound_active: false,
            ammo_remaining,
            fired_this_tick: false,
            recoil: 0.0,
        }
    }

    /// Restores the authored rest pose and inactive sound state.
    fn reset(&mut self) {
        self.yaw = 0.0;
        self.previous_yaw = 0.0;
        self.pitch = 0.0;
        self.previous_pitch = 0.0;
        self.sound_active = false;
        self.ammo_remaining = self.config.ammo_capacity;
        self.fired_this_tick = false;
        self.recoil = 0.0;
    }

    /// Advances one fixed 30 Hz aiming tick toward an optional viewer target.
    fn advance_tick(&mut self, initial: SceneTransform, viewer: Option<RenderPosition>) {
        self.previous_yaw = self.yaw;
        self.previous_pitch = self.pitch;

        let targets = viewer.map_or(
            AimTargets {
                yaw: 0.0,
                pitch: 0.0,
            },
            |target| self.aim_targets(initial, target),
        );

        self.yaw = move_toward(self.yaw, targets.yaw, self.config.yaw_speed / SIMULATION_HZ);
        self.pitch = move_toward(
            self.pitch,
            targets.pitch,
            self.config.pitch_speed / SIMULATION_HZ,
        );
        self.pitch = self
            .pitch
            .clamp(self.config.pitch_min, self.config.pitch_max);
        self.sound_active = (self.yaw - targets.yaw).abs() > AIM_SOUND_THRESHOLD_RADIANS
            || (self.pitch - targets.pitch).abs() > AIM_SOUND_THRESHOLD_RADIANS;

        let aligned = viewer.is_some_and(|target| {
            let distance =
                (target.x - initial.translation.x).hypot(target.z - initial.translation.z);

            (self.yaw - targets.yaw).abs() < 0.087_266_47
                && (self.pitch - targets.pitch).abs() < 0.087_266_47
                && distance > self.config.return_scale
        });

        self.fired_this_tick = aligned && self.ammo_remaining > 0;

        if self.fired_this_tick {
            self.ammo_remaining -= 1;
            self.recoil += self.config.return_step;
        }
    }

    /// Computes clamped yaw and pitch targets toward the viewer.
    fn aim_targets(&self, initial: SceneTransform, viewer: RenderPosition) -> AimTargets {
        let delta_x = viewer.x - initial.translation.x;
        let delta_y = viewer.y - initial.translation.y;
        let delta_z = viewer.z - initial.translation.z;
        let horizontal = delta_x.hypot(delta_z);
        let yaw_target = if horizontal > 1.0e-4 && self.config.yaw_limit > 0.0 {
            let world_yaw = (-delta_z).atan2(delta_x);
            let delta = wrap_angle(world_yaw - self.initial_yaw);

            delta.clamp(-self.config.yaw_limit, self.config.yaw_limit)
        } else {
            0.0
        };
        let pitch_target = if horizontal > 1.0e-4 || delta_y.abs() > 1.0e-4 {
            delta_y.atan2(horizontal)
        } else {
            0.0
        };

        AimTargets {
            yaw: yaw_target,
            pitch: pitch_target.clamp(self.config.pitch_min, self.config.pitch_max),
        }
    }

    /// Builds the render-interpolated gun rotation around its initial pose.
    fn local_pose(&self, initial: SceneTransform, alpha: f32) -> SceneTransform {
        let alpha = alpha.clamp(0.0, 1.0);
        let yaw = lerp_angle(self.previous_yaw, self.yaw, alpha);
        let pitch = self.previous_pitch + (self.pitch - self.previous_pitch) * alpha;
        let yaw_turn = SceneRotation::from_raw_angles(OrientationAngles::yaw(yaw));
        let pitch_turn = SceneRotation::pitch(pitch);
        let recoil_turn = SceneRotation::from_raw_angles(OrientationAngles::yaw(self.recoil));

        SceneTransform {
            translation: initial.translation,
            rotation: yaw_turn
                .combined(pitch_turn)
                .combined(recoil_turn)
                .combined(initial.rotation),
        }
    }

    /// Builds one public state snapshot for this gun.
    fn snapshot(&self, placement_index: usize, raw_task_index: usize) -> AiGunState {
        AiGunState {
            placement_index,
            raw_task_index,
            yaw_degrees: self.yaw.to_degrees(),
            pitch_degrees: self.pitch.to_degrees(),
            yaw_limit_degrees: self.config.yaw_limit.to_degrees(),
            min_pitch_degrees: self.config.pitch_min.to_degrees(),
            max_pitch_degrees: self.config.pitch_max.to_degrees(),
            yaw_speed_degrees_per_second: self.config.yaw_speed.to_degrees(),
            pitch_speed_degrees_per_second: self.config.pitch_speed.to_degrees(),
            sound_name: self.config.sound_name.clone(),
            sound_active: self.sound_active,
            firing: AiGunFiringState {
                ammo_remaining: self.ammo_remaining,
                fired_this_tick: self.fired_this_tick,
                recoil_degrees: self.recoil.to_degrees(),
            },
        }
    }
}

/// Runtime AI gun placement and mutable aiming state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AiGunInstance {
    /// Dynamic placement index of the gun attachment.
    pub(super) placement_index: usize,

    /// Raw mission task index owning the gun holder.
    pub(super) raw_task_index: usize,

    /// Authored initial gun transform.
    initial: SceneTransform,

    /// Mutable aiming state.
    motion: AiGunMotion,

    /// Whether every ancestor `ConditionalContainer` currently enables the gun task.
    pub(super) container_enabled: bool,
}

impl AiGunInstance {
    /// Builds one runtime gun instance from its placement base transform.
    pub(super) fn new(
        placement_index: usize,
        raw_task_index: usize,
        initial: SceneTransform,
        config: AiGunConfig,
    ) -> Self {
        Self {
            placement_index,
            raw_task_index,
            initial,
            motion: AiGunMotion::new(config, initial),
            container_enabled: true,
        }
    }

    /// Restores the authored initial pose and aiming state.
    pub(super) fn reset(&mut self) {
        self.motion.reset();
        self.container_enabled = true;
    }

    /// Advances one fixed 30 Hz aiming tick toward an optional viewer target.
    pub(super) fn advance_tick(&mut self, viewer: Option<RenderPosition>) {
        if !self.container_enabled {
            return;
        }

        self.motion.advance_tick(self.initial, viewer);
    }

    /// Builds the render-interpolated gun transform.
    pub(super) fn local_pose(&self, alpha: f32) -> SceneTransform {
        self.motion.local_pose(self.initial, alpha)
    }

    /// Builds one public state snapshot for this gun.
    pub(super) fn snapshot(&self) -> AiGunState {
        self.motion
            .snapshot(self.placement_index, self.raw_task_index)
    }

    /// Builds one host sound source state for the movement loop.
    pub(super) fn sound_state(&self) -> Option<WorldSoundState> {
        let sound_name = self.motion.config.sound_name.trim();

        if !self.container_enabled || sound_name.is_empty() || !self.motion.sound_active {
            return None;
        }

        Some(WorldSoundState {
            placement_index: self.placement_index,
            raw_task_index: self.raw_task_index,
            sound_name: sound_name.to_owned(),
            position: self.initial.translation,
            orientation: None,
            active: true,
            parameters: Vec::new(),
        })
    }
}

/// Moves one angle toward a target by at most one fixed step.
fn move_toward(current: f32, target: f32, step: f32) -> f32 {
    let delta = target - current;

    if step <= 0.0 || delta.abs() <= step {
        target
    } else {
        current + delta.signum() * step
    }
}

/// Interpolates angles along the shortest wrapped arc.
fn lerp_angle(previous: f32, current: f32, alpha: f32) -> f32 {
    let delta = wrap_angle(current - previous);

    previous + delta * alpha
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_mission::MagicObjectParameters;

    /// Builds one render-local identity transform at the origin.
    fn identity() -> SceneTransform {
        SceneTransform {
            translation: RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: SceneRotation::identity(),
        }
    }

    /// Builds one AI gun magic behavior with authored aiming values.
    fn magic(
        yaw: f32,
        up: f32,
        down: f32,
        pitch_speed: f32,
        yaw_speed: f32,
    ) -> MagicObjectParameters {
        MagicObjectParameters::AiStationaryGun {
            child_model: "456_13_1".to_owned(),
            yaw_limit_degrees: yaw,
            max_up_degrees: up,
            max_down_degrees: down,
            range: 10000,
            pitch_speed_degrees_per_second: pitch_speed,
            yaw_speed_degrees_per_second: yaw_speed,
            sound_name: "tank_turret".to_owned(),
            return_speed: 0.0,
            return_scale: 0.0,
        }
    }

    #[test]
    fn ai_gun_config_rejects_non_finite_or_inverted_limits() {
        assert!(AiGunConfig::from_magic(&magic(90.0, -20.0, -10.0, 30.0, 30.0)).is_none());
        assert!(AiGunConfig::from_magic(&magic(90.0, 20.0, -10.0, -1.0, 30.0)).is_none());
        assert!(AiGunConfig::from_magic(&magic(90.0, 20.0, -10.0, 30.0, 30.0)).is_some());
    }

    #[test]
    fn ai_gun_limits_rates_and_sound_follow_loaded_values() {
        let config = AiGunConfig::from_magic(&magic(30.0, 10.0, -10.0, 30.0, 60.0))
            .expect("valid AI gun config");
        let initial = identity();
        let mut motion = AiGunMotion::new(config, initial);
        let viewer = RenderPosition {
            x: 0.0,
            y: 5.0,
            z: -5.0,
        };

        motion.advance_tick(initial, Some(viewer));

        assert!((motion.yaw.to_degrees() - 2.0).abs() < 1.0e-3);
        assert!((motion.pitch.to_degrees() - 1.0).abs() < 1.0e-3);
        assert!(motion.sound_active);

        for _ in 0..30 {
            motion.advance_tick(initial, Some(viewer));
        }

        assert!((motion.yaw.to_degrees() - 30.0).abs() < 1.0e-3);
        assert!((motion.pitch.to_degrees() - 10.0).abs() < 1.0e-3);
        assert!(!motion.sound_active);
    }

    /// Builds one loaded AI gun instance for aiming snapshot tests.
    fn sample_gun_instance() -> AiGunInstance {
        let config = AiGunConfig::from_magic(&magic(361.0, -10.0, -90.0, 30.0, 60.0))
            .expect("valid AI gun config");

        AiGunInstance::new(9, 4, identity(), config)
    }

    /// Builds one viewer target at a chosen horizontal offset.
    fn gun_viewer(x: f32) -> RenderPosition {
        RenderPosition { x, y: 0.0, z: -5.0 }
    }

    #[test]
    fn ai_gun_snapshot_exposes_authored_limits_and_interpolated_pose() {
        let mut instance = sample_gun_instance();
        instance.advance_tick(Some(gun_viewer(0.0)));

        let state = instance.snapshot();

        assert_eq!(state.placement_index, 9);
        assert_eq!(state.raw_task_index, 4);
        assert_eq!(state.sound_name, "tank_turret");
        assert_eq!(state.yaw_limit_degrees, 180.0);
        assert_eq!(state.min_pitch_degrees, -90.0);
        assert_eq!(state.max_pitch_degrees, -10.0);
        assert_eq!(state.pitch_degrees, -10.0);
        assert_ne!(instance.local_pose(1.0).rotation, identity().rotation);
        assert_eq!(instance.local_pose(1.0).translation, identity().translation);
    }

    #[test]
    fn hidden_ai_gun_pauses_aim_and_omits_sound_state() {
        let mut instance = sample_gun_instance();
        instance.advance_tick(Some(gun_viewer(0.0)));
        assert!(instance.sound_state().is_some());

        let pose = instance.local_pose(1.0);
        instance.container_enabled = false;
        instance.advance_tick(Some(gun_viewer(5.0)));

        assert_eq!(instance.local_pose(1.0), pose);
        assert!(instance.sound_state().is_none());
    }

    #[test]
    fn ai_gun_fires_consumes_authored_ammo_and_applies_return_speed() {
        let config = AiGunConfig::from_magic(&MagicObjectParameters::AiStationaryGun {
            child_model: "700_12_1".to_owned(),
            yaw_limit_degrees: 90.0,
            max_up_degrees: 30.0,
            max_down_degrees: -30.0,
            range: 2,
            pitch_speed_degrees_per_second: 30.0,
            yaw_speed_degrees_per_second: 30.0,
            sound_name: "tank_turret".to_owned(),
            return_speed: 60.0,
            return_scale: 1.0,
        })
        .expect("valid firing config");
        let initial = identity();
        let mut motion = AiGunMotion::new(config, initial);
        let near = RenderPosition {
            x: 0.5,
            y: 0.0,
            z: 0.0,
        };
        let far = RenderPosition {
            x: 5.0,
            y: 0.0,
            z: 0.0,
        };

        motion.advance_tick(initial, Some(near));
        assert!(!motion.fired_this_tick);
        assert_eq!(motion.ammo_remaining, 2);
        motion.advance_tick(initial, Some(far));
        assert!(motion.fired_this_tick);
        assert_eq!(motion.ammo_remaining, 1);
        assert!(motion.recoil > 0.0);
        motion.advance_tick(initial, Some(far));
        motion.advance_tick(initial, Some(far));
        assert_eq!(motion.ammo_remaining, 0);
        assert!(!motion.fired_this_tick);
    }
}
