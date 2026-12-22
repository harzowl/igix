//! Deterministic player movement, camera, interaction and HUD state.

mod details;
mod ground;

pub use details::PlayerControllerAimState;

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};

use super::collision::{CollisionWorld, GroundProbe, MotionResult};
use super::motion::MotionAxes;
use super::types::{
    InteractionEvent, InteractionTarget, PlayerFrame, PlayerInput, PlayerMotionEvent,
    PlayerMotionEventKind, PlayerStance, StationaryGunView, WorldVector,
};

/// Reference logic tick duration used by fixed-step callers and tests.
pub(super) const TICK_SECONDS: f64 = 1.0 / 30.0;

/// Retail standing eye height above grounded feet in metres.
pub(super) const STANDING_EYE_HEIGHT: f64 = igix_core::STANDING_EYE_HEIGHT;

/// Retail crouched/action-locked eye height above grounded feet in metres.
pub(super) const CROUCHED_EYE_HEIGHT: f64 = igix_core::CROUCHED_EYE_HEIGHT;

/// Minimum contextual orbit distance in metres.
pub(super) const ORBIT_MIN_DISTANCE: f64 = 0.25;

/// Maximum contextual orbit distance in metres.
pub(super) const ORBIT_MAX_DISTANCE: f64 = 2.5;

/// Camera occlusion standoff in metres.
pub(super) const OCCLUSION_STANDOFF: f64 = 0.05;

/// Stationary-gun lateral view offset in metres.
pub(super) const GUN_VIEW_LATERAL: f64 = 0.2;

/// Stationary-gun forward view offset in metres.
pub(super) const GUN_VIEW_FORWARD: f64 = 0.5;

/// Maximum absolute camera pitch in degrees.
pub(super) const MAX_PITCH_DEGREES: f64 = 75.0;

/// Per-tick decay applied to accumulated weapon view-recoil offsets.
const ENGINE_WEAPON_RECOIL_DECAY: f64 = 0.9;

/// Recovered electric-fence shock lockout duration in 30 Hz ticks.
const FENCE_SHOCK_COOLDOWN_TICKS: i32 = 45;

/// Recovered retail downward acceleration in raw units per tick squared.
const FALL_ACCELERATION_RAW_PER_TICK_SQUARED: f64 = 84.741_691_589_355_47;

/// Converts raw units per tick squared to metres per second squared.
const RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED: f64 = 30.0 * 30.0 / 4096.0;

/// Recovered retail falling gravity in metres per second squared.
const FALL_GRAVITY_METRES_PER_SECOND_SQUARED: f64 =
    FALL_ACCELERATION_RAW_PER_TICK_SQUARED * RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

/// Engine-only stride distance fallback in metres.
///
/// Material footstep names come from `material.qvm`; no QVM field carries a
/// player stride distance, so this remains an explicitly labelled engine value.
const ENGINE_FOOTSTEP_DISTANCE_METRES: f64 = 1.6;

/// Player pause and electric-fence shock lockout control state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PlayerControlState {
    /// Whether gameplay is paused for free-fly/debug.
    pub(super) paused: bool,

    /// Remaining fence shock lockout ticks at 30 Hz.
    pub(super) fence_shock_cooldown_ticks: i32,
}

/// Player controller turn, movement, ground contact, health and pause state.
#[derive(Debug, bon::Builder)]
#[builder(start_fn = new)]
pub struct PlayerControllerMotionState {
    /// Horizontal facing yaw in degrees.
    #[builder(start_fn)]
    pub(super) yaw_degrees: f64,

    /// Vertical look pitch in degrees.
    #[builder(skip = 0.0)]
    pub(super) pitch_degrees: f64,

    /// Vertical velocity component in metres per second.
    #[builder(skip = 0.0)]
    vertical_velocity: f64,

    /// Previous tick jump input for edge-triggered jumping.
    #[builder(skip = false)]
    jump_held: bool,

    /// Whether feet touch ground support.
    #[builder(skip = true)]
    on_ground: bool,

    /// Collision material identifier under the grounded feet, or `-1` when unknown.
    #[builder(skip = -1)]
    ground_material: i16,

    /// Distance accumulated toward the next grounded footstep.
    #[builder(skip = 0.0)]
    step_distance: f64,

    /// Monotonic grounded step counter selecting material footstep slots.
    #[builder(skip = 0)]
    step_counter: u64,

    /// Pending footstep and landing events for the active frame.
    #[builder(skip = Vec::new())]
    pending_motion_events: Vec<PlayerMotionEvent>,

    /// Current health value in game units clamped to zero through max health.
    #[builder(skip = 1.0)]
    pub(super) health: f32,

    /// Maximum health value used to clamp damage and healing.
    #[builder(skip = 1.0)]
    pub(super) max_health: f32,

    /// Pause and electric-fence shock lockout control state.
    #[builder(skip = PlayerControlState::default())]
    pub(super) control: PlayerControlState,
}

impl Default for PlayerControllerMotionState {
    fn default() -> Self {
        Self::new(0.0).build()
    }
}

/// Deterministic first-person player controller.
#[derive(Debug, bon::Builder)]
#[builder(start_fn = new)]
pub struct PlayerController {
    /// Feet world position in metres.
    #[builder(start_fn)]
    pub(super) position: WorldVector,

    /// Player controller turn, movement, ground contact, health and pause state.
    #[builder(default)]
    pub(super) motion_state: PlayerControllerMotionState,

    /// Persistent horizontal velocity in metres per second while airborne.
    #[builder(skip = WorldVector::ZERO)]
    air_velocity: WorldVector,

    /// Body stance derived from crouch input and ground contact.
    #[builder(skip = PlayerStance::Standing)]
    pub(super) stance: PlayerStance,

    /// Stationary-gun view, target and aim progress state for the player controller.
    #[builder(default)]
    pub(super) aim_state: PlayerControllerAimState,
}

impl PlayerController {
    /// Applies look input deltas and clamps pitch to the retail limit.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        self.motion_state.yaw_degrees =
            (self.motion_state.yaw_degrees + yaw_delta).rem_euclid(360.0);
        self.motion_state.pitch_degrees = (self.motion_state.pitch_degrees + pitch_delta)
            .clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES);
    }

    /// Applies one tick of weapon recoil accumulation and decay.
    ///
    /// The recovered human weapon update adds the fired recoil offset and
    /// multiplies both accumulated view offsets by `0.9` every tick, including
    /// ticks with no shot. Passing zero offsets therefore performs the decay.
    pub(crate) fn apply_weapon_recoil(&mut self, pitch_delta_degrees: f64, yaw_delta_degrees: f64) {
        let pitch = if pitch_delta_degrees.is_finite() {
            pitch_delta_degrees
        } else {
            0.0
        };
        let yaw = if yaw_delta_degrees.is_finite() {
            yaw_delta_degrees
        } else {
            0.0
        };

        self.aim_state.recoil_pitch_degrees =
            (self.aim_state.recoil_pitch_degrees + pitch) * ENGINE_WEAPON_RECOIL_DECAY;
        self.aim_state.recoil_yaw_degrees =
            (self.aim_state.recoil_yaw_degrees + yaw) * ENGINE_WEAPON_RECOIL_DECAY;

        if !self.motion_state.control.paused {
            self.aim_state.paused_frame = None;
        }
    }

    /// Advances recovered action-state `0x2c` view-model aim offsets by one step.
    ///
    /// The horizontal offset approaches the loaded low distance toward the
    /// active strafe direction and returns to zero when no strafe input is
    /// held. While crouched, the vertical offset approaches the loaded high
    /// distance when forward is held and returns to zero otherwise. Each
    /// 30 Hz tick moves by `distance / truncated_tick_count` metres.
    fn update_view_model_aim_offsets(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        delta_seconds: f64,
    ) {
        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let low = general.view_model_lateral_offset_metres();
        let high = general.view_model_vertical_offset_metres();
        let divisor = f64::from(general.view_model_offset_tick_count());
        let lateral_target = if input.right {
            low
        } else if input.left {
            -low
        } else {
            0.0
        };
        let lateral_step = low / divisor * ticks;
        let vertical_target = if self.stance == PlayerStance::Crouched && input.forward {
            high
        } else {
            0.0
        };
        let vertical_step = high / divisor * ticks;

        self.aim_state.view_model_lateral_offset_metres = approach_aim_offset(
            self.aim_state.view_model_lateral_offset_metres,
            lateral_step,
            lateral_target,
        );

        if self.stance == PlayerStance::Crouched {
            self.aim_state.view_model_vertical_offset_metres = approach_aim_offset(
                self.aim_state.view_model_vertical_offset_metres,
                vertical_step,
                vertical_target,
            );
        }
    }

    /// Applies one electric fence shock with the recovered 45-tick lockout.
    ///
    /// Returns `true` only when the shock fired and health or lockout changed;
    /// calls during the lockout are ignored.
    pub(crate) fn apply_fence_shock(&mut self, damage_scale: f32) -> bool {
        if self.motion_state.control.fence_shock_cooldown_ticks > 0 {
            return false;
        }

        self.motion_state.control.fence_shock_cooldown_ticks = FENCE_SHOCK_COOLDOWN_TICKS;
        self.apply_damage(damage_scale);

        true
    }

    /// Returns the effective camera pitch including accumulated recoil.
    pub(super) fn effective_pitch_degrees(&self) -> f64 {
        (self.motion_state.pitch_degrees + self.aim_state.recoil_pitch_degrees)
            .clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES)
    }

    /// Returns the effective camera yaw including accumulated recoil.
    pub(super) fn effective_yaw_degrees(&self) -> f64 {
        self.motion_state.yaw_degrees + self.aim_state.recoil_yaw_degrees
    }

    /// Returns the current feet position.
    #[must_use]
    pub fn position(&self) -> WorldVector {
        self.position
    }

    /// Returns the monotonic grounded footstep slot counter.
    #[must_use]
    pub fn step_counter(&self) -> u64 {
        self.motion_state.step_counter
    }

    /// Returns the collision material identifier under the grounded feet.
    #[must_use]
    pub fn ground_material(&self) -> i16 {
        self.motion_state.ground_material
    }

    /// Returns the stance derived for the latest tick.
    #[must_use]
    pub fn stance(&self) -> PlayerStance {
        self.stance
    }

    /// Returns current/maximum health as a ratio.
    #[must_use]
    pub fn health(&self) -> f32 {
        self.motion_state.health
    }

    /// Sets the authored maximum health and fills it to full.
    pub fn set_max_health(&mut self, max_health: f32) {
        if max_health.is_finite() && max_health > 0.0 {
            self.motion_state.max_health = max_health;
            self.motion_state.health = max_health;
        }
    }

    /// Returns current health as a fraction of the maximum threshold.
    #[must_use]
    pub fn health_ratio(&self) -> f32 {
        let max_health = self.motion_state.max_health;

        if max_health > 0.0 {
            (self.motion_state.health / max_health).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Sets the current health value, clamped to 0..=max.
    pub fn set_health(&mut self, health: f32) {
        self.motion_state.health = health.clamp(0.0, self.motion_state.max_health);
    }

    /// Restores a fraction of maximum health, clamped to full health.
    pub fn heal_fraction(&mut self, fraction: f32) {
        if fraction.is_finite() && fraction > 0.0 {
            self.set_health(self.motion_state.health + self.motion_state.max_health * fraction);
        }
    }

    /// Applies non-negative authored damage to current health.
    pub fn apply_damage(&mut self, damage: f32) {
        if damage.is_finite() && damage > 0.0 {
            self.set_health(self.motion_state.health - damage);
        }
    }

    /// Pauses or resumes gameplay, preserving the last frame while paused.
    pub fn set_paused(&mut self, paused: bool) {
        self.motion_state.control.paused = paused;
        self.aim_state.paused_frame = None;
    }

    /// Reports whether gameplay is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.motion_state.control.paused
    }

    /// Mounts or detaches the stationary-gun view override.
    pub fn set_stationary_gun_view(&mut self, view: Option<StationaryGunView>) {
        self.aim_state.gun_view = view;
    }

    /// Places the player's feet on the highest support below the current position.
    pub fn settle_on_ground(&mut self, world: &CollisionWorld) {
        let probe = GroundProbe::probe(self.position, self.stance == PlayerStance::Crouched, world);

        if let Some(ground_y) = probe.ground_y {
            self.apply_ground_contact(self.position.x, self.position.z, ground_y, probe.material);
        }
    }

    /// Advances one reference fixed-step gameplay tick.
    pub fn step(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
    ) -> PlayerFrame {
        self.step_delta(input, general, locomotion, targets, world, TICK_SECONDS)
    }

    /// Advances movement, interaction and camera by a real frame delta.
    pub fn step_delta(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
        delta_seconds: f64,
    ) -> PlayerFrame {
        if self.motion_state.control.paused {
            return self
                .aim_state
                .paused_frame
                .clone()
                .unwrap_or_else(|| self.frame(Vec::new(), Vec::new(), world));
        }

        if let Some(gun) = self.aim_state.gun_view {
            let frame = self.gun_frame(gun, world);

            self.aim_state.paused_frame = Some(frame.clone());

            return frame;
        }

        let delta_seconds = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        self.motion_state.pending_motion_events.clear();

        if delta_seconds > 0.0 {
            self.move_body(input, general, locomotion, world, delta_seconds);
            self.update_stance(input);
            self.update_view_model_aim_offsets(input, general, delta_seconds);

            if self.motion_state.control.fence_shock_cooldown_ticks > 0 {
                self.motion_state.control.fence_shock_cooldown_ticks -= 1;
            }
        }

        let events = self.update_interaction(input, targets, world, delta_seconds);
        let motion_events = std::mem::take(&mut self.motion_state.pending_motion_events);
        let frame = self.frame(events, motion_events, world);

        self.aim_state.paused_frame = Some(frame.clone());

        frame
    }

    /// Moves the body using input axes, jump, gravity and collision.
    fn move_body(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        world: &CollisionWorld,
        delta_seconds: f64,
    ) {
        let axes = MotionAxes::from_input(self.motion_state.yaw_degrees, input);
        let jumping = input.jump
            && !self.motion_state.jump_held
            && self.motion_state.on_ground
            && self.stance != PlayerStance::Crouched;
        self.motion_state.jump_held = input.jump;

        if self.motion_state.on_ground && !jumping {
            let crouched = input.crouch || self.stance == PlayerStance::Crouched;
            let velocity = WorldVector::ground_velocity(locomotion, general, crouched, &axes);

            self.air_velocity = WorldVector::ZERO;
            self.motion_state.vertical_velocity -=
                FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

            let delta = velocity.flight_delta(self.motion_state.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world, general);

            if !self.motion_state.on_ground {
                self.air_velocity = velocity;
            }

            return;
        }

        if jumping {
            self.air_velocity = WorldVector::jump_seed_velocity(general, locomotion, &axes);
            self.motion_state.vertical_velocity = general.jump_speed_metres_per_second();
            self.motion_state.on_ground = false;

            let delta = self
                .air_velocity
                .flight_delta(self.motion_state.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world, general);

            return;
        }

        self.air_move(general, &axes, delta_seconds, world);
    }

    /// Advances persistent airborne velocity with gravity and input acceleration.
    fn air_move(
        &mut self,
        general: &HumanPlayerGeneral,
        axes: &MotionAxes,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) {
        self.motion_state.vertical_velocity -=
            FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

        let acceleration = general.air_acceleration_metres_per_second_squared();
        let input = axes
            .forward
            .scale(f64::from(axes.forward_axis) * acceleration)
            .offset_by(axes.right.scale(f64::from(axes.side_axis) * acceleration));

        self.air_velocity = self.air_velocity.offset_by(input.scale(delta_seconds));

        let delta = self
            .air_velocity
            .flight_delta(self.motion_state.vertical_velocity, delta_seconds);

        self.integrate_motion(delta, world, general);
    }

    /// Applies one swept motion delta and resolves ground contact.
    fn integrate_motion(
        &mut self,
        delta: WorldVector,
        world: &CollisionWorld,
        general: &HumanPlayerGeneral,
    ) {
        let was_grounded = self.motion_state.on_ground;
        let previous = self.position;
        let desired = self.position.offset_by(delta);
        let motion = MotionResult::resolve(
            self.position,
            desired,
            self.stance == PlayerStance::Crouched,
            self.motion_state.on_ground,
            world,
        );

        self.apply_ground_probe(motion, world, general);

        let moved = self.position.minus(previous).horizontal_length();

        if was_grounded && self.motion_state.on_ground && moved.is_finite() {
            self.motion_state.step_distance += moved;

            while self.motion_state.step_distance >= ENGINE_FOOTSTEP_DISTANCE_METRES {
                self.motion_state.step_distance -= ENGINE_FOOTSTEP_DISTANCE_METRES;
                self.motion_state.step_counter = self.motion_state.step_counter.wrapping_add(1);
                self.push_motion_event(PlayerMotionEventKind::Footstep {
                    crouched: self.stance == PlayerStance::Crouched,
                });
            }
        }
    }

    /// Queues one footstep or landing motion event for the current player state.
    fn push_motion_event(&mut self, kind: PlayerMotionEventKind) {
        let position = self.position;
        let material = self.motion_state.ground_material;

        self.motion_state
            .pending_motion_events
            .push(PlayerMotionEvent {
                position,
                material,
                kind,
            });
    }

    /// Updates stance from crouch input and grounded state.
    fn update_stance(&mut self, input: &PlayerInput) {
        self.stance = if !self.motion_state.on_ground {
            PlayerStance::Falling
        } else if input.crouch {
            PlayerStance::Crouched
        } else {
            PlayerStance::Standing
        };
    }

    /// Updates view-cone interaction detection, hold progress and completion.
    fn update_interaction(
        &mut self,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        _world: &CollisionWorld,
        delta_seconds: f64,
    ) -> Vec<InteractionEvent> {
        let mut events = Vec::new();
        let eye = self.eye_position();
        let direction = self.look_direction();
        let candidate = InteractionTarget::nearest(eye, direction, targets);

        if !input.interact {
            self.aim_state.active_target = candidate;
            self.aim_state.progress_seconds = 0.0;

            return events;
        }

        let Some(target) = candidate else {
            self.aim_state.active_target = None;
            self.aim_state.progress_seconds = 0.0;

            return events;
        };

        let same = self
            .aim_state
            .active_target
            .as_ref()
            .is_some_and(|active| active.task_id == target.task_id);

        if !same {
            self.aim_state.progress_seconds = 0.0;
        }

        self.aim_state.active_target = Some(target.clone());
        self.aim_state.progress_seconds += delta_seconds;

        if self.aim_state.progress_seconds >= target.duration_seconds {
            events.push(InteractionEvent {
                task_id: target.task_id,
                prompt_key: target.prompt_key.clone(),
            });
            self.aim_state.progress_seconds = 0.0;
        }

        events
    }
}

/// Moves one view-model aim offset toward a target without overshooting.
fn approach_aim_offset(value: f64, step: f64, target: f64) -> f64 {
    if value > target {
        (value - step).max(target)
    } else if value < target {
        (value + step).min(target)
    } else {
        value
    }
}
