//! Raw Euler angle conversion into engine-space rotations.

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
