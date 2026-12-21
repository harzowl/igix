//! Shared raw-space three-component vector math for spline, rail and terrain queries.

use igix_core::RawPosition;

/// Raw-space three-component vector in project units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RawVector {
    /// Component along raw world X in project units.
    pub(crate) x: f64,

    /// Component along raw world Y in project units.
    pub(crate) y: f64,

    /// Component along raw world Z in project units.
    pub(crate) z: f64,
}

impl RawVector {
    /// Unit raw vector pointing along positive world X.
    pub(crate) const X_AXIS: Self = Self {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit raw vector pointing along positive world Y.
    pub(crate) const Y_AXIS: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Unit raw vector pointing along positive world Z.
    pub(crate) const Z_AXIS: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
}

/// Builds a raw vector from three scalar components.
pub(crate) fn raw_vector(x: f64, y: f64, z: f64) -> RawVector {
    RawVector { x, y, z }
}

/// Converts one raw core position into a raw vector.
pub(crate) fn from_position(position: RawPosition) -> RawVector {
    RawVector {
        x: position.x,
        y: position.y,
        z: position.z,
    }
}

/// Adds two raw vectors component-wise.
pub(crate) fn add(left: RawVector, right: RawVector) -> RawVector {
    RawVector {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

/// Subtracts the second raw vector from the first.
pub(crate) fn subtract(left: RawVector, right: RawVector) -> RawVector {
    RawVector {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

/// Multiplies each raw vector component by a scalar.
pub(crate) fn scale(vector: RawVector, factor: f64) -> RawVector {
    RawVector {
        x: vector.x * factor,
        y: vector.y * factor,
        z: vector.z * factor,
    }
}

/// Returns the inner product of two raw vectors.
pub(crate) fn dot(left: RawVector, right: RawVector) -> f64 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

/// Returns the right-handed cross product of two raw vectors.
pub(crate) fn cross(left: RawVector, right: RawVector) -> RawVector {
    RawVector {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }
}

/// Returns the Euclidean magnitude of a raw vector.
pub(crate) fn length(vector: RawVector) -> f64 {
    dot(vector, vector).sqrt()
}

/// Scales a raw vector to unit length, substituting fallback when degenerate.
pub(crate) fn normalize(vector: RawVector, fallback: RawVector) -> RawVector {
    let len = length(vector);

    if len <= 1.0e-12 {
        fallback
    } else {
        scale(vector, 1.0 / len)
    }
}
