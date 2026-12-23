//! Recovered Human slope-slide bands and per-tick damping.

use super::super::WorldVector;

/// Slope angle above which the shallow band adds its slide speed in degrees.
const SHALLOW_DEGREES: f64 = 45.0;

/// Slope angle above which the moderate band adds its slide speed in degrees.
const MODERATE_DEGREES: f64 = 50.0;

/// Slope angle above which the steep band replaces the slide in degrees.
const STEEP_DEGREES: f64 = 60.0;

/// Slope angle above which the very steep band replaces the slide in degrees.
const VERY_STEEP_DEGREES: f64 = 80.0;

/// Recovered raw units per render metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Shallow-band slide speed in recovered metres per reference tick.
const SHALLOW_SPEED: f64 = 18.962_963 / RAW_UNITS_PER_METRE;

/// Moderate-band slide speed in recovered metres per reference tick.
const MODERATE_SPEED: f64 = 56.888_889 / RAW_UNITS_PER_METRE;

/// Steep-band replacement slide speed in recovered metres per reference tick.
const STEEP_SPEED: f64 = 948.0 / RAW_UNITS_PER_METRE;

/// Very-steep-band replacement slide speed in recovered metres per reference tick.
const VERY_STEEP_SPEED: f64 = 1137.0 / RAW_UNITS_PER_METRE;

/// Recovered per-reference-tick damping applied after accumulation.
const SLIDE_DAMPING: f64 = 0.9;

impl WorldVector {
    /// Computes the recovered slope angle in degrees from this surface normal.
    ///
    /// Flat ground reads zero degrees and a vertical face reads ninety. The
    /// vertical component is normalized and clamped before `asin`, matching the
    /// recovered helper for denormalized normals.
    pub(crate) fn slope_degrees(self) -> f64 {
        let length = self.length();

        if length <= f64::EPSILON {
            return 90.0;
        }

        let vertical = (self.y / length).clamp(-1.0, 1.0);

        90.0 - vertical.asin().to_degrees()
    }

    /// Advances one recovered slope-slide accumulator for the supplied normal.
    ///
    /// A missing ground normal clears the accumulator. Slopes above 60 and 80
    /// degrees replace the horizontal displacement at the steep speeds, while
    /// slopes above 45 and 50 degrees add the shallow speeds along the unit
    /// normal's horizontal components. `ticks` scales the per-reference-tick
    /// slide for non-reference frame deltas.
    pub(crate) fn accumulate_slope_slide(
        self,
        normal: Option<WorldVector>,
        ticks: f64,
    ) -> WorldVector {
        let Some(normal) = normal else {
            return WorldVector::ZERO;
        };
        let length = normal.length();

        if length <= f64::EPSILON {
            return WorldVector::ZERO;
        }

        let unit = normal.scale(1.0 / length);

        self.accumulate_slope_band(unit, normal.slope_degrees(), ticks.max(0.0))
    }

    /// Applies one recovered slope-angle band to the current accumulator.
    fn accumulate_slope_band(self, unit: WorldVector, angle: f64, ticks: f64) -> WorldVector {
        if angle > VERY_STEEP_DEGREES {
            return unit.horizontal_slide(VERY_STEEP_SPEED, ticks);
        }

        if angle > STEEP_DEGREES {
            return unit.horizontal_slide(STEEP_SPEED, ticks);
        }

        if angle > MODERATE_DEGREES {
            return self.add_horizontal_slide(unit, MODERATE_SPEED, ticks);
        }

        if angle > SHALLOW_DEGREES {
            return self.add_horizontal_slide(unit, SHALLOW_SPEED, ticks);
        }

        WorldVector::ZERO
    }

    /// Returns a horizontal replacement displacement along the unit normal.
    fn horizontal_slide(self, speed: f64, ticks: f64) -> WorldVector {
        WorldVector::horizontal(self.x * speed * ticks, self.z * speed * ticks)
    }

    /// Adds one horizontal slide displacement to this accumulator.
    fn add_horizontal_slide(self, unit: WorldVector, speed: f64, ticks: f64) -> WorldVector {
        let slide = unit.horizontal_slide(speed, ticks);

        WorldVector::new(self.x + slide.x, self.y, self.z + slide.z)
    }

    /// Applies the recovered ninety-percent per-tick slide damping.
    pub(crate) fn damp_slope_slide(self) -> WorldVector {
        self.scale(SLIDE_DAMPING)
    }
}
