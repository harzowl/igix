//! Horizontal player-local motion axes and velocity helpers.

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};

use super::types::{PlayerInput, WorldVector};

/// Player-local horizontal motion axes for one controller update.
pub(super) struct MotionAxes {
    /// World-space forward unit vector for the current yaw.
    pub(super) forward: WorldVector,

    /// World-space right unit vector for the current yaw.
    pub(super) right: WorldVector,

    /// Forward/back discrete input axis.
    pub(super) forward_axis: i8,

    /// Right/left discrete input axis.
    pub(super) side_axis: i8,
}

impl MotionAxes {
    /// Builds player-local horizontal axes from yaw and discrete input.
    pub(super) fn from_input(yaw_degrees: f64, input: &PlayerInput) -> Self {
        let yaw = yaw_degrees.to_radians();

        Self {
            forward: WorldVector::horizontal(yaw.sin(), yaw.cos()),
            right: WorldVector::horizontal(-yaw.cos(), yaw.sin()),
            forward_axis: axis_sign(input.forward, input.backward),
            side_axis: axis_sign(input.right, input.left),
        }
    }
}

impl WorldVector {
    /// Computes grounded root-motion velocity in world metres per second.
    pub(super) fn ground_velocity(
        locomotion: &PlayerLocomotion,
        general: &HumanPlayerGeneral,
        crouched: bool,
        axes: &MotionAxes,
    ) -> Self {
        let root = locomotion.ground_velocity(crouched, axes.forward_axis, axes.side_axis);
        let scale = f64::from(general.movement_scale);

        axes.forward
            .scale(root.forward * scale)
            .offset_by(axes.right.scale(root.right * scale))
    }

    /// Seeds airborne horizontal velocity from the current root-motion direction.
    pub(super) fn jump_seed_velocity(
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        axes: &MotionAxes,
    ) -> Self {
        let root = locomotion.ground_velocity(false, axes.forward_axis, axes.side_axis);
        let direction = axes
            .forward
            .scale(root.forward)
            .offset_by(axes.right.scale(root.right));

        if direction.horizontal_length() <= f64::EPSILON {
            return Self::ZERO;
        }

        direction
            .normalized()
            .scale(general.jump_horizontal_speed_metres_per_second())
    }

    /// Converts persistent horizontal and vertical velocity into one tick delta.
    pub(super) fn flight_delta(self, vertical_velocity: f64, delta_seconds: f64) -> Self {
        self.scale(delta_seconds)
            .offset_by(Self::vertical(vertical_velocity * delta_seconds))
    }
}

/// Converts two opposing input flags into a signed discrete axis.
fn axis_sign(positive: bool, negative: bool) -> i8 {
    i8::from(positive) - i8::from(negative)
}
