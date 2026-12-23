//! Loaded vehicle landing-gear attachment kinematics.

use igix_core::RenderPosition;
use igix_mission::MagicObjectParameters;

use crate::geometry::{RawAxis, SceneRotation, SceneTransform};

/// Recovered fixed update weight for retained gear angle.
const GEAR_ANGLE_RETAIN: f32 = 0.980_000_019;

/// Recovered fixed update weight for the gear goal angle.
const GEAR_GOAL_WEIGHT: f32 = 0.019_999_981;

/// Recovered snap distance in radians.
const GEAR_SNAP_DISTANCE: f32 = 0.01;

/// Recovered settled-angle threshold in radians.
const GEAR_SETTLED_ANGLE: f32 = 0.1;

/// Recovered remaining-travel threshold in radians.
const GEAR_REMAINING_ANGLE: f32 = 0.1;

/// Recovered steering deflection scale for mode-enabled gear parts.
const GEAR_STEER_ANGLE: f32 = 0.785_398_2;

/// Live state for one loaded vehicle landing-gear attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleGearState {
    /// Attachment placement index.
    pub placement_index: usize,

    /// Placement index of the owning vehicle root.
    pub parent_placement_index: usize,

    /// Raw mission task index owning the vehicle and gear.
    pub raw_task_index: usize,

    /// Authored gear angle in degrees.
    pub angle_degrees: f32,

    /// Authored mode selector; nonzero enables steering deflection.
    pub mode: i32,

    /// Current gear angle in radians.
    pub current_radians: f32,

    /// Steering offset in radians derived from live third control input when deployed.
    pub steering_radians: f32,

    /// Owner gear task phase flag (`0`, `1` or `255`).
    pub gear_phase: u8,
}

/// Immutable authored kinematics for one vehicle gear attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VehicleGearConfig {
    /// Authored gear angle in degrees.
    angle_degrees: f32,

    /// Authored gear angle in radians.
    angle_radians: f32,

    /// Authored mode selector.
    mode: i32,
}

impl VehicleGearConfig {
    /// Converts one validated magic-object behavior into gear kinematics.
    ///
    /// Returns `None` for other magic-object families.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::Gear {
            angle_degrees,
            mode,
            ..
        } = behavior
        else {
            return None;
        };

        Some(Self {
            angle_degrees: *angle_degrees,
            angle_radians: angle_degrees.to_radians(),
            mode: *mode,
        })
    }

    /// Computes the steering offset enabled by a nonzero gear mode.
    fn steering(&self, deployed: bool, control_third: f32) -> f32 {
        if self.mode != 0 && deployed {
            control_third * GEAR_STEER_ANGLE
        } else {
            0.0
        }
    }

    /// Builds the local attachment pose for one current gear angle.
    fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        current_radians: f32,
        deployed: bool,
        control_third: f32,
    ) -> SceneTransform {
        let steering = self.steering(deployed, control_third);
        let pitch = RawAxis::X.rotation(current_radians).combined(rotation);

        SceneTransform {
            translation,
            rotation: RawAxis::Z.rotation(steering).combined(pitch),
        }
    }
}

/// Mutable per-attachment gear travel state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GearState {
    /// Authored gear kinematics.
    config: VehicleGearConfig,

    /// Current gear angle in radians.
    current: f32,

    /// Previous fixed-tick gear angle for render interpolation.
    previous: f32,
}

impl GearState {
    /// Builds initial gear state from the authored angle and deployed latch.
    pub(super) fn new(config: VehicleGearConfig, deployed: bool) -> Self {
        let current = if deployed { 0.0 } else { config.angle_radians };

        Self {
            config,
            current,
            previous: current,
        }
    }

    /// Restores the authored initial pose for the supplied gear latch.
    pub(super) fn reset(&mut self, deployed: bool) {
        self.current = if deployed {
            0.0
        } else {
            self.config.angle_radians
        };
        self.previous = self.current;
    }

    /// Advances one 30 Hz gear callback tick and returns the owner phase flag.
    pub(super) fn advance_tick(&mut self, deployed: bool, hatch_phase: u8) -> u8 {
        self.previous = self.current;

        let target = self.config.angle_radians;
        let goal = if deployed && hatch_phase == 1 {
            0.0
        } else {
            target
        };

        if goal != self.current {
            self.current = goal * GEAR_GOAL_WEIGHT + self.current * GEAR_ANGLE_RETAIN;
        }

        if (self.current - goal).abs() < GEAR_SNAP_DISTANCE {
            self.current = goal;
        }

        let magnitude = self.current.abs();

        if magnitude < GEAR_SETTLED_ANGLE {
            return 1;
        }

        if (target.abs() - magnitude).abs() >= GEAR_REMAINING_ANGLE {
            0xff
        } else {
            0
        }
    }

    /// Applies render-interpolated gear travel to one parent-local pose.
    pub(super) fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        alpha: f32,
        deployed: bool,
        control_third: f32,
    ) -> SceneTransform {
        let alpha = alpha.clamp(0.0, 1.0);

        let current = self.previous + (self.current - self.previous) * alpha;

        self.config
            .local_pose(translation, rotation, current, deployed, control_third)
    }

    /// Builds one public state snapshot for this gear attachment.
    pub(super) fn snapshot(
        &self,
        placement_index: usize,
        parent_placement_index: usize,
        raw_task_index: usize,
        gear_phase: u8,
        deployed: bool,
        control_third: f32,
    ) -> VehicleGearState {
        VehicleGearState {
            placement_index,
            parent_placement_index,
            raw_task_index,
            angle_degrees: self.config.angle_degrees,
            mode: self.config.mode,
            current_radians: self.current,
            steering_radians: self.config.steering(deployed, control_third),
            gear_phase,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_mission::MagicObjectParameters;
    use std::f32::consts::PI;

    fn config(mode: i32) -> VehicleGearConfig {
        VehicleGearConfig::from_magic(&MagicObjectParameters::Gear {
            angle_degrees: 90.0,
            mode,
            smoothing: 0.98,
            threshold_a: 0.1,
            threshold_b: 0.5,
        })
        .expect("gear config")
    }

    #[test]
    fn gear_extends_and_retracts_with_deployed_latch() {
        let mut gear = GearState::new(config(0), true);

        assert_eq!(gear.current, 0.0);

        let mut phase = 0;

        for _ in 0..700 {
            phase = gear.advance_tick(false, 0);
        }

        assert!((gear.current - PI * 0.5).abs() < 1.0e-4);
        assert_eq!(phase, 0);

        for _ in 0..700 {
            phase = gear.advance_tick(true, 1);
        }

        assert!(gear.current.abs() < 1.0e-4);
        assert_eq!(phase, 1);
    }

    #[test]
    fn gear_mode_applies_steering_offset_when_deployed() {
        let deployed = config(0).local_pose(
            RenderPosition::new(0.0, 0.0, 0.0),
            SceneRotation::identity(),
            0.0,
            true,
            0.5,
        );
        let steering = config(1).local_pose(
            RenderPosition::new(0.0, 0.0, 0.0),
            SceneRotation::identity(),
            0.0,
            true,
            0.5,
        );

        assert_eq!(deployed.rotation, SceneRotation::identity());
        assert_ne!(steering.rotation, SceneRotation::identity());
    }
}
