//! Shared normalized texture-coordinate rectangle.

/// Normalized texture-coordinate rectangle for one sampled texture region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    /// Left normalized texture coordinate.
    pub min_u: f32,

    /// Top normalized texture coordinate.
    pub min_v: f32,

    /// Right normalized texture coordinate.
    pub max_u: f32,

    /// Bottom normalized texture coordinate.
    pub max_v: f32,
}

impl UvRect {
    /// Full-page rectangle covering the complete texture.
    pub const FULL: Self = Self {
        min_u: 0.0,
        min_v: 0.0,
        max_u: 1.0,
        max_v: 1.0,
    };
}
