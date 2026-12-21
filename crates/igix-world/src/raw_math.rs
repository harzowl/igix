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

    /// Builds a raw vector from three scalar components.
    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Converts one raw core position into a raw vector.
    pub(crate) fn from_position(position: RawPosition) -> Self {
        Self {
            x: position.x,
            y: position.y,
            z: position.z,
        }
    }

    /// Adds two raw vectors component-wise.
    pub(crate) fn add(self, right: Self) -> Self {
        Self {
            x: self.x + right.x,
            y: self.y + right.y,
            z: self.z + right.z,
        }
    }

    /// Subtracts another raw vector from this vector.
    pub(crate) fn subtract(self, right: Self) -> Self {
        Self {
            x: self.x - right.x,
            y: self.y - right.y,
            z: self.z - right.z,
        }
    }

    /// Multiplies each raw vector component by a scalar.
    pub(crate) fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    /// Returns the inner product with another raw vector.
    pub(crate) fn dot(self, right: Self) -> f64 {
        self.x * right.x + self.y * right.y + self.z * right.z
    }

    /// Returns the right-handed cross product with another raw vector.
    pub(crate) fn cross(self, right: Self) -> Self {
        Self {
            x: self.y * right.z - self.z * right.y,
            y: self.z * right.x - self.x * right.z,
            z: self.x * right.y - self.y * right.x,
        }
    }

    /// Returns the Euclidean magnitude of this raw vector.
    pub(crate) fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Scales this raw vector to unit length, substituting fallback when degenerate.
    pub(crate) fn normalize(self, fallback: Self) -> Self {
        let len = self.length();

        if len <= 1.0e-12 {
            fallback
        } else {
            self.scale(1.0 / len)
        }
    }
}
