//! Raw-space frame interpolation and cubic Hermite helpers for spline deformation.

use igix_core::RawPosition;
use igix_mission::OrientationAngles;

pub(super) use crate::raw_math::{
    RawVector, add, cross, dot, from_position, length, normalize, raw_vector, scale, subtract,
};

/// Axis-aligned orthonormal frame in raw z-up world space.
#[derive(Debug, Clone, Copy)]
pub(super) struct SplineFrame {
    /// Forward/local-X axis.
    forward: RawVector,

    /// Side/local-Y axis.
    side: RawVector,

    /// Up/local-Z axis.
    up: RawVector,
}

impl SplineFrame {
    /// Returns the local forward axis vector.
    pub(super) fn forward(self) -> RawVector {
        self.forward
    }

    /// Returns the local side axis vector.
    pub(super) fn side(self) -> RawVector {
        self.side
    }

    /// Returns the local up axis vector.
    pub(super) fn up(self) -> RawVector {
        self.up
    }

    /// Builds a frame from a forward direction and an up hint.
    pub(super) fn from_forward(forward: RawVector, up_hint: RawVector) -> Self {
        let forward = normalize(forward, RawVector::X_AXIS);
        let mut up = subtract(up_hint, scale(forward, dot(up_hint, forward)));

        if dot(up, up) < 1.0e-12 {
            let fallback = if forward.z.abs() < 0.9 {
                RawVector::Z_AXIS
            } else {
                RawVector::X_AXIS
            };

            up = subtract(fallback, scale(forward, dot(fallback, forward)));
        }

        let up = normalize(up, RawVector::Z_AXIS);
        let side = normalize(cross(up, forward), RawVector::Y_AXIS);
        let up = normalize(cross(forward, side), RawVector::Z_AXIS);

        Self { forward, side, up }
    }

    /// Builds a frame from raw waypoint Euler angles using Rz*Ry*Rx columns.
    pub(super) fn from_angles(angles: OrientationAngles) -> Self {
        let (sin_a, cos_a) = f64::from(angles.first).sin_cos();
        let (sin_b, cos_b) = f64::from(angles.second).sin_cos();
        let (sin_c, cos_c) = f64::from(angles.third).sin_cos();
        let forward = RawVector {
            x: cos_c * cos_b,
            y: sin_c * cos_b,
            z: -sin_b,
        };
        let side = RawVector {
            x: cos_c * sin_b * sin_a - sin_c * cos_a,
            y: sin_c * sin_b * sin_a + cos_c * cos_a,
            z: cos_b * sin_a,
        };
        let up = RawVector {
            x: cos_c * sin_b * cos_a + sin_c * sin_a,
            y: sin_c * sin_b * cos_a - cos_c * sin_a,
            z: cos_b * cos_a,
        };

        Self { forward, side, up }
    }

    /// Interpolates and orthonormalizes a sample frame along a curve.
    pub(super) fn blend(start: Self, end: Self, forward: RawVector, t: f64) -> Self {
        let up_hint = add(scale(start.up(), 1.0 - t), scale(end.up(), t));

        Self::from_forward(forward, up_hint)
    }
}

/// Hermite sample position and derivative in raw world space.
#[derive(Debug, Clone, Copy)]
pub(super) struct HermiteSample {
    /// Interpolated position between the endpoint keys.
    pub(super) position: RawVector,

    /// Tangent derivative with respect to the segment parameter.
    pub(super) derivative: RawVector,
}

/// Four control points combined by cubic Hermite weights.
struct HermiteControls {
    /// Position at the start of the segment.
    start: RawVector,

    /// Outgoing tangent at the start of the segment.
    start_tangent: RawVector,

    /// Position at the end of the segment.
    end: RawVector,

    /// Incoming tangent at the end of the segment.
    end_tangent: RawVector,
}

/// Named cubic Hermite weights corresponding to each control point.
struct HermiteWeights {
    /// Weight applied to the start position.
    start: f64,

    /// Weight applied to the start tangent.
    start_tangent: f64,

    /// Weight applied to the end position.
    end: f64,

    /// Weight applied to the end tangent.
    end_tangent: f64,
}

/// Projects a raw world position onto its three coordinate components.
pub(super) fn point(position: RawPosition) -> RawVector {
    from_position(position)
}

/// Computes Hermite positions and derivatives for weights and control points.
pub(super) fn hermite_sample(
    start: RawPosition,
    end: RawPosition,
    tangent_start: RawVector,
    tangent_end: RawVector,
    t: f64,
) -> HermiteSample {
    let t2 = t * t;
    let t3 = t2 * t;
    let position_weights = HermiteWeights {
        start: 2.0 * t3 - 3.0 * t2 + 1.0,
        start_tangent: t3 - 2.0 * t2 + t,
        end: -2.0 * t3 + 3.0 * t2,
        end_tangent: t3 - t2,
    };
    let derivative_weights = HermiteWeights {
        start: 6.0 * t2 - 6.0 * t,
        start_tangent: 3.0 * t2 - 4.0 * t + 1.0,
        end: -6.0 * t2 + 6.0 * t,
        end_tangent: 3.0 * t2 - 2.0 * t,
    };
    let controls = HermiteControls {
        start: point(start),
        start_tangent: tangent_start,
        end: point(end),
        end_tangent: tangent_end,
    };
    let position = weighted_sum(&controls, position_weights);
    let derivative = weighted_sum(&controls, derivative_weights);

    HermiteSample {
        position,
        derivative,
    }
}

/// Evaluates a sum of control points scaled by four named Hermite weights.
fn weighted_sum(controls: &HermiteControls, weights: HermiteWeights) -> RawVector {
    let mut result = RawVector::default();

    for (control, weight) in [
        (controls.start, weights.start),
        (controls.start_tangent, weights.start_tangent),
        (controls.end, weights.end),
        (controls.end_tangent, weights.end_tangent),
    ] {
        result.x += control.x * weight;
        result.y += control.y * weight;
        result.z += control.z * weight;
    }

    result
}
