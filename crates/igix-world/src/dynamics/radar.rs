//! Loaded `TASKTYPE_RADARDISH` sweep kinematics.

use igix_mission::MagicObjectParameters;

use crate::geometry::{RawAxis, SceneTransform};

use super::vehicle_runtime::{SIMULATION_HZ, WorldSoundState};

/// Live state for one loaded radar dish placement.
#[derive(Debug, Clone, PartialEq)]
pub struct RadarDishState {
    /// Placement index of the animated dish model.
    pub placement_index: usize,

    /// Raw mission task index owning the dish attachment.
    pub raw_task_index: usize,

    /// Authored looped sweep sound definition name.
    pub sound_name: String,

    /// Authored sweep rate in degrees per second.
    pub rate_degrees_per_second: f32,

    /// Authored sweep rate change in degrees per second squared.
    pub acceleration_degrees_per_second_squared: f32,

    /// Current target sweep rate in degrees per second.
    pub target_rate_degrees_per_second: f32,

    /// Current sweep rate in degrees per second.
    pub current_rate_degrees_per_second: f32,

    /// Accumulated raw-Z sweep angle in degrees.
    pub angle_degrees: f32,

    /// Normalized sweep rate passed to sound parameter slot zero.
    pub sound_parameter: f32,
}

/// Immutable authored sweep configuration for one radar dish.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RadarDishConfig {
    /// Authored looped sweep sound definition name.
    sound_name: String,

    /// Authored sweep rate in degrees per second.
    rate_degrees_per_second: f32,

    /// Authored sweep rate change in degrees per second squared.
    acceleration_degrees_per_second_squared: f32,
}

impl RadarDishConfig {
    /// Converts one validated magic-object behavior into radar dish kinematics.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::RadarDish {
            sound_name,
            rate_degrees_per_second,
            acceleration_degrees_per_second_squared,
        } = behavior
        else {
            return None;
        };

        if !rate_degrees_per_second.is_finite()
            || *rate_degrees_per_second <= 0.0
            || !acceleration_degrees_per_second_squared.is_finite()
            || *acceleration_degrees_per_second_squared < 0.0
        {
            return None;
        }

        Some(Self {
            sound_name: sound_name.clone(),
            rate_degrees_per_second: *rate_degrees_per_second,
            acceleration_degrees_per_second_squared: *acceleration_degrees_per_second_squared,
        })
    }
}

/// Mutable per-dish sweep state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RadarDishMotion {
    /// Authored sweep configuration.
    config: RadarDishConfig,

    /// Current target sweep rate in degrees per second.
    target_rate: f32,

    /// Current sweep rate in degrees per second.
    current_rate: f32,

    /// Accumulated raw-Z sweep angle in degrees.
    angle_degrees: f32,

    /// Previous fixed-tick sweep angle for render interpolation.
    previous_angle_degrees: f32,
}

impl RadarDishMotion {
    /// Builds initial dish state with authored rate active at zero angle.
    pub(super) fn new(config: RadarDishConfig) -> Self {
        let rate = config.rate_degrees_per_second;

        Self {
            config,
            target_rate: rate,
            current_rate: rate,
            angle_degrees: 0.0,
            previous_angle_degrees: 0.0,
        }
    }

    /// Restores the initial authored sweep state.
    pub(super) fn reset(&mut self) {
        let rate = self.config.rate_degrees_per_second;

        self.target_rate = rate;
        self.current_rate = rate;
        self.angle_degrees = 0.0;
        self.previous_angle_degrees = 0.0;
    }

    /// Stops the dish by setting the target sweep rate to zero.
    pub(super) fn stop(&mut self) {
        self.target_rate = 0.0;
    }

    /// Advances one 30 Hz radar-dish update callback tick.
    pub(super) fn advance_tick(&mut self) {
        self.advance_rate();
        self.previous_angle_degrees = self.angle_degrees;

        let mut angle = self.angle_degrees + self.current_rate / SIMULATION_HZ;

        while angle >= 360.0 {
            angle -= 360.0;
        }

        self.angle_degrees = angle;
    }

    /// Moves the current rate toward the target using authored acceleration.
    fn advance_rate(&mut self) {
        if self.current_rate == self.target_rate {
            return;
        }

        let delta = self.config.acceleration_degrees_per_second_squared / SIMULATION_HZ;

        if self.current_rate > self.target_rate {
            self.current_rate = (self.current_rate - delta).max(self.target_rate);
        } else {
            self.current_rate = (self.current_rate + delta).min(self.target_rate);
        }
    }

    /// Applies render-interpolated raw-Z sweep rotation to the dish base pose.
    pub(super) fn local_pose(&self, initial: SceneTransform, alpha: f32) -> SceneTransform {
        let angle = self.interpolated_angle(alpha).to_radians();

        SceneTransform {
            translation: initial.translation,
            rotation: RawAxis::Z.rotation(angle).combined(initial.rotation),
        }
    }

    /// Returns the angle in degrees interpolated between the last two ticks.
    fn interpolated_angle(&self, alpha: f32) -> f32 {
        let alpha = alpha.clamp(0.0, 1.0);
        let delta = (self.angle_degrees - self.previous_angle_degrees).rem_euclid(360.0);

        (self.previous_angle_degrees + delta * alpha).rem_euclid(360.0)
    }

    /// Returns the clamped normalized sweep rate for sound parameter slot zero.
    pub(super) fn sound_parameter(&self) -> f32 {
        (self.current_rate / self.config.rate_degrees_per_second).clamp(0.0, 1.0)
    }

    /// Returns the authored looped sweep sound definition name.
    pub(super) fn sound_name(&self) -> &str {
        &self.config.sound_name
    }

    /// Builds one public state snapshot for this dish placement.
    pub(super) fn snapshot(&self, placement_index: usize, raw_task_index: usize) -> RadarDishState {
        RadarDishState {
            placement_index,
            raw_task_index,
            sound_name: self.config.sound_name.clone(),
            rate_degrees_per_second: self.config.rate_degrees_per_second,
            acceleration_degrees_per_second_squared: self
                .config
                .acceleration_degrees_per_second_squared,
            target_rate_degrees_per_second: self.target_rate,
            current_rate_degrees_per_second: self.current_rate,
            angle_degrees: self.angle_degrees,
            sound_parameter: self.sound_parameter(),
        }
    }
}

/// Runtime radar dish placement and mutable sweep state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RadarDishInstance {
    /// Dynamic placement index of the dish model.
    pub(super) placement_index: usize,

    /// Raw mission task index owning the dish attachment.
    pub(super) raw_task_index: usize,

    /// Authored initial placement transform.
    pub(super) initial: SceneTransform,

    /// Mutable sweep motion state.
    pub(super) motion: RadarDishMotion,

    /// Whether every ancestor `ConditionalContainer` currently enables the dish task.
    pub(super) container_enabled: bool,
}

impl RadarDishInstance {
    /// Builds one runtime dish instance from its placement base transform.
    pub(super) fn new(
        placement_index: usize,
        raw_task_index: usize,
        initial: SceneTransform,
        config: RadarDishConfig,
    ) -> Self {
        Self {
            placement_index,
            raw_task_index,
            initial,
            motion: RadarDishMotion::new(config),
            container_enabled: true,
        }
    }

    /// Restores the authored initial pose and sweep state.
    pub(super) fn reset(&mut self) {
        self.motion.reset();
        self.container_enabled = true;
    }

    /// Advances one 30 Hz sweep callback tick while the container is enabled.
    pub(super) fn advance_tick(&mut self) {
        if !self.container_enabled {
            return;
        }

        self.motion.advance_tick();
    }

    /// Builds the render-interpolated dish transform.
    pub(super) fn local_pose(&self, alpha: f32) -> SceneTransform {
        self.motion.local_pose(self.initial, alpha)
    }

    /// Builds one public state snapshot for this dish.
    pub(super) fn snapshot(&self) -> RadarDishState {
        self.motion
            .snapshot(self.placement_index, self.raw_task_index)
    }

    /// Builds one host sound source state from the live sweep rate.
    pub(super) fn sound_state(&self) -> WorldSoundState {
        let sound_name = self.motion.sound_name().to_owned();

        WorldSoundState {
            placement_index: self.placement_index,
            raw_task_index: self.raw_task_index,
            active: self.container_enabled && !sound_name.trim().is_empty(),
            sound_name,
            position: self.initial.translation,
            orientation: Some(self.motion.local_pose(self.initial, 1.0).rotation),
            parameters: vec![self.motion.sound_parameter()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::SceneRotation;
    use igix_core::RenderPosition;

    fn config(rate: f32, acceleration: f32) -> RadarDishConfig {
        RadarDishConfig::from_magic(&MagicObjectParameters::RadarDish {
            sound_name: "radardishsounds".to_owned(),
            rate_degrees_per_second: rate,
            acceleration_degrees_per_second_squared: acceleration,
        })
        .expect("radar config")
    }

    fn base_transform() -> SceneTransform {
        SceneTransform {
            translation: RenderPosition::new(5.0, 2.0, -3.0),
            rotation: SceneRotation::from_raw_euler_degrees(0.0, 90.0, 0.0),
        }
    }

    #[test]
    fn radar_sweeps_at_authored_rate_and_preserves_base_pose() {
        let initial = base_transform();
        let mut motor = RadarDishMotion::new(config(90.0, 15.0));

        assert_eq!(motor.sound_parameter(), 1.0);
        assert_eq!(motor.local_pose(initial, 1.0), initial);

        motor.advance_tick();
        motor.advance_tick();
        motor.advance_tick();

        assert!((motor.angle_degrees - 9.0).abs() < 1.0e-4);

        let pose = motor.local_pose(initial, 1.0);
        assert_eq!(pose.translation, initial.translation);

        let expected = RawAxis::Z
            .rotation(motor.angle_degrees.to_radians())
            .combined(initial.rotation);
        assert!((pose.rotation.y - expected.y).abs() < 1.0e-5);
        assert!((pose.rotation.w - expected.w).abs() < 1.0e-5);
    }

    #[test]
    fn radar_interpolates_angle_across_wrap_boundary() {
        let initial = base_transform();
        let mut motor = RadarDishMotion::new(config(3600.0, 0.0));

        for _ in 0..3 {
            motor.advance_tick();
        }

        let wrapped_angle = motor.angle_degrees;
        let pose = motor.local_pose(initial, 0.5);
        let expected = RawAxis::Z
            .rotation(300.0_f32.to_radians())
            .combined(initial.rotation);

        assert_eq!(wrapped_angle, 0.0);
        assert!((pose.rotation.y - expected.y).abs() < 1.0e-4);
        assert!((pose.rotation.w - expected.w).abs() < 1.0e-4);
    }

    #[test]
    fn radar_stop_uses_loaded_acceleration_and_updates_sound_parameter() {
        let mut slow = RadarDishMotion::new(config(90.0, 15.0));
        let mut fast = RadarDishMotion::new(config(90.0, 45.0));

        slow.stop();
        fast.stop();

        for _ in 0..5 {
            slow.advance_tick();
            fast.advance_tick();
        }

        assert!((slow.current_rate - 87.5).abs() < 1.0e-4);
        assert!((fast.current_rate - 82.5).abs() < 1.0e-4);
        assert!(slow.current_rate > fast.current_rate);
        assert!(fast.sound_parameter() < slow.sound_parameter());
        assert!(slow.sound_parameter() <= 1.0);

        for _ in 0..200 {
            slow.advance_tick();
            fast.advance_tick();
        }

        assert_eq!(slow.current_rate, 0.0);
        assert_eq!(fast.current_rate, 0.0);
        assert_eq!(slow.sound_parameter(), 0.0);
        assert_eq!(fast.sound_parameter(), 0.0);

        let frozen_angle = slow.angle_degrees;
        slow.advance_tick();
        assert_eq!(slow.angle_degrees, frozen_angle);
    }

    #[test]
    fn radar_sound_state_uses_authored_name_position_and_sweep_parameter() {
        let initial = base_transform();
        let mut dish = RadarDishInstance::new(9, 134, initial, config(90.0, 45.0));
        let running = dish.sound_state();

        assert_eq!(running.placement_index, 9);
        assert_eq!(running.raw_task_index, 134);
        assert!(running.active);
        assert_eq!(running.sound_name, "radardishsounds");
        assert_eq!(running.position, initial.translation);
        assert_eq!(running.parameters, vec![1.0]);

        dish.motion.stop();

        for _ in 0..3 {
            dish.advance_tick();
        }

        let slowing = dish.sound_state();
        assert!((slowing.parameters[0] - (85.5 / 90.0)).abs() < 1.0e-4);

        for _ in 0..100 {
            dish.advance_tick();
        }

        assert_eq!(dish.sound_state().parameters, vec![0.0]);
    }

    #[test]
    fn hidden_radar_pauses_sweep_and_mutes_sound_state() {
        let mut dish = RadarDishInstance::new(9, 134, base_transform(), config(90.0, 45.0));
        dish.container_enabled = false;

        let angle = dish.motion.angle_degrees;

        dish.advance_tick();

        assert_eq!(dish.motion.angle_degrees, angle);
        assert!(!dish.sound_state().active);

        dish.container_enabled = true;
        dish.advance_tick();

        assert_ne!(dish.motion.angle_degrees, angle);
        assert!(dish.sound_state().active);
    }

    #[test]
    fn radar_config_rejects_other_families_and_invalid_rates() {
        let other = MagicObjectParameters::CockpitShield {
            angle_degrees: 30.0,
        };
        assert!(RadarDishConfig::from_magic(&other).is_none());

        let zero = MagicObjectParameters::RadarDish {
            sound_name: "radar".to_owned(),
            rate_degrees_per_second: 0.0,
            acceleration_degrees_per_second_squared: 15.0,
        };
        assert!(RadarDishConfig::from_magic(&zero).is_none());

        let negative = MagicObjectParameters::RadarDish {
            sound_name: "radar".to_owned(),
            rate_degrees_per_second: 90.0,
            acceleration_degrees_per_second_squared: -1.0,
        };
        assert!(RadarDishConfig::from_magic(&negative).is_none());
    }
}
