//! Raw attachment rotation-basis conversion into engine-space quaternions.

use igix_core::RenderPosition;

use super::{SceneRotation, SceneTransform};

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
    /// Converts a stored raw model attachment rotation basis into engine space.
    ///
    /// The stored nine-float record is treated as three basis columns and
    /// orthonormalized in the same order as the model-part hierarchy, then
    /// conjugated through the raw z-up to engine Y-up axis mapping.
    #[must_use]
    pub(crate) fn from_raw_basis(matrix: [f32; 9]) -> Self {
        let basis = orthonormal_attachment_basis(matrix);
        let engine = raw_basis_to_engine(&basis);

        Self::from_engine_matrix(engine)
    }
}

/// Orthonormalizes a stored attachment matrix as three raw basis columns.
fn orthonormal_attachment_basis(matrix: [f32; 9]) -> [f32; 9] {
    let axis0 = [matrix[0], matrix[3], matrix[6]];
    let axis1 = [matrix[1], matrix[4], matrix[7]];
    let cross01 = cross3(axis0, axis1);
    let row1_raw = cross3(cross01, axis0);
    let row0 = normalize3(axis0, [1.0, 0.0, 0.0]);
    let row1 = normalize3(row1_raw, [0.0, 1.0, 0.0]);
    let row2 = cross3(row0, row1);

    [
        row0[0], row0[1], row0[2], row1[0], row1[1], row1[2], row2[0], row2[1], row2[2],
    ]
}

/// Conjugates a raw z-up rotation basis into engine Y-up coordinates.
fn raw_basis_to_engine(basis: &[f32; 9]) -> [f32; 9] {
    let mut columns = [[0.0_f32; 3]; 3];

    for (column, input) in [[1.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .iter()
        .enumerate()
    {
        let raw_input = [input[0], -input[2], input[1]];
        let raw_output = apply3(basis, raw_input);

        columns[column] = [raw_output[0], raw_output[2], -raw_output[1]];
    }

    [
        columns[0][0],
        columns[1][0],
        columns[2][0],
        columns[0][1],
        columns[1][1],
        columns[2][1],
        columns[0][2],
        columns[1][2],
        columns[2][2],
    ]
}

/// Multiplies one row-major 3x3 basis by a column vector.
fn apply3(matrix: &[f32; 9], vector: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * vector[0] + matrix[1] * vector[1] + matrix[2] * vector[2],
        matrix[3] * vector[0] + matrix[4] * vector[1] + matrix[5] * vector[2],
        matrix[6] * vector[0] + matrix[7] * vector[1] + matrix[8] * vector[2],
    ]
}

/// Computes a three-component cross product.
fn cross3(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    let x = left[1] * right[2] - left[2] * right[1];
    let y = left[2] * right[0] - left[0] * right[2];
    let z = left[0] * right[1] - left[1] * right[0];

    [x, y, z]
}

/// Normalizes a three-vector while keeping the supplied fallback on zero length.
fn normalize3(vector: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let length_squared = vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2];

    if length_squared <= f32::EPSILON {
        return fallback;
    }

    let inverse = length_squared.sqrt().recip();

    [
        vector[0] * inverse,
        vector[1] * inverse,
        vector[2] * inverse,
    ]
}
