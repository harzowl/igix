//! Recovered first-person player camera height constants.

/// Height of the grounded HumanPlayer body origin above the feet in metres.
///
/// The retail Human task sits roughly 0.928 m above its ground support; the
/// spawn marker is authored at this offset and the grounded gameplay feet
/// rest directly on the support surface.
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
