//! Engine-space vector normalization helpers.

use super::{SceneDirection, SceneNormal};

/// Engine-space direction components produced by vector normalization.
#[derive(Debug, Clone, Copy)]
pub(super) struct DirectionVector {
    /// Component along engine X after normalization.
    x: f32,

    /// Component along engine Y after normalization.
    y: f32,

    /// Component along engine Z after normalization.
    z: f32,
}

impl DirectionVector {
    /// Upward fallback used when a normalized input vector is degenerate.
    pub(super) const UP: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Forward fallback used when a normalized direction vector is degenerate.
    pub(super) const FORWARD: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
}

impl From<DirectionVector> for SceneNormal {
    fn from(value: DirectionVector) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
        }
    }
}

impl From<DirectionVector> for SceneDirection {
    fn from(value: DirectionVector) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
        }
    }
}

/// Normalizes a three-component vector, substituting one fallback for zero length.
pub(super) fn normalize_vector(
    x: f32,
    y: f32,
    z: f32,
    fallback: DirectionVector,
) -> DirectionVector {
    let length_squared = x * x + y * y + z * z;

    if length_squared <= f32::EPSILON {
        return fallback;
    }

    let inverse = length_squared.sqrt().recip();

    DirectionVector {
        x: x * inverse,
        y: y * inverse,
        z: z * inverse,
    }
}
