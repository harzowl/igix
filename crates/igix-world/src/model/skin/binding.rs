//! Format-1 raw skin bindings and per-clip evaluated section vertices.

use igix_core::RenderPosition;
use igix_formats_mef::{MefModel, VertexExtra};

use crate::error::WorldError;
use crate::geometry::{SceneNormal, SceneRotation};

use super::super::mesh::RAW_UNITS_PER_METRE;
use super::pose::{
    BonePose, evaluate_bone_poses, evaluate_bone_poses_anchored, evaluate_default_poses,
    raw_vector, rotate,
};
use super::{AnimationSet, RawVector};

/// One posed base vertex in model-local engine space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PosedSkinnedVertex {
    /// Posed position in model-local engine metres.
    pub(crate) position: RenderPosition,

    /// Posed normal in model-local engine coordinates.
    pub(crate) normal: SceneNormal,
}

/// Engine-space pose of one skeleton bone at a sampled clip time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BonePoseTransform {
    /// Bone origin in model-local engine metres.
    pub(crate) position: RenderPosition,

    /// Bone orientation in engine space.
    pub(crate) rotation: SceneRotation,
}

/// Evaluates one skeleton bone into model-local engine coordinates.
///
/// The raw row-major bone basis is conjugated into engine Y-up space and the
/// raw translation is converted at the same 4096-units-per-metre scale as the
/// mesh vertices.
pub(crate) fn pose_bone_transform(
    set: &AnimationSet,
    clip_id: i32,
    time_seconds: f32,
    bone_index: usize,
) -> Option<BonePoseTransform> {
    let poses = evaluate_bone_poses(set, clip_id, time_seconds);

    poses.get(bone_index).map(bone_pose_transform)
}

/// Evaluates one bone with planar root motion anchored at clip start.
pub(crate) fn pose_bone_transform_anchored(
    set: &AnimationSet,
    clip_id: i32,
    time_seconds: f32,
    bone_index: usize,
) -> Option<BonePoseTransform> {
    let poses = evaluate_bone_poses_anchored(set, clip_id, time_seconds);

    poses.get(bone_index).map(bone_pose_transform)
}

/// Converts one raw-space evaluated bone pose into engine-space coordinates.
fn bone_pose_transform(pose: &BonePose) -> BonePoseTransform {
    let rows = pose.rotation;

    // Bone matrices are row-major column-vector transforms; from_raw_basis
    // expects the transposed basis layout used by MEF attachment records.
    let basis = [
        rows.x_row.x,
        rows.y_row.x,
        rows.z_row.x,
        rows.x_row.y,
        rows.y_row.y,
        rows.z_row.y,
        rows.x_row.z,
        rows.y_row.z,
        rows.z_row.z,
    ];

    BonePoseTransform {
        position: RenderPosition {
            x: pose.position.x / RAW_UNITS_PER_METRE,
            y: pose.position.z / RAW_UNITS_PER_METRE,
            z: -pose.position.y / RAW_UNITS_PER_METRE,
        },
        rotation: SceneRotation::from_raw_basis(basis),
    }
}

/// Raw-space base vertex binding before animation evaluation.
#[derive(Debug, Clone, PartialEq)]
struct SkinBaseVertex {
    /// Raw model-local position in raw units.
    position: RawVector,

    /// Raw model-local normal.
    normal: RawVector,

    /// Primary skin weight.
    weight: f32,

    /// Primary bone index.
    bone_index: u16,
}

/// One extra weighted skin influence targeting a base vertex.
#[derive(Debug, Clone, PartialEq)]
struct SkinInfluence {
    /// Target base vertex index.
    output_index: usize,

    /// Raw model-local position in raw units.
    position: RawVector,

    /// Influence weight.
    weight: f32,

    /// Bone index driving this influence.
    bone_index: u16,
}

/// Raw skin data retained per format-1 model for runtime animation evaluation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModelSkin {
    /// Raw base vertices and primary bone bindings.
    base: Vec<SkinBaseVertex>,

    /// Additional weighted influences accumulated into base vertices.
    influences: Vec<SkinInfluence>,

    /// Base-vertex span for each decoded mesh section.
    section_spans: Vec<(usize, usize)>,
}

impl ModelSkin {
    /// Extracts raw skin bindings and section spans from one parsed format-1 model.
    pub(crate) fn from_model(model: &MefModel<'_>, input: &str) -> Result<Self, WorldError> {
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

        let mut base = Vec::with_capacity(base_count);

        for vertex in &model.vertices()[..base_count] {
            let VertexExtra::Skin {
                weight, bone_index, ..
            } = vertex.extra
            else {
                return Err(missing_skin_fields(input));
            };

            base.push(SkinBaseVertex {
                position: raw_vector(vertex.position.x, vertex.position.y, vertex.position.z),
                normal: raw_vector(vertex.normal.x, vertex.normal.y, vertex.normal.z),
                weight,
                bone_index,
            });
        }

        let mut influences = Vec::new();

        for vertex in &model.vertices()[base_count..] {
            let VertexExtra::Skin {
                weight,
                output_index,
                bone_index,
            } = vertex.extra
            else {
                continue;
            };

            if (output_index as usize) < base_count {
                influences.push(SkinInfluence {
                    output_index: output_index as usize,
                    position: raw_vector(vertex.position.x, vertex.position.y, vertex.position.z),
                    weight,
                    bone_index,
                });
            }
        }

        let section_spans = model
            .sections()
            .iter()
            .map(|section| {
                (
                    usize::from(section.vertex_base()),
                    usize::from(section.vertex_count()),
                )
            })
            .collect();

        Ok(Self {
            base,
            influences,
            section_spans,
        })
    }

    /// Poses every base vertex for one clip and time into model-local engine space.
    #[cfg(test)]
    pub(crate) fn pose_base_vertices(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> Vec<PosedSkinnedVertex> {
        self.pose_from_poses(&evaluate_bone_poses(set, clip_id, time_seconds))
    }

    /// Poses every base vertex with planar root motion anchored at clip start.
    pub(crate) fn pose_base_vertices_anchored(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> Vec<PosedSkinnedVertex> {
        self.pose_from_poses(&evaluate_bone_poses_anchored(set, clip_id, time_seconds))
    }

    /// Poses each decoded section at time zero for static mesh construction.
    pub(crate) fn pose_initial_sections(
        &self,
        set: &AnimationSet,
        clip_id: i32,
    ) -> Vec<PosedSkinnedVertex> {
        self.pose_from_poses(&evaluate_default_poses(set, clip_id))
    }

    /// Converts evaluated bone poses into model-local base vertices.
    fn pose_from_poses(&self, poses: &[BonePose]) -> Vec<PosedSkinnedVertex> {
        let (positions, normals) = self.skin_raw(poses);

        positions
            .into_iter()
            .zip(normals)
            .map(|(position, normal)| convert_raw_vertex(position, normal))
            .collect()
    }

    /// Returns raw posed base positions and normals after hierarchical skinning.
    fn skin_raw(&self, poses: &[BonePose]) -> (Vec<RawVector>, Vec<RawVector>) {
        let mut positions = Vec::with_capacity(self.base.len());
        let mut normals = Vec::with_capacity(self.base.len());

        for vertex in &self.base {
            let pose = poses.get(vertex.bone_index as usize);
            let position = pose.map_or(raw_vector(0.0, 0.0, 0.0), |bone| {
                transform_position(bone, vertex.position)
            });
            let normal = pose.map_or(vertex.normal, |bone| rotate(bone.rotation, vertex.normal));

            positions.push(raw_vector(
                position.x * vertex.weight,
                position.y * vertex.weight,
                position.z * vertex.weight,
            ));
            normals.push(normal);
        }

        self.apply_influences(poses, &mut positions);

        (positions, normals)
    }

    /// Accumulates extra weighted influences into base raw positions.
    fn apply_influences(&self, poses: &[BonePose], positions: &mut [RawVector]) {
        for influence in &self.influences {
            let Some(pose) = poses.get(influence.bone_index as usize) else {
                continue;
            };
            let contribution = transform_position(pose, influence.position);
            let target = &mut positions[influence.output_index];

            target.x += influence.weight * contribution.x;
            target.y += influence.weight * contribution.y;
            target.z += influence.weight * contribution.z;
        }
    }

    /// Poses every section independently for runtime mesh position updates.
    #[cfg(test)]
    pub(crate) fn pose_sections(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> Vec<Vec<RenderPosition>> {
        let posed = self.pose_base_vertices(set, clip_id, time_seconds);

        self.sections_from_posed(&posed).0
    }

    /// Poses every section with planar root motion anchored at clip start.
    pub(crate) fn pose_sections_and_normals_anchored(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> (Vec<Vec<RenderPosition>>, Vec<Vec<SceneNormal>>) {
        let posed = self.pose_base_vertices_anchored(set, clip_id, time_seconds);

        self.sections_from_posed(&posed)
    }

    /// Splits posed base vertices into per-section positions and normals.
    fn sections_from_posed(
        &self,
        posed: &[PosedSkinnedVertex],
    ) -> (Vec<Vec<RenderPosition>>, Vec<Vec<SceneNormal>>) {
        let mut positions = Vec::with_capacity(self.section_spans.len());
        let mut normals = Vec::with_capacity(self.section_spans.len());

        for &(start, count) in &self.section_spans {
            let end = start.saturating_add(count).min(posed.len());
            let Some(slice) = posed.get(start..end) else {
                positions.push(Vec::new());
                normals.push(Vec::new());
                continue;
            };

            positions.push(slice.iter().map(|vertex| vertex.position).collect());
            normals.push(slice.iter().map(|vertex| vertex.normal).collect());
        }

        (positions, normals)
    }
}

/// Builds the format error for a base vertex lacking skin binding fields.
fn missing_skin_fields(input: &str) -> WorldError {
    WorldError::format(
        input,
        Some(0),
        "format-1 base vertex is missing skin binding fields",
    )
}

/// Applies one bone rotation and translation to a raw-space point.
fn transform_position(pose: &BonePose, point: RawVector) -> RawVector {
    let rotated = rotate(pose.rotation, point);

    raw_vector(
        rotated.x + pose.position.x,
        rotated.y + pose.position.y,
        rotated.z + pose.position.z,
    )
}

/// Converts one raw posed vertex into model-local engine coordinates.
pub(crate) fn convert_raw_vertex(position: RawVector, normal: RawVector) -> PosedSkinnedVertex {
    PosedSkinnedVertex {
        position: RenderPosition {
            x: position.x / RAW_UNITS_PER_METRE,
            y: position.z / RAW_UNITS_PER_METRE,
            z: -position.y / RAW_UNITS_PER_METRE,
        },
        normal: SceneNormal {
            x: normal.x,
            y: normal.z,
            z: -normal.y,
        }
        .normalized(),
    }
}

/// Poses every base vertex of a format-1 model at time zero for initial mesh construction.
pub(crate) fn pose_skinned_vertices(
    model: &MefModel<'_>,
    set: &AnimationSet,
    stand_animation: i32,
    input: &str,
) -> Result<Vec<PosedSkinnedVertex>, WorldError> {
    let skin = ModelSkin::from_model(model, input)?;
    let clip_id = set
        .resolved_clip_id(stand_animation)
        .unwrap_or(stand_animation);

    Ok(skin.pose_initial_sections(set, clip_id))
}
