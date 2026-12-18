//! Per-object linear fog ranges and terrain exponential fog rates.

use bevy::math::Vec3;

/// Raw engine units in one render-local metre.
pub(crate) const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Recovered view scaling applied to raw coordinates before projection.
const NEAR_CLIP_SCALE: f32 = 0.001;

/// View-space units per render-local metre after raw scaling.
const VIEW_UNITS_PER_METRE: f32 = RAW_UNITS_PER_METRE * NEAR_CLIP_SCALE;

/// Guard below which an exponential fog factor is treated as singular.
const MIN_FACTOR: f32 = 1.0e-6;

/// CPU-computed linear fog range in render-local metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FogRange {
    /// Depth at which fog starts blending toward the fog colour.
    pub start: f32,

    /// Depth at which the fog colour completely covers the surface.
    pub end: f32,

    /// Whether the shader should apply the range.
    pub enabled: bool,
}

impl FogRange {
    /// Creates a disabled range that leaves fragments unfogged.
    pub(crate) fn disabled() -> Self {
        Self {
            start: 0.0,
            end: 0.0,
            enabled: false,
        }
    }
}

/// Derives a linear fog range from an object's camera-plane distance and radius.
///
/// The recovered object path converts exponential fog factors at `depth - radius`
/// and `depth + radius` into a linear ramp using the category fog density and
/// near-plane scale. Render-local metres are compared directly with a shader
/// depth in metres, so the raw view scale cancels in the returned length. The
/// result remains provisional until maintainer playtest comparison.
pub(crate) fn object_fog_range(
    camera_position: Vec3,
    camera_forward: Vec3,
    center: Vec3,
    radius: f32,
    density: f32,
) -> FogRange {
    if !density.is_finite() || density <= 0.0 || !radius.is_finite() {
        return FogRange::disabled();
    }

    let plane_distance = (center - camera_position).dot(camera_forward);
    let near_distance = plane_distance - radius;
    let far_distance = plane_distance + radius;

    if near_distance.is_finite() && far_distance.is_finite() && far_distance <= 0.0 {
        return FogRange::disabled();
    }

    let rate = terrain_fog_rate(density);
    let near_factor = (-near_distance * rate).exp();
    let far_factor = (-far_distance * rate).exp();
    let factor_delta = far_factor - near_factor;

    if !near_factor.is_finite()
        || near_factor.abs() <= MIN_FACTOR
        || factor_delta.abs() <= MIN_FACTOR
    {
        return FogRange::disabled();
    }

    let fog_ratio = (far_factor * near_distance - near_factor * far_distance) / factor_delta;
    let start = fog_ratio - (fog_ratio - near_distance) / near_factor;
    let end = fog_ratio;

    if !start.is_finite() || !end.is_finite() || end <= start {
        return FogRange::disabled();
    }

    FogRange {
        start,
        end,
        enabled: true,
    }
}

/// Returns the exponential per-metre fog rate for the terrain category.
///
/// The terrain shader compares this rate with camera-plane depth in metres; zero
/// or non-finite densities disable terrain fog without changing the colour pass.
pub(crate) fn terrain_fog_rate(density: f32) -> f32 {
    if !density.is_finite() || density <= 0.0 {
        return 0.0;
    }

    density * VIEW_UNITS_PER_METRE
}
