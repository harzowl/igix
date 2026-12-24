//! Format-1 raw skin bindings and per-clip evaluated section vertices.

use igix_core::RenderPosition;
use igix_formats_mef::{MefModel, VertexExtra};

use crate::error::WorldError;
use crate::geometry::{RawVector as GeometryVector, RotationMatrix, SceneNormal, SceneRotation};

use super::super::mesh::RAW_UNITS_PER_METRE;
use super::pose::BonePose;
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

impl AnimationSet {
    /// Evaluates one skeleton bone into model-local engine coordinates.
    ///
    /// The raw row-major bone basis is conjugated into engine Y-up space and the
    /// raw translation is converted at the same 4096-units-per-metre scale as the
    /// mesh vertices.
    pub(crate) fn pose_bone_transform(
        &self,
        clip_id: i32,
        time_seconds: f32,
        bone_index: usize,
    ) -> Option<BonePoseTransform> {
        let poses = self.evaluate_bone_poses(clip_id, time_seconds);

        poses.get(bone_index).map(bone_pose_transform)
    }

    /// Evaluates one skeleton bone with the clip root translation applied.
    pub(crate) fn pose_bone_transform_with_root_motion(
        &self,
        clip_id: i32,
        time_seconds: f32,
        bone_index: usize,
    ) -> Option<BonePoseTransform> {
        let poses = self.evaluate_bone_poses_with_root_motion(clip_id, time_seconds);

        poses.get(bone_index).map(bone_pose_transform)
    }

    /// Evaluates one skeleton bone from a blended hierarchy with root motion.
    pub(crate) fn pose_bone_transform_blended_with_root_motion(
        &self,
        from_clip_id: i32,
        from_time_seconds: f32,
        to_clip_id: i32,
        to_time_seconds: f32,
        from_weight: f32,
        bone_index: usize,
    ) -> Option<BonePoseTransform> {
        let poses = self.evaluate_blended_bone_poses_with_root_motion(
            from_clip_id,
            from_time_seconds,
            to_clip_id,
            to_time_seconds,
            from_weight,
        );

        poses.get(bone_index).map(bone_pose_transform)
    }
}

/// Converts one raw-space evaluated bone pose into engine-space coordinates.
fn bone_pose_transform(pose: &BonePose) -> BonePoseTransform {
    let rows = pose.rotation;

    // Bone matrices are row-major column-vector transforms; from_raw_basis
    // expects the transposed basis layout used by MEF attachment records.
    let basis = RotationMatrix {
        first_row: GeometryVector {
            x: rows.x_row.x,
            y: rows.y_row.x,
            z: rows.z_row.x,
        },
        second_row: GeometryVector {
            x: rows.x_row.y,
            y: rows.y_row.y,
            z: rows.z_row.y,
        },
        third_row: GeometryVector {
            x: rows.x_row.z,
            y: rows.y_row.z,
            z: rows.z_row.z,
        },
    };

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

    /// Influence weight.
    weight: f32,

    /// Bone index driving this influence.
    bone_index: u16,

    /// Raw model-local position in raw units.
    position: RawVector,
}

/// Raw skin data retained per format-1 model for runtime animation evaluation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModelSkin {
    /// Raw base vertices and primary bone bindings.
    base: Vec<SkinBaseVertex>,

    /// Additional weighted influences accumulated into base vertices.
    influences: Vec<SkinInfluence>,

    /// Base-vertex span for each decoded mesh section.
    section_spans: Vec<SectionSpan>,
}

/// Base-vertex range covered by one decoded mesh section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SectionSpan {
    /// Index of the first base vertex in the section.
    start: usize,

    /// Number of consecutive base vertices in the section.
    count: usize,
}

/// Raw-space posed base positions and normals after skinning.
struct SkinRawPose {
    /// Skinned base vertex positions in raw model units.
    positions: Vec<RawVector>,

    /// Rotated base vertex normals in raw model coordinates.
    normals: Vec<RawVector>,
}

/// Per-section posed positions and normals in model-local engine space.
#[derive(Debug, Default)]
pub(crate) struct PosedSections {
    /// Vertex positions for each section in section order.
    pub(crate) positions: Vec<Vec<RenderPosition>>,

    /// Vertex normals matching each section's positions.
    pub(crate) normals: Vec<Vec<SceneNormal>>,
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
                position: RawVector::new(vertex.position.x, vertex.position.y, vertex.position.z),
                normal: RawVector::new(vertex.normal.x, vertex.normal.y, vertex.normal.z),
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
                    weight,
                    bone_index,
                    position: RawVector::new(
                        vertex.position.x,
                        vertex.position.y,
                        vertex.position.z,
                    ),
                });
            }
        }

        let section_spans = model
            .sections()
            .iter()
            .map(|section| SectionSpan {
                start: usize::from(section.vertex_base()),
                count: usize::from(section.vertex_count()),
            })
            .collect();

        Ok(Self {
            base,
            influences,
            section_spans,
        })
    }

    /// Returns one flag per skeleton bone reporting whether skin vertices bind it.
    pub(crate) fn skinned_bone_mask(&self, bone_count: usize) -> Vec<bool> {
        let mut mask = vec![false; bone_count];

        for vertex in &self.base {
            if let Some(flag) = mask.get_mut(usize::from(vertex.bone_index)) {
                *flag = true;
            }
        }

        for influence in &self.influences {
            if let Some(flag) = mask.get_mut(usize::from(influence.bone_index)) {
                *flag = true;
            }
        }

        mask
    }

    /// Poses every base vertex for one clip and time into model-local engine space.
    pub(crate) fn pose_base_vertices(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> Vec<PosedSkinnedVertex> {
        self.pose_from_poses(&set.evaluate_bone_poses(clip_id, time_seconds))
    }

    /// Poses each decoded section at time zero for static mesh construction.
    pub(crate) fn pose_initial_sections(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        preserve_root_motion: bool,
    ) -> Vec<PosedSkinnedVertex> {
        let poses = if preserve_root_motion {
            set.evaluate_default_poses_with_root_motion(clip_id)
        } else {
            set.evaluate_default_poses(clip_id)
        };

        self.pose_from_poses(&poses)
    }

    /// Converts evaluated bone poses into model-local base vertices.
    fn pose_from_poses(&self, poses: &[BonePose]) -> Vec<PosedSkinnedVertex> {
        let raw = self.skin_raw(poses);

        raw.positions
            .into_iter()
            .zip(raw.normals)
            .map(|(position, normal)| PosedSkinnedVertex::from_raw(position, normal))
            .collect()
    }

    /// Returns raw posed base positions and normals after hierarchical skinning.
    fn skin_raw(&self, poses: &[BonePose]) -> SkinRawPose {
        let mut positions = Vec::with_capacity(self.base.len());
        let mut normals = Vec::with_capacity(self.base.len());

        for vertex in &self.base {
            let pose = poses.get(vertex.bone_index as usize);
            let position = pose.map_or(RawVector::ZERO, |bone| {
                transform_position(bone, vertex.position)
            });
            let normal = pose.map_or(vertex.normal, |bone| bone.rotation.rotate(vertex.normal));

            positions.push(RawVector::new(
                position.x * vertex.weight,
                position.y * vertex.weight,
                position.z * vertex.weight,
            ));
            normals.push(normal);
        }

        self.apply_influences(poses, &mut positions);

        SkinRawPose { positions, normals }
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

        self.sections_from_posed(&posed).positions
    }

    /// Poses every section and normal for one clip time.
    pub(crate) fn pose_sections_and_normals(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> PosedSections {
        let posed = self.pose_base_vertices(set, clip_id, time_seconds);

        self.sections_from_posed(&posed)
    }

    /// Poses every section and normal with the clip root translation applied.
    ///
    /// The first-person HumanView rig preserves the authored root translation.
    pub(crate) fn pose_sections_and_normals_with_root_motion(
        &self,
        set: &AnimationSet,
        clip_id: i32,
        time_seconds: f32,
    ) -> PosedSections {
        let poses = set.evaluate_bone_poses_with_root_motion(clip_id, time_seconds);
        let posed = self.pose_from_poses(&poses);

        self.sections_from_posed(&posed)
    }

    /// Poses every section and normal from a blended hierarchy with root motion.
    pub(crate) fn pose_sections_and_normals_blended_with_root_motion(
        &self,
        set: &AnimationSet,
        from_clip_id: i32,
        from_time_seconds: f32,
        to_clip_id: i32,
        to_time_seconds: f32,
        from_weight: f32,
    ) -> PosedSections {
        let poses = set.evaluate_blended_bone_poses_with_root_motion(
            from_clip_id,
            from_time_seconds,
            to_clip_id,
            to_time_seconds,
            from_weight,
        );
        let posed = self.pose_from_poses(&poses);

        self.sections_from_posed(&posed)
    }

    /// Splits posed base vertices into per-section positions and normals.
    fn sections_from_posed(&self, posed: &[PosedSkinnedVertex]) -> PosedSections {
        let mut positions = Vec::with_capacity(self.section_spans.len());
        let mut normals = Vec::with_capacity(self.section_spans.len());

        for span in &self.section_spans {
            let end = span.start.saturating_add(span.count).min(posed.len());
            let Some(slice) = posed.get(span.start..end) else {
                positions.push(Vec::new());
                normals.push(Vec::new());
                continue;
            };

            positions.push(slice.iter().map(|vertex| vertex.position).collect());
            normals.push(slice.iter().map(|vertex| vertex.normal).collect());
        }

        PosedSections { positions, normals }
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
    let rotated = pose.rotation.rotate(point);

    RawVector::new(
        rotated.x + pose.position.x,
        rotated.y + pose.position.y,
        rotated.z + pose.position.z,
    )
}

impl PosedSkinnedVertex {
    /// Converts one raw posed vertex into model-local engine coordinates.
    pub(crate) fn from_raw(position: RawVector, normal: RawVector) -> Self {
        Self {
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
    pub(crate) fn pose_model(
        model: &MefModel<'_>,
        set: &AnimationSet,
        stand_animation: i32,
        input: &str,
        preserve_root_motion: bool,
    ) -> Result<Vec<Self>, WorldError> {
        let skin = ModelSkin::from_model(model, input)?;
        let clip_id = set
            .resolved_clip_id(stand_animation)
            .unwrap_or(stand_animation);

        Ok(skin.pose_initial_sections(set, clip_id, preserve_root_motion))
    }
}
