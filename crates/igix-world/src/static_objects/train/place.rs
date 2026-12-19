//! Coupler-chord placement and orientation for static train cars.

use igix_mission::OrientationAngles;

use super::super::spline_math::{add, length, normalize, scale, subtract};
use super::rail::RAW_UNITS_PER_METRE;

/// Distance below which a front/rear coupler chord is treated as degenerate.
const MIN_CHORD: f64 = 1.0e-9;

/// Lays one rail car on the chord between its couplers and applies displacement.
pub(super) fn place_car(
    front: [f64; 3],
    rear: [f64; 3],
    pivot_fraction: f64,
    displacement_x: f32,
    displacement_y: f32,
) -> ([f64; 3], OrientationAngles) {
    let delta = subtract(rear, front);
    let (matrix, mut position) = if length(delta) <= MIN_CHORD {
        ([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], front)
    } else {
        let (row0, row1, row2) = chord_frame(delta);
        let matrix = [
            -row2[0], row1[0], row0[0], -row2[1], row1[1], row0[1], -row2[2], row1[2], row0[2],
        ];
        let position = add(front, scale(delta, pivot_fraction));

        (matrix, position)
    };
    let across = f64::from(displacement_x) * RAW_UNITS_PER_METRE;
    let up = f64::from(displacement_y) * RAW_UNITS_PER_METRE;
    let side = [matrix[1], matrix[4], matrix[7]];
    let up_axis = [matrix[2], matrix[5], matrix[8]];

    position = add(position, add(scale(side, across), scale(up_axis, up)));

    (position, orientation_from_matrix(matrix))
}

/// Builds the orthonormal rows the car orientation matrix is assembled from.
fn chord_frame(direction: [f64; 3]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (sx, sy) = if direction[0] == 0.0 && direction[1] == 0.0 {
        (0.0, 1.0)
    } else {
        let side = normalize([direction[1], -direction[0], 0.0], [0.0, 1.0, 0.0]);

        (side[0], side[1])
    };
    let ax = direction[2] * sy;
    let ay = -direction[2] * sx;
    let az = sx * direction[1] - sy * direction[0];
    let row0 = zero_safe_normalize([ax, ay, az]);
    let bx = az * direction[1] - ay * direction[2];
    let by = -(az * direction[0] - ax * direction[2]);
    let bz = ay * direction[0] - ax * direction[1];
    let row1 = zero_safe_normalize([bx, by, bz]);
    let cx = bz * row0[1] - by * row0[2];
    let cy = -(bz * row0[0] - bx * row0[2]);
    let cz = by * row0[0] - bx * row0[1];
    let row2 = zero_safe_normalize([cx, cy, cz]);

    (row0, row1, row2)
}

/// Normalizes a direction while leaving an exactly zero vector unchanged.
fn zero_safe_normalize(vector: [f64; 3]) -> [f64; 3] {
    if vector[0] == 0.0 && vector[1] == 0.0 && vector[2] == 0.0 {
        vector
    } else {
        normalize(vector, vector)
    }
}

/// Converts a row-major orientation matrix into raw `Rz * Ry * Rx` angles.
fn orientation_from_matrix(matrix: [f64; 9]) -> OrientationAngles {
    let horizontal = matrix[0].hypot(matrix[3]);
    let second = (-matrix[6]).clamp(-1.0, 1.0).asin() as f32;

    if horizontal <= MIN_CHORD {
        let sin_pitch = -matrix[6].signum();
        let first = matrix[1].atan2(matrix[4] * sin_pitch) as f32;

        return OrientationAngles {
            first,
            second,
            third: 0.0,
        };
    }

    OrientationAngles {
        first: matrix[7].atan2(matrix[8]) as f32,
        second,
        third: matrix[3].atan2(matrix[0]) as f32,
    }
}
