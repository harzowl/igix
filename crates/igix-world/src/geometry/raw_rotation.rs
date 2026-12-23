//! Raw Euler angle conversion into engine-space rotations.

use igix_core::RenderPosition;
use igix_mission::OrientationAngles;

use super::{SceneRotation, axis_angle_x, axis_angle_y, axis_angle_z, multiply};

impl SceneRotation {
    /// Converts raw z-up Euler angles into an engine Y-up rotation.
    ///
    /// The mapping follows the raw-to-engine axis conjugation of the terrain
    /// and rendering decisions: raw X maps to engine X, raw Y to engine -Z and
    /// raw Z to engine +Y, with raw rotation matrix `Rz * Ry * Rx` applying
    /// raw X first, then Y, then Z. Exact sign and angle-order confirmation
    /// stays provisional until playtest.
    #[must_use]
    pub(crate) fn from_raw_angles(angles: OrientationAngles) -> Self {
        let about_x = axis_angle_x(angles.first);
        let about_y = axis_angle_y(angles.third);
        let about_z = axis_angle_z(-angles.second);

        multiply(multiply(about_y, about_z), about_x).normalized()
    }

    /// Builds a rotation around the engine vertical axis from degrees.
    #[must_use]
    pub fn around_up(degrees: f32) -> Self {
        axis_angle_y(degrees.to_radians())
    }

    /// Converts authored raw-axis Euler degrees into an engine rotation.
    #[must_use]
    pub fn from_raw_euler_degrees(first: f32, second: f32, third: f32) -> Self {
        Self::from_raw_angles(OrientationAngles {
            first: first.to_radians(),
            second: second.to_radians(),
            third: third.to_radians(),
        })
    }
}

/// Raw coordinate axis selected by authored task parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawAxis {
    /// Raw coordinate X axis.
    X,

    /// Raw coordinate Y axis.
    Y,

    /// Raw coordinate Z axis.
    Z,
}

impl RawAxis {
    /// Converts an authored `0..=2` selector into a raw coordinate axis.
    #[must_use]
    pub(crate) fn from_selector(selector: i32) -> Option<Self> {
        match selector {
            0 => Some(Self::X),
            1 => Some(Self::Y),
            2 => Some(Self::Z),
            _ => None,
        }
    }

    /// Returns the authored selector code for diagnostics and state snapshots.
    #[must_use]
    pub(crate) fn selector(self) -> i32 {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// Builds an engine-space rotation about this raw axis.
    #[must_use]
    pub(crate) fn rotation(self, angle_radians: f32) -> SceneRotation {
        match self {
            Self::X => axis_angle_x(angle_radians),
            Self::Y => axis_angle_z(-angle_radians),
            Self::Z => axis_angle_y(angle_radians),
        }
    }

    /// Converts a scalar raw-axis offset in metres into engine-local axes.
    #[must_use]
    pub(crate) fn translation(self, metres: f32) -> RenderPosition {
        match self {
            Self::X => RenderPosition::new(metres, 0.0, 0.0),
            Self::Y => RenderPosition::new(0.0, 0.0, -metres),
            Self::Z => RenderPosition::new(0.0, metres, 0.0),
        }
    }
}
