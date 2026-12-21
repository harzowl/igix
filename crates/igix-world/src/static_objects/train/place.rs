//! Coupler-chord placement and orientation for static train cars.

use igix_mission::OrientationAngles;

use super::super::spline_math::RawVector;
use super::rail::RAW_UNITS_PER_METRE;

/// Distance below which a front/rear coupler chord is treated as degenerate.
const MIN_CHORD: f64 = 1.0e-9;

/// Placed rail car position and orientation derived from its coupler chord.
pub(super) struct PlacedCar {
    /// Raw-space car pivot position in project units.
    pub(super) position: RawVector,

    /// Car orientation converted from the chord frame.
    pub(super) orientation: OrientationAngles,
}

/// Row-major orientation matrix with named row vectors.
struct CarOrientationMatrix {
    /// First matrix row mapping columns into raw X.
    first_row: RawVector,

    /// Second matrix row mapping columns into raw Y.
    second_row: RawVector,

    /// Third matrix row mapping columns into raw Z.
    third_row: RawVector,
}

impl CarOrientationMatrix {
    /// Identity orientation matrix for a degenerate zero-length chord.
    fn identity() -> Self {
        Self {
            first_row: RawVector::X_AXIS,
            second_row: RawVector::Y_AXIS,
            third_row: RawVector::Z_AXIS,
        }
    }

    /// Assembles the car orientation matrix from orthonormal chord rows.
    fn from_chord_frame(frame: &ChordFrame) -> Self {
        Self {
            first_row: RawVector::new(-frame.third_row.x, frame.second_row.x, frame.first_row.x),
            second_row: RawVector::new(-frame.third_row.y, frame.second_row.y, frame.first_row.y),
            third_row: RawVector::new(-frame.third_row.z, frame.second_row.z, frame.first_row.z),
        }
    }
}

/// Orthonormal row vectors used to assemble a car orientation matrix.
struct ChordFrame {
    /// First chord-frame row used as the car forward axis.
    first_row: RawVector,

    /// Second chord-frame row used as the car side axis.
    second_row: RawVector,

    /// Third chord-frame row used as the car up axis.
    third_row: RawVector,
}

/// Candidate car matrix and pivot before coupler displacement.
struct CarPlacement {
    /// Orientation matrix derived from the coupler chord.
    matrix: CarOrientationMatrix,

    /// Pivot position along the coupler chord.
    position: RawVector,
}

impl PlacedCar {
    /// Lays one rail car on the chord between its couplers and applies displacement.
    pub(super) fn from_couplers(
        front: RawVector,
        rear: RawVector,
        pivot_fraction: f64,
        displacement_x: f32,
        displacement_y: f32,
    ) -> Self {
        let delta = rear.subtract(front);
        let placement = if delta.length() <= MIN_CHORD {
            CarPlacement {
                matrix: CarOrientationMatrix::identity(),
                position: front,
            }
        } else {
            let frame = chord_frame(delta);

            CarPlacement {
                matrix: CarOrientationMatrix::from_chord_frame(&frame),
                position: front.add(delta.scale(pivot_fraction)),
            }
        };
        let across = f64::from(displacement_x) * RAW_UNITS_PER_METRE;
        let up = f64::from(displacement_y) * RAW_UNITS_PER_METRE;
        let side = RawVector::new(
            placement.matrix.first_row.y,
            placement.matrix.second_row.y,
            placement.matrix.third_row.y,
        );
        let up_axis = RawVector::new(
            placement.matrix.first_row.z,
            placement.matrix.second_row.z,
            placement.matrix.third_row.z,
        );
        let position = placement
            .position
            .add(side.scale(across).add(up_axis.scale(up)));

        Self {
            position,
            orientation: orientation_from_matrix(placement.matrix),
        }
    }
}

/// Builds the orthonormal rows the car orientation matrix is assembled from.
fn chord_frame(direction: RawVector) -> ChordFrame {
    let (sx, sy) = if direction.x == 0.0 && direction.y == 0.0 {
        (0.0, 1.0)
    } else {
        let side = RawVector::new(direction.y, -direction.x, 0.0).normalize(RawVector::Y_AXIS);

        (side.x, side.y)
    };
    let ax = direction.z * sy;
    let ay = -direction.z * sx;
    let az = sx * direction.y - sy * direction.x;
    let basis_row_x = zero_safe_normalize(RawVector::new(ax, ay, az));
    let bx = az * direction.y - ay * direction.z;
    let by = -(az * direction.x - ax * direction.z);
    let bz = ay * direction.x - ax * direction.y;
    let basis_row_y = zero_safe_normalize(RawVector::new(bx, by, bz));
    let cx = bz * basis_row_x.y - by * basis_row_x.z;
    let cy = -(bz * basis_row_x.x - bx * basis_row_x.z);
    let cz = by * basis_row_x.x - bx * basis_row_x.y;
    let basis_row_z = zero_safe_normalize(RawVector::new(cx, cy, cz));

    ChordFrame {
        first_row: basis_row_x,
        second_row: basis_row_y,
        third_row: basis_row_z,
    }
}

/// Normalizes a direction while leaving an exactly zero vector unchanged.
fn zero_safe_normalize(vector: RawVector) -> RawVector {
    if vector.x == 0.0 && vector.y == 0.0 && vector.z == 0.0 {
        vector
    } else {
        vector.normalize(vector)
    }
}

/// Converts a row-major orientation matrix into raw `Rz * Ry * Rx` angles.
fn orientation_from_matrix(matrix: CarOrientationMatrix) -> OrientationAngles {
    let horizontal = matrix.first_row.x.hypot(matrix.second_row.x);
    let second = (-matrix.third_row.x).clamp(-1.0, 1.0).asin() as f32;

    if horizontal <= MIN_CHORD {
        let sin_pitch = -matrix.third_row.x.signum();
        let first = matrix.first_row.y.atan2(matrix.second_row.y * sin_pitch) as f32;

        return OrientationAngles {
            first,
            second,
            third: 0.0,
        };
    }

    OrientationAngles {
        first: matrix.third_row.y.atan2(matrix.third_row.z) as f32,
        second,
        third: matrix.second_row.x.atan2(matrix.first_row.x) as f32,
    }
}
