//! Raw-space frame interpolation and cubic Hermite helpers for spline deformation.

use igix_core::RawPosition;
use igix_mission::OrientationAngles;

pub(super) use crate::raw_math::RawVector;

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
        let forward = forward.normalize(RawVector::X_AXIS);
        let mut up = up_hint.subtract(forward.scale(up_hint.dot(forward)));

        if up.dot(up) < 1.0e-12 {
            let fallback = if forward.z.abs() < 0.9 {
                RawVector::Z_AXIS
            } else {
                RawVector::X_AXIS
            };

            up = fallback.subtract(forward.scale(fallback.dot(forward)));
        }

        let up = up.normalize(RawVector::Z_AXIS);
        let side = up.cross(forward).normalize(RawVector::Y_AXIS);
        let up = forward.cross(side).normalize(RawVector::Z_AXIS);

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
        let up_hint = start.up().scale(1.0 - t).add(end.up().scale(t));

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

impl HermiteSample {
    /// Computes Hermite positions and derivatives for weights and control points.
    pub(super) fn evaluate(
        start: RawPosition,
        end: RawPosition,
        tangent_start: RawVector,
        tangent_end: RawVector,
        t: f64,
    ) -> Self {
        let time_squared = t * t;
        let time_cubed = time_squared * t;
        let position_weights = HermiteWeights {
            start: 2.0 * time_cubed - 3.0 * time_squared + 1.0,
            start_tangent: time_cubed - 2.0 * time_squared + t,
            end: -2.0 * time_cubed + 3.0 * time_squared,
            end_tangent: time_cubed - time_squared,
        };
        let derivative_weights = HermiteWeights {
            start: 6.0 * time_squared - 6.0 * t,
            start_tangent: 3.0 * time_squared - 4.0 * t + 1.0,
            end: -6.0 * time_squared + 6.0 * t,
            end_tangent: 3.0 * time_squared - 2.0 * t,
        };
        let controls = HermiteControls {
            start: RawVector::from_position(start),
            start_tangent: tangent_start,
            end: RawVector::from_position(end),
            end_tangent: tangent_end,
        };
        let position = weighted_sum(&controls, position_weights);
        let derivative = weighted_sum(&controls, derivative_weights);

        Self {
            position,
            derivative,
        }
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
