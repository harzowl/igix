//! Loaded CockpitShield and Hatch attachment kinematics.

use igix_core::RenderPosition;
use igix_mission::MagicObjectParameters;

use crate::geometry::{RawAxis, SceneRotation, SceneTransform};

/// Recovered fixed update weight for the cockpit shield angle.
const COCKPIT_ANGLE_RETAIN: f32 = 0.980_000_019;

/// Recovered fixed update weight for the cockpit shield target.
const COCKPIT_GOAL_WEIGHT: f32 = 0.019_999_981;

/// Recovered fixed update weight for the hatch angle.
const HATCH_ANGLE_RETAIN: f32 = 0.970_000_029;

/// Recovered fixed update weight for the hatch target.
const HATCH_GOAL_WEIGHT: f32 = 0.029_999_971;

/// Recovered hatch settled-angle threshold in radians.
const HATCH_SETTLED_ANGLE: f32 = 0.1;

/// Recovered hatch remaining-travel threshold in radians.
const HATCH_REMAINING_ANGLE: f32 = 0.1;

/// Live state for one loaded cockpit-shield attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleCockpitState {
    /// Attachment placement index.
    pub placement_index: usize,

    /// Placement index of the owning vehicle root.
    pub parent_placement_index: usize,

    /// Raw mission task index owning the vehicle and shield.
    pub raw_task_index: usize,

    /// Authored shield angle in degrees.
    pub angle_degrees: f32,

    /// Whether the plane canopy control latch is open.
    pub canopy_open: bool,

    /// Current shield angle in radians.
    pub current_radians: f32,

    /// Target shield angle in radians.
    pub target_radians: f32,
}

/// Live state for one loaded hatch attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleHatchState {
    /// Attachment placement index.
    pub placement_index: usize,

    /// Placement index of the owning vehicle root.
    pub parent_placement_index: usize,

    /// Raw mission task index owning the vehicle and hatch.
    pub raw_task_index: usize,

    /// Authored hatch angle in degrees.
    pub angle_degrees: f32,

    /// Current hatch angle in radians.
    pub current_radians: f32,

    /// Target hatch angle in radians.
    pub target_radians: f32,

    /// Owner hatch phase flag (`0`, `1` or `255`).
    pub hatch_phase: u8,
}

/// Immutable authored kinematics for one cockpit-shield attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VehicleCockpitConfig {
    /// Authored shield angle in degrees.
    angle_degrees: f32,

    /// Authored shield angle in radians.
    angle_radians: f32,
}

impl VehicleCockpitConfig {
    /// Converts one validated magic-object behavior into shield kinematics.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::CockpitShield { angle_degrees } = behavior else {
            return None;
        };

        Some(Self {
            angle_degrees: *angle_degrees,
            angle_radians: angle_degrees.to_radians(),
        })
    }
}

/// Immutable authored kinematics for one hatch attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VehicleHatchConfig {
    /// Authored hatch angle in degrees.
    angle_degrees: f32,

    /// Authored hatch angle in radians.
    angle_radians: f32,
}

impl VehicleHatchConfig {
    /// Converts one validated magic-object behavior into hatch kinematics.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::Hatch { angle_degrees } = behavior else {
            return None;
        };

        Some(Self {
            angle_degrees: *angle_degrees,
            angle_radians: angle_degrees.to_radians(),
        })
    }
}

/// Shared interpolated angular travel state for cockpit and hatch parts.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AngularMotion {
    /// Current angle in radians.
    current: f32,

    /// Previous fixed-tick angle for render interpolation.
    previous: f32,
}

impl AngularMotion {
    /// Builds one angular state at the supplied initial angle.
    fn new(current: f32) -> Self {
        Self {
            current,
            previous: current,
        }
    }

    /// Restores the supplied initial angle.
    fn reset(&mut self, current: f32) {
        self.current = current;
        self.previous = current;
    }

    /// Advances one callback tick toward a target with recovered weights.
    fn advance(&mut self, target: f32, goal_weight: f32, retain_weight: f32) {
        self.previous = self.current;

        if target != self.current {
            self.current = target * goal_weight + self.current * retain_weight;
        }
    }

    /// Applies render-interpolated raw-X rotation to one parent-local pose.
    pub(super) fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        alpha: f32,
    ) -> SceneTransform {
        let alpha = alpha.clamp(0.0, 1.0);

        let current = self.previous + (self.current - self.previous) * alpha;

        SceneTransform {
            translation,
            rotation: RawAxis::X.rotation(current).combined(rotation),
        }
    }
}

/// Mutable cockpit-shield travel state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CockpitState {
    /// Authored shield kinematics.
    config: VehicleCockpitConfig,

    /// Interpolated angular travel state.
    pub(super) motion: AngularMotion,
}

impl CockpitState {
    /// Builds initial shield state from the authored angle and canopy latch.
    pub(super) fn new(config: VehicleCockpitConfig, canopy_open: bool) -> Self {
        let initial = if canopy_open {
            config.angle_radians
        } else {
            0.0
        };

        Self {
            config,
            motion: AngularMotion::new(initial),
        }
    }

    /// Restores the authored initial pose for the supplied canopy latch.
    pub(super) fn reset(&mut self, canopy_open: bool) {
        let initial = if canopy_open {
            self.config.angle_radians
        } else {
            0.0
        };

        self.motion.reset(initial);
    }

    /// Advances one 30 Hz cockpit-shield callback tick.
    pub(super) fn advance_tick(&mut self, canopy_open: bool) {
        let target = self.target(canopy_open);

        self.motion
            .advance(target, COCKPIT_GOAL_WEIGHT, COCKPIT_ANGLE_RETAIN);
    }

    /// Returns the current target angle for the supplied canopy latch.
    fn target(&self, canopy_open: bool) -> f32 {
        if canopy_open {
            self.config.angle_radians
        } else {
            0.0
        }
    }

    /// Builds one public state snapshot for this shield attachment.
    pub(super) fn snapshot(
        &self,
        placement_index: usize,
        parent_placement_index: usize,
        raw_task_index: usize,
        canopy_open: bool,
    ) -> VehicleCockpitState {
        VehicleCockpitState {
            placement_index,
            parent_placement_index,
            raw_task_index,
            angle_degrees: self.config.angle_degrees,
            canopy_open,
            current_radians: self.motion.current,
            target_radians: self.target(canopy_open),
        }
    }
}

/// Mutable hatch travel state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct HatchState {
    /// Authored hatch kinematics.
    config: VehicleHatchConfig,

    /// Interpolated angular travel state.
    pub(super) motion: AngularMotion,
}

impl HatchState {
    /// Builds initial hatch state from the authored angle and gear latch.
    pub(super) fn new(config: VehicleHatchConfig, gear_deployed: bool) -> Self {
        let initial = if gear_deployed {
            0.0
        } else {
            config.angle_radians
        };

        Self {
            config,
            motion: AngularMotion::new(initial),
        }
    }

    /// Restores the authored initial pose for the supplied gear latch.
    pub(super) fn reset(&mut self, gear_deployed: bool) {
        let initial = if gear_deployed {
            0.0
        } else {
            self.config.angle_radians
        };

        self.motion.reset(initial);
    }

    /// Advances one 30 Hz hatch callback tick and returns the owner phase flag.
    pub(super) fn advance_tick(&mut self, gear_deployed: bool, gear_phase: u8) -> u8 {
        let target = self.target(gear_deployed, gear_phase);

        self.motion
            .advance(target, HATCH_GOAL_WEIGHT, HATCH_ANGLE_RETAIN);

        let magnitude = self.motion.current.abs();

        if magnitude < HATCH_SETTLED_ANGLE {
            return 1;
        }

        if (self.config.angle_radians.abs() - magnitude).abs() < HATCH_REMAINING_ANGLE {
            0
        } else {
            0xff
        }
    }

    /// Returns the current target angle for the supplied gear and phase flags.
    fn target(&self, gear_deployed: bool, gear_phase: u8) -> f32 {
        if !gear_deployed && gear_phase == 0 {
            self.config.angle_radians
        } else {
            0.0
        }
    }

    /// Builds one public state snapshot for this hatch attachment.
    pub(super) fn snapshot(
        &self,
        placement_index: usize,
        parent_placement_index: usize,
        raw_task_index: usize,
        gear_deployed: bool,
        gear_phase: u8,
        hatch_phase: u8,
    ) -> VehicleHatchState {
        VehicleHatchState {
            placement_index,
            parent_placement_index,
            raw_task_index,
            angle_degrees: self.config.angle_degrees,
            current_radians: self.motion.current,
            target_radians: self.target(gear_deployed, gear_phase),
            hatch_phase,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cockpit() -> VehicleCockpitConfig {
        VehicleCockpitConfig::from_magic(&MagicObjectParameters::CockpitShield {
            angle_degrees: 60.0,
        })
        .expect("cockpit config")
    }

    fn hatch() -> VehicleHatchConfig {
        VehicleHatchConfig::from_magic(&MagicObjectParameters::Hatch {
            angle_degrees: 90.0,
        })
        .expect("hatch config")
    }

    #[test]
    fn cockpit_shield_tracks_loaded_angle_and_canopy_latch() {
        let mut state = CockpitState::new(cockpit(), false);

        assert_eq!(state.motion.current, 0.0);
        state.advance_tick(true);

        let raised = state.motion.current;

        assert!(raised > 0.0 && raised < 60.0_f32.to_radians());

        for _ in 0..900 {
            state.advance_tick(true);
        }

        assert!((state.motion.current - 60.0_f32.to_radians()).abs() < 1.0e-4);

        for _ in 0..900 {
            state.advance_tick(false);
        }

        assert!(state.motion.current < 1.0e-4);
    }

    #[test]
    fn hatch_follows_gear_and_phase_thresholds() {
        let mut state = HatchState::new(hatch(), true);

        assert_eq!(state.motion.current, 0.0);

        let phase = state.advance_tick(true, 0);

        assert_eq!(phase, 1);

        for _ in 0..400 {
            state.advance_tick(false, 0);
        }

        assert!((state.motion.current - 90.0_f32.to_radians()).abs() < 1.0e-4);
        assert_eq!(state.advance_tick(false, 0), 0);
    }
}
