//! Raw-space frame interpolation and cubic Hermite helpers for spline deformation.

use igix_core::RawPosition;
use igix_mission::OrientationAngles;

/// Axis-aligned orthonormal frame in raw z-up world space.
#[derive(Debug, Clone, Copy)]
pub(super) struct SplineFrame {
    /// Forward/local-X axis.
    forward: [f64; 3],

    /// Side/local-Y axis.
    side: [f64; 3],

    /// Up/local-Z axis.
    up: [f64; 3],
}

impl SplineFrame {
    /// Returns the local forward axis vector.
    pub(super) fn forward(self) -> [f64; 3] {
        self.forward
    }

    /// Returns the local side axis vector.
    pub(super) fn side(self) -> [f64; 3] {
        self.side
    }

    /// Returns the local up axis vector.
    pub(super) fn up(self) -> [f64; 3] {
        self.up
    }

    /// Builds a frame from a forward direction and an up hint.
    pub(super) fn from_forward(forward: [f64; 3], up_hint: [f64; 3]) -> Self {
        let forward = normalize(forward, [1.0, 0.0, 0.0]);
        let mut up = subtract(up_hint, scale(forward, dot(up_hint, forward)));

        if dot(up, up) < 1.0e-12 {
            let fallback = if forward[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };

            up = subtract(fallback, scale(forward, dot(fallback, forward)));
        }

        let up = normalize(up, [0.0, 0.0, 1.0]);
        let side = normalize(cross(up, forward), [0.0, 1.0, 0.0]);
        let up = normalize(cross(forward, side), [0.0, 0.0, 1.0]);

        Self { forward, side, up }
    }

    /// Builds a frame from raw waypoint Euler angles using Rz*Ry*Rx columns.
    pub(super) fn from_angles(angles: OrientationAngles) -> Self {
        let (sin_a, cos_a) = f64::from(angles.first).sin_cos();
        let (sin_b, cos_b) = f64::from(angles.second).sin_cos();
        let (sin_c, cos_c) = f64::from(angles.third).sin_cos();
        let forward = [cos_c * cos_b, sin_c * cos_b, -sin_b];
        let side = [
            cos_c * sin_b * sin_a - sin_c * cos_a,
            sin_c * sin_b * sin_a + cos_c * cos_a,
            cos_b * sin_a,
        ];
        let up = [
            cos_c * sin_b * cos_a + sin_c * sin_a,
            sin_c * sin_b * cos_a - cos_c * sin_a,
            cos_b * cos_a,
        ];

        Self { forward, side, up }
    }

    /// Interpolates and orthonormalizes a sample frame along a curve.
    pub(super) fn blend(start: Self, end: Self, forward: [f64; 3], t: f64) -> Self {
        let up_hint = add(scale(start.up(), 1.0 - t), scale(end.up(), t));

        Self::from_forward(forward, up_hint)
    }
}

/// Projects a raw world position onto its three coordinate components.
pub(super) fn point(position: RawPosition) -> [f64; 3] {
    [position.x, position.y, position.z]
}

/// Adds two vectors component-wise.
pub(super) fn add(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

/// Subtracts the second vector from the first.
pub(super) fn subtract(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

/// Multiplies each vector component by a scalar.
pub(super) fn scale(vector: [f64; 3], factor: f64) -> [f64; 3] {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

/// Returns the inner product of two vectors.
pub(super) fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

/// Returns a right-handed cross product.
pub(super) fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

/// Returns the Euclidean magnitude of a vector.
pub(super) fn length(vector: [f64; 3]) -> f64 {
    dot(vector, vector).sqrt()
}

/// Scales a vector to unit length, substituting fallback when degenerate.
pub(super) fn normalize(vector: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let len = length(vector);

    if len <= 1.0e-12 {
        fallback
    } else {
        scale(vector, 1.0 / len)
    }
}

/// Computes Hermite positions and derivatives for weights and control points.
pub(super) fn hermite_sample(
    start: RawPosition,
    end: RawPosition,
    tangent_start: [f64; 3],
    tangent_end: [f64; 3],
    t: f64,
) -> ([f64; 3], [f64; 3]) {
    let t2 = t * t;
    let t3 = t2 * t;
    let position_weights = [
        2.0 * t3 - 3.0 * t2 + 1.0,
        t3 - 2.0 * t2 + t,
        -2.0 * t3 + 3.0 * t2,
        t3 - t2,
    ];
    let derivative_weights = [
        6.0 * t2 - 6.0 * t,
        3.0 * t2 - 4.0 * t + 1.0,
        -6.0 * t2 + 6.0 * t,
        3.0 * t2 - 2.0 * t,
    ];
    let controls = [point(start), tangent_start, point(end), tangent_end];
    let position = weighted_sum(&controls, position_weights);
    let derivative = weighted_sum(&controls, derivative_weights);

    (position, derivative)
}

/// Evaluates a sum of control points scaled by four weights.
fn weighted_sum(controls: &[[f64; 3]; 4], weights: [f64; 4]) -> [f64; 3] {
    let mut result = [0.0_f64; 3];

    for (control, weight) in controls.iter().zip(weights) {
        result[0] += control[0] * weight;
        result[1] += control[1] * weight;
        result[2] += control[2] * weight;
    }

    result
}
