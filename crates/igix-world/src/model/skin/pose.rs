//! Static first-frame skeleton pose evaluation and vertex skinning.

use igix_core::RenderPosition;
use igix_formats_mef::{MefModel, VertexExtra};

use crate::error::WorldError;
use crate::geometry::SceneNormal;

use super::super::mesh::RAW_UNITS_PER_METRE;
use super::AnimationSet;

/// One posed bone rotation and translation in model-local raw units.
#[derive(Clone, Copy)]
struct BonePose {
    /// Row-major rotation matrix.
    rotation: [f32; 9],

    /// World-space bone origin in raw model units.
    position: [f32; 3],
}

/// One skinned base vertex in model-local engine space.
pub(crate) struct PosedSkinnedVertex {
    /// Posed position in model-local engine metres.
    pub position: RenderPosition,

    /// Posed normal in model-local engine coordinates.
    pub normal: SceneNormal,
}

/// Poses every base vertex of a format-1 model with the selected stand clip.
pub(crate) fn pose_skinned_vertices(
    model: &MefModel<'_>,
    set: &AnimationSet,
    stand_animation: i32,
    input: &str,
) -> Result<Vec<PosedSkinnedVertex>, WorldError> {
    let base_count = usize::try_from(model.geometry_counts().base_vertex_count())
        .unwrap_or_default()
        .min(model.vertices().len());

    if base_count != model.geometry_counts().base_vertex_count() as usize {
        return Err(WorldError::format(
            input,
            Some(0),
            "base vertex count exceeds decoded VRTX records",
        ));
    }

    let poses = evaluate_poses(set, stand_animation);
    let mut skinned = skin_base_vertices(model, &poses, base_count, input)?;

    apply_extra_influences(model, &poses, base_count, &mut skinned.positions, input)?;

    Ok(skinned
        .positions
        .into_iter()
        .zip(skinned.normals)
        .map(|(position, normal)| convert_posed_vertex(position, normal))
        .collect())
}

/// Base-vertex skinning output split into positions and normals.
struct SkinnedBase {
    /// Raw-space positions after single-bone skinning.
    positions: Vec<[f32; 3]>,

    /// Raw-space normals after bone rotation.
    normals: Vec<[f32; 3]>,
}

/// Evaluates the skeleton hierarchy into world-space bone poses.
fn evaluate_poses(set: &AnimationSet, stand_animation: i32) -> Vec<BonePose> {
    let clip = set.clips.get(&stand_animation);
    let mut poses: Vec<BonePose> = Vec::with_capacity(set.parents.len());

    for (bone, &parent) in set.parents.iter().enumerate() {
        let (parent_rotation, parent_position) = if parent < 0 {
            (identity_rotation(), [0.0; 3])
        } else {
            let parent_pose = poses[parent as usize];

            (parent_pose.rotation, parent_pose.position)
        };
        let translated = rotate(parent_rotation, set.rest_translations[bone]);
        let position = [
            parent_position[0] + translated[0],
            parent_position[1] + translated[1],
            parent_position[2] + translated[2],
        ];
        let local = clip
            .and_then(|frame| frame.rotations.get(bone))
            .map_or_else(identity_rotation, |quaternion| {
                quaternion_to_rotation(*quaternion)
            });

        poses.push(BonePose {
            rotation: multiply_rotation(parent_rotation, local),
            position,
        });
    }

    poses
}

/// Skins each base vertex with its single bone and trailing scale factor.
fn skin_base_vertices(
    model: &MefModel<'_>,
    poses: &[BonePose],
    base_count: usize,
    input: &str,
) -> Result<SkinnedBase, WorldError> {
    let mut positions = Vec::with_capacity(base_count);
    let mut normals = Vec::with_capacity(base_count);

    for vertex in &model.vertices()[..base_count] {
        let VertexExtra::Skin {
            weight, bone_index, ..
        } = vertex.extra
        else {
            return Err(missing_skin_fields(input));
        };
        let pose = bone_pose(poses, bone_index, input)?;
        let position = transform_position(
            pose,
            [vertex.position.x, vertex.position.y, vertex.position.z],
        );

        positions.push([
            position[0] * weight,
            position[1] * weight,
            position[2] * weight,
        ]);
        normals.push(rotate(
            pose.rotation,
            [vertex.normal.x, vertex.normal.y, vertex.normal.z],
        ));
    }

    Ok(SkinnedBase { positions, normals })
}

/// Builds the format error for a base vertex lacking skin binding fields.
fn missing_skin_fields(input: &str) -> WorldError {
    WorldError::format(
        input,
        Some(0),
        "format-1 base vertex is missing skin binding fields",
    )
}

/// Accumulates extra weighted influences into their target base positions.
fn apply_extra_influences(
    model: &MefModel<'_>,
    poses: &[BonePose],
    base_count: usize,
    positions: &mut [[f32; 3]],
    input: &str,
) -> Result<(), WorldError> {
    for vertex in &model.vertices()[base_count..] {
        let VertexExtra::Skin {
            weight,
            output_index,
            bone_index,
        } = vertex.extra
        else {
            continue;
        };
        let target = output_index as usize;

        if target >= base_count {
            continue;
        }

        let pose = bone_pose(poses, bone_index, input)?;
        let contribution = transform_position(
            pose,
            [vertex.position.x, vertex.position.y, vertex.position.z],
        );

        for (channel, value) in contribution.iter().enumerate() {
            positions[target][channel] += weight * value;
        }
    }

    Ok(())
}

/// Applies one bone rotation and translation to a raw-space point.
fn transform_position(pose: &BonePose, point: [f32; 3]) -> [f32; 3] {
    let rotated = rotate(pose.rotation, point);

    [
        rotated[0] + pose.position[0],
        rotated[1] + pose.position[1],
        rotated[2] + pose.position[2],
    ]
}

/// Returns one bone pose while rejecting an out-of-range skin index.
fn bone_pose<'a>(
    poses: &'a [BonePose],
    bone_index: u16,
    input: &str,
) -> Result<&'a BonePose, WorldError> {
    poses.get(bone_index as usize).ok_or_else(|| {
        WorldError::format(
            input,
            Some(0),
            format!("skinned model references absent bone {bone_index}"),
        )
    })
}

/// Converts one raw posed vertex into model-local engine coordinates.
fn convert_posed_vertex(position: [f32; 3], normal: [f32; 3]) -> PosedSkinnedVertex {
    PosedSkinnedVertex {
        position: RenderPosition {
            x: position[0] / RAW_UNITS_PER_METRE,
            y: position[2] / RAW_UNITS_PER_METRE,
            z: -position[1] / RAW_UNITS_PER_METRE,
        },
        normal: SceneNormal {
            x: normal[0],
            y: normal[2],
            z: -normal[1],
        }
        .normalized(),
    }
}

/// Returns the identity 3x3 row-major rotation matrix.
fn identity_rotation() -> [f32; 9] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
}

/// Converts one `[x, y, z, w]` quaternion into a row-major rotation matrix.
fn quaternion_to_rotation(quaternion: [f32; 4]) -> [f32; 9] {
    let [x, y, z, w] = quaternion;
    let magnitude = (x * x + y * y + z * z + w * w).sqrt();

    if magnitude <= 1.0e-12 {
        return identity_rotation();
    }

    let (x, y, z, w) = (x / magnitude, y / magnitude, z / magnitude, w / magnitude);
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, xw) = (x * y * 2.0, x * z * 2.0, x * w * 2.0);
    let (yz, yw, zw) = (y * z * 2.0, y * w * 2.0, z * w * 2.0);

    [
        1.0 - (yy + zz) * 2.0,
        xy - zw,
        xz + yw,
        xy + zw,
        1.0 - (xx + zz) * 2.0,
        yz - xw,
        xz - yw,
        yz + xw,
        1.0 - (xx + yy) * 2.0,
    ]
}

/// Multiplies two row-major 3x3 rotation matrices.
fn multiply_rotation(left: [f32; 9], right: [f32; 9]) -> [f32; 9] {
    let left_rows = left.as_chunks::<3>().0;
    let right_rows = right.as_chunks::<3>().0;
    let mut output = [0.0; 9];

    for row in 0..3 {
        let columns = [
            [right_rows[0][0], right_rows[1][0], right_rows[2][0]],
            [right_rows[0][1], right_rows[1][1], right_rows[2][1]],
            [right_rows[0][2], right_rows[1][2], right_rows[2][2]],
        ];

        for column in 0..3 {
            output[row * 3 + column] = dot3(left_rows[row], columns[column]);
        }
    }

    output
}

/// Rotates one raw-space vector by a row-major 3x3 matrix.
fn rotate(matrix: [f32; 9], vector: [f32; 3]) -> [f32; 3] {
    let rows = matrix.as_chunks::<3>().0;

    [
        dot3(rows[0], vector),
        dot3(rows[1], vector),
        dot3(rows[2], vector),
    ]
}

/// Returns the dot product of two three-component vectors.
fn dot3(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}
