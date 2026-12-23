//! Position types for raw, engine and render-local coordinate spaces.

/// Number of Project IGI raw units in one metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Raw world position in Project IGI z-up coordinates.
///
/// Components are stored in raw units where one metre is 4096 units. Raw
/// magnitudes can reach about 1e8, so callers keep them in f64 until rebasing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawPosition {
    /// Raw X component in z-up coordinates.
    pub x: f64,

    /// Raw Y component in z-up coordinates.
    pub y: f64,

    /// Raw Z component in z-up coordinates.
    pub z: f64,
}

/// Engine position in metres with Y up and f64 precision.
///
/// The mapping from raw space is `(rawX, rawZ, -rawY)` divided by 4096, as
/// settled in the terrain and rendering decisions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnginePosition {
    /// Engine X component in metres.
    pub x: f64,

    /// Engine Y component in metres.
    pub y: f64,

    /// Engine Z component in metres.
    pub z: f64,
}

/// Render-local position in metres with Y up and f32 precision.
///
/// Values are rebased relative to a selected engine-space origin before
/// narrowing so large retail coordinates do not lose precision in the
/// renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderPosition {
    /// Render-local X component in metres.
    pub x: f32,

    /// Render-local Y component in metres.
    pub y: f32,

    /// Render-local Z component in metres.
    pub z: f32,
}

impl RenderPosition {
    /// Builds one render-local position from metre components.
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

impl RawPosition {
    /// Origin in raw z-up units.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Converts z-up raw coordinates to Y-up engine metres.
    #[must_use]
    pub fn to_engine(self) -> EnginePosition {
        EnginePosition {
            x: self.x / RAW_UNITS_PER_METRE,
            y: self.z / RAW_UNITS_PER_METRE,
            z: -self.y / RAW_UNITS_PER_METRE,
        }
    }
}

impl EnginePosition {
    /// Rebases this position relative to an origin and narrows it to f32.
    #[must_use]
    pub fn rebase(self, origin: Self) -> RenderPosition {
        RenderPosition {
            x: (self.x - origin.x) as f32,
            y: (self.y - origin.y) as f32,
            z: (self.z - origin.z) as f32,
        }
    }
}
