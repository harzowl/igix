//! Recovered first-person player camera height constants.

/// Height of the HumanPlayer task body origin above its feet in metres.
///
/// The authored task position is the body origin; gameplay feet sit this far
/// below that origin, with ground contact reached through normal falling and
/// support resolution rather than spawn-time snapping.
pub const HUMAN_BODY_ORIGIN_HEIGHT: f64 = 0.928;

/// Recovered Human camera target offset above the task origin when standing.
///
/// `2826.24` raw units at `4096` raw units per metre equals `0.69` m.
pub const HUMAN_STANDING_TARGET_HEIGHT: f64 = 2826.24 / 4096.0;

/// Recovered Human camera target offset above the task origin when crouched or
/// action-locked: `1433.6` raw units at `4096` raw units per metre equals
/// `0.35` m.
pub const HUMAN_CROUCHED_TARGET_HEIGHT: f64 = 1433.6 / 4096.0;

/// Standing first-person eye height above grounded feet in metres.
pub const STANDING_EYE_HEIGHT: f64 = HUMAN_BODY_ORIGIN_HEIGHT + HUMAN_STANDING_TARGET_HEIGHT;

/// Crouched first-person eye height above grounded feet in metres.
pub const CROUCHED_EYE_HEIGHT: f64 = HUMAN_BODY_ORIGIN_HEIGHT + HUMAN_CROUCHED_TARGET_HEIGHT;
