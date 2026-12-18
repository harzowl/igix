//! Terrain and object category exponential fog rates.

/// Raw engine units in one render-local metre.
pub(crate) const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Recovered view scaling applied to raw coordinates before projection.
const NEAR_CLIP_SCALE: f32 = 0.001;

/// View-space units per render-local metre after raw scaling.
const VIEW_UNITS_PER_METRE: f32 = RAW_UNITS_PER_METRE * NEAR_CLIP_SCALE;

/// Returns the exponential per-metre fog rate for terrain or object categories.
///
/// The shaders compare this rate with camera-plane depth in metres; zero or
/// non-finite densities disable fog without changing the colour pass.
pub(crate) fn terrain_fog_rate(density: f32) -> f32 {
    if !density.is_finite() || density <= 0.0 {
        return 0.0;
    }

    density * VIEW_UNITS_PER_METRE
}
