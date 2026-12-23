//! Loaded vehicle rudder attachment control-surface kinematics.

use igix_core::RenderPosition;
use igix_mission::{MagicObjectParameters, RudderChannel};

use crate::geometry::{RawAxis, SceneRotation, SceneTransform};

use super::vehicle_raw::VehicleControlCurrent;

/// Live state for one loaded vehicle rudder attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleRudderState {
    /// Attachment placement index.
    pub placement_index: usize,

    /// Placement index of the owning vehicle root.
    pub parent_placement_index: usize,

    /// Raw mission task index owning the vehicle and rudder.
    pub raw_task_index: usize,

    /// Authored rudder control channel symbol.
    pub channel: &'static str,

    /// Authored maximum deflection angle in degrees.
    pub angle_degrees: f32,

    /// Current deflection angle in radians.
    pub deflection_radians: f32,
}

/// Immutable authored kinematics for one vehicle rudder attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VehicleRudderConfig {
    /// Authored control channel.
    channel: RudderChannel,

    /// Authored deflection angle in degrees.
    angle_degrees: f32,
}

impl VehicleRudderConfig {
    /// Converts one validated magic-object behavior into rudder kinematics.
    ///
    /// Returns `None` for other magic-object families.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::Rudder {
            channel,
            angle_degrees,
        } = behavior
        else {
            return None;
        };

        Some(Self {
            channel: *channel,
            angle_degrees: *angle_degrees,
        })
    }

    /// Computes one tick's deflection from smoothed vehicle control channels.
    pub(super) fn deflection(&self, controls: VehicleControlCurrent, limit_radians: f32) -> f32 {
        let base = self.angle_degrees.to_radians();
        let mut deflection = match self.channel {
            RudderChannel::Aileron => -base * controls.first,
            RudderChannel::TaileronLeft => base * controls.second - base * controls.first,
            RudderChannel::TaileronRight => base * controls.first + base * controls.second,
            RudderChannel::Gamma => -base * controls.third,
        };

        if matches!(
            self.channel,
            RudderChannel::TaileronLeft | RudderChannel::TaileronRight
        ) && deflection > limit_radians
        {
            deflection = limit_radians;
        }

        deflection
    }

    /// Applies the current deflection to one parent-local attachment pose.
    pub(super) fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        controls: VehicleControlCurrent,
        limit_radians: f32,
    ) -> SceneTransform {
        let deflection = self.deflection(controls, limit_radians);

        SceneTransform {
            translation,
            rotation: RawAxis::X.rotation(deflection).combined(rotation),
        }
    }

    /// Builds one public state snapshot for this rudder attachment.
    pub(super) fn snapshot(
        &self,
        placement_index: usize,
        parent_placement_index: usize,
        raw_task_index: usize,
        controls: VehicleControlCurrent,
        limit_radians: f32,
    ) -> VehicleRudderState {
        VehicleRudderState {
            placement_index,
            parent_placement_index,
            raw_task_index,
            channel: self.channel.symbol(),
            angle_degrees: self.angle_degrees,
            deflection_radians: self.deflection(controls, limit_radians),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controls(first: f32, second: f32, third: f32) -> VehicleControlCurrent {
        VehicleControlCurrent {
            first,
            second,
            third,
        }
    }

    fn config(channel: &str) -> VehicleRudderConfig {
        VehicleRudderConfig::from_magic(&MagicObjectParameters::Rudder {
            channel: RudderChannel::from_symbol(channel).expect("rudder symbol"),
            angle_degrees: 10.0,
        })
        .expect("rudder config")
    }

    #[test]
    fn rudder_deflections_follow_loaded_channel_and_angle() {
        let base = 10.0_f32.to_radians();
        let controls = controls(1.0, 0.5, -0.25);

        assert!((config("RUDDER_AILERON").deflection(controls, 1.7) + base).abs() < 1.0e-6);
        assert!((config("RUDDER_GAMMA").deflection(controls, 1.7) - base * 0.25).abs() < 1.0e-6);
        assert!(
            (config("RUDDER_TAILERON_LEFT").deflection(controls, 1.7) + base * 0.5).abs() < 1.0e-6
        );
        assert!(
            (config("RUDDER_TAILERON_RIGHT").deflection(controls, 1.7) - base * 1.5).abs() < 1.0e-6
        );
    }

    #[test]
    fn taileron_deflection_uses_loaded_physics_limit() {
        let config = config("RUDDER_TAILERON_RIGHT");
        let controls = controls(1.0, 0.5, 0.0);

        assert_eq!(config.deflection(controls, 0.05), 0.05);
        assert!(config.deflection(controls, 1.7) > 0.05);
    }
}
