//! Raw attachment rotation-basis conversion into engine-space quaternions.

use igix_core::RenderPosition;

use super::{SceneDirection, SceneRotation, SceneTransform};

/// Raw three-component vector used by raw rotation-basis conversion.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RawVector {
    /// Component along raw X.
    pub(crate) x: f32,

    /// Component along raw Y.
    pub(crate) y: f32,

    /// Component along raw Z.
    pub(crate) z: f32,
}

impl RawVector {
    /// Unit raw vector pointing along positive X.
    pub(crate) const X_AXIS: Self = Self {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit raw vector pointing along positive Y.
    pub(crate) const Y_AXIS: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Unit raw vector pointing along positive Z.
    pub(crate) const Z_AXIS: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
}

/// Row-major rotation matrix with named row vectors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RotationMatrix {
    /// First matrix row mapping columns into the X component.
    pub(crate) first_row: RawVector,

    /// Second matrix row mapping columns into the Y component.
    pub(crate) second_row: RawVector,

    /// Third matrix row mapping columns into the Z component.
    pub(crate) third_row: RawVector,
}

impl SceneTransform {
    /// Creates a placement transform with identity rotation.
    #[must_use]
    pub fn from_translation(translation: RenderPosition) -> Self {
        Self {
            translation,
            rotation: SceneRotation::identity(),
        }
    }
}

impl SceneRotation {
    /// Builds a rotation mapping model-local axes to three world columns.
    #[must_use]
    pub fn from_columns(right: SceneDirection, up: SceneDirection, back: SceneDirection) -> Self {
        let matrix = RotationMatrix {
            first_row: RawVector {
                x: right.x,
                y: up.x,
                z: back.x,
            },
            second_row: RawVector {
                x: right.y,
                y: up.y,
                z: back.y,
            },
            third_row: RawVector {
                x: right.z,
                y: up.z,
                z: back.z,
            },
        };

        Self::from_engine_matrix(matrix)
    }

    /// Converts a stored raw model attachment rotation basis into engine space.
    ///
    /// The stored nine-float record is treated as three basis columns and
    /// orthonormalized in the same order as the model-part hierarchy, then
    /// conjugated through the raw z-up to engine Y-up axis mapping.
    #[must_use]
    pub(crate) fn from_raw_basis(matrix: RotationMatrix) -> Self {
        let basis = orthonormal_attachment_basis(matrix);
        let engine = raw_basis_to_engine(&basis);

        Self::from_engine_matrix(engine)
    }
}

/// Orthonormalizes a stored attachment matrix as three raw basis columns.
fn orthonormal_attachment_basis(matrix: RotationMatrix) -> RotationMatrix {
    let basis_x_axis = RawVector {
        x: matrix.first_row.x,
        y: matrix.second_row.x,
        z: matrix.third_row.x,
    };
    let basis_y_axis = RawVector {
        x: matrix.first_row.y,
        y: matrix.second_row.y,
        z: matrix.third_row.y,
    };
    let cross_axes = cross_vectors(basis_x_axis, basis_y_axis);
    let row1_raw = cross_vectors(cross_axes, basis_x_axis);
    let basis_row_x = normalize_vector(basis_x_axis, RawVector::X_AXIS);
    let basis_row_y = normalize_vector(row1_raw, RawVector::Y_AXIS);
    let basis_row_z = cross_vectors(basis_row_x, basis_row_y);

    RotationMatrix {
        first_row: basis_row_x,
        second_row: basis_row_y,
        third_row: basis_row_z,
    }
}

/// Conjugates a raw z-up rotation basis into engine Y-up coordinates.
fn raw_basis_to_engine(basis: &RotationMatrix) -> RotationMatrix {
    let mut columns = [RawVector::default(); 3];

    for (column, input) in [RawVector::X_AXIS, RawVector::Y_AXIS, RawVector::Z_AXIS]
        .iter()
        .enumerate()
    {
        let raw_input = RawVector {
            x: input.x,
            y: -input.z,
            z: input.y,
        };
        let raw_output = apply_rotation(basis, raw_input);

        columns[column] = RawVector {
            x: raw_output.x,
            y: raw_output.z,
            z: -raw_output.y,
        };
    }

    RotationMatrix {
        first_row: RawVector {
            x: columns[0].x,
            y: columns[1].x,
            z: columns[2].x,
        },
        second_row: RawVector {
            x: columns[0].y,
            y: columns[1].y,
            z: columns[2].y,
        },
        third_row: RawVector {
            x: columns[0].z,
            y: columns[1].z,
            z: columns[2].z,
        },
    }
}

/// Multiplies one row-major 3x3 basis by a column vector.
fn apply_rotation(matrix: &RotationMatrix, vector: RawVector) -> RawVector {
    RawVector {
        x: matrix.first_row.x * vector.x
            + matrix.first_row.y * vector.y
            + matrix.first_row.z * vector.z,
        y: matrix.second_row.x * vector.x
            + matrix.second_row.y * vector.y
            + matrix.second_row.z * vector.z,
        z: matrix.third_row.x * vector.x
            + matrix.third_row.y * vector.y
            + matrix.third_row.z * vector.z,
    }
}

/// Computes a three-component cross product.
fn cross_vectors(left: RawVector, right: RawVector) -> RawVector {
    let x = left.y * right.z - left.z * right.y;
    let y = left.z * right.x - left.x * right.z;
    let z = left.x * right.y - left.y * right.x;

    RawVector { x, y, z }
}

/// Normalizes a three-vector while keeping the supplied fallback on zero length.
fn normalize_vector(vector: RawVector, fallback: RawVector) -> RawVector {
    let length_squared = vector.x * vector.x + vector.y * vector.y + vector.z * vector.z;

    if length_squared <= f32::EPSILON {
        return fallback;
    }

    let inverse = length_squared.sqrt().recip();

    RawVector {
        x: vector.x * inverse,
        y: vector.y * inverse,
        z: vector.z * inverse,
    }
}
