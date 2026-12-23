//! Local-space material batches for dynamic and presentation placements.

use bevy::math::Vec3;
use bevy::mesh::Mesh;
use igix_world::{
    BlendMode, DetailMeshCategory, MaterialDrawState, ModelMesh, ModelMeshSection, ModelPlacement,
};

use crate::scene::build::batch::{self, BatchBuilder};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{
    DynamicBatchPlan, DynamicLodLevelPlan, DynamicPlacementPlan, render_position_vec3,
};

/// Accumulating local-space batch for one placement material key.
struct LocalBatchBuilder {
    /// Legacy draw state with uniform lighting disabled.
    state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    lightmapped: bool,

    /// Model section indices concatenated into this batch.
    section_indices: Vec<usize>,

    /// Vertex and index buffers for concatenated sections.
    builder: BatchBuilder,
}

/// Local-space batch output shared by dynamic and presentation placements.
pub(super) struct LocalBatchGeometry {
    /// Triangle count across all emitted batches.
    pub(super) triangle_count: usize,

    /// Model-local culling sphere centre.
    pub(super) local_center: Vec3,

    /// Model-local culling sphere radius.
    pub(super) local_radius: f32,

    /// Emitted local-space material batches.
    pub(super) batches: Vec<DynamicBatchPlan>,
}

/// One loaded higher-LOD model resolved for a dynamic character placement.
pub(super) struct DynamicLodModel<'a> {
    /// Zero-based LOD level index.
    pub(super) level_index: usize,

    /// Loaded model mesh supplying this level.
    pub(super) model: &'a ModelMesh,
}

/// Creates local-space material batches for one dynamic placement.
pub(super) fn collect_dynamic_placement(
    placement_index: usize,
    placement: &ModelPlacement,
    model: &ModelMesh,
    lod_models: &[DynamicLodModel<'_>],
    textures: &TextureTable,
    instance_count: usize,
    dynamic_meshes: &mut Vec<Mesh>,
    dynamic_placements: &mut Vec<DynamicPlacementPlan>,
) -> usize {
    let geometry = LocalBatchGeometry::collect(placement, model, textures, dynamic_meshes);
    let mut lod_levels = Vec::with_capacity(lod_models.len());
    let mut triangle_count = geometry.triangle_count;

    for lod_model in lod_models {
        let lod_geometry =
            LocalBatchGeometry::collect(placement, lod_model.model, textures, dynamic_meshes);

        triangle_count += lod_geometry.triangle_count;
        lod_levels.push(DynamicLodLevelPlan {
            level_index: lod_model.level_index,
            local_center: lod_geometry.local_center,
            local_radius: lod_geometry.local_radius,
            batches: lod_geometry.batches,
        });
    }

    let has_lod = !lod_levels.is_empty();

    dynamic_placements.push(DynamicPlacementPlan {
        position: crate::scene::data::DynamicPlacementPosition {
            placement_index,
            raw_task_index: placement.raw_task_index,
            is_root: placement.attachment_path.is_empty(),
            local_center: geometry.local_center,
            local_radius: geometry.local_radius,
        },
        batches: geometry.batches,
        lod_levels,
        lod_model_name: has_lod.then(|| placement.model_name.clone()),
        lod_category: lod_category(placement.kind),
        instance_count: instance_count.max(1),
        initial_transform: placement.transform,
    });

    triangle_count
}

/// Maps one placement family to its recovered LOD scale category.
fn lod_category(kind: igix_world::PlacementKind) -> DetailMeshCategory {
    match kind {
        igix_world::PlacementKind::SplineSegment | igix_world::PlacementKind::Wire => {
            DetailMeshCategory::Spline
        }
        igix_world::PlacementKind::HumanSoldier
        | igix_world::PlacementKind::HumanSoldierFemale
        | igix_world::PlacementKind::HumanSoldierRpg => DetailMeshCategory::Bone,
        _ => DetailMeshCategory::Rigid,
    }
}

impl LocalBatchGeometry {
    /// Builds local-space material batches for one transient effect model.
    pub(super) fn collect_transient(
        model: &ModelMesh,
        textures: &TextureTable,
        dynamic_meshes: &mut Vec<Mesh>,
    ) -> Self {
        Self::collect_model(model, None, textures, dynamic_meshes)
    }

    /// Builds local-space material batches for one rigid placement variant.
    pub(super) fn collect(
        placement: &ModelPlacement,
        model: &ModelMesh,
        textures: &TextureTable,
        dynamic_meshes: &mut Vec<Mesh>,
    ) -> Self {
        Self::collect_model(model, Some(placement), textures, dynamic_meshes)
    }

    /// Builds local-space batches for one model with optional placement matching.
    fn collect_model(
        model: &ModelMesh,
        placement: Option<&ModelPlacement>,
        textures: &TextureTable,
        dynamic_meshes: &mut Vec<Mesh>,
    ) -> Self {
        let local_center = model
            .bounds
            .map_or(Vec3::ZERO, |bounds| render_position_vec3(bounds.center()));
        let local_radius = model.bounding_radius.max(0.01);
        let lighting_effect = match placement {
            Some(value) => value.shading.lighting_effect,
            None => Default::default(),
        };
        let mut batches = Vec::new();
        let mut triangle_count = 0;

        for (section_index, section) in model.sections.iter().enumerate() {
            let Some(binding) = placement
                .and_then(|value| batch::SectionBinding::prepare(value, section, textures))
                .or_else(|| batch::SectionBinding::prepare_transient(section, textures))
            else {
                continue;
            };
            let batch_index =
                find_or_create_batch(&mut batches, binding.state, binding.lightmapped);

            append_local_section(&mut batches[batch_index], placement, section, &binding);
            batches[batch_index].section_indices.push(section_index);
            triangle_count += section.indices.len() / 3;
        }

        let plans = finish_batches(batches, dynamic_meshes, lighting_effect);

        Self {
            triangle_count,
            local_center,
            local_radius,
            batches: plans,
        }
    }
}

/// Appends one model section to its shared local batch builder.
fn append_local_section(
    batch: &mut LocalBatchBuilder,
    placement: Option<&ModelPlacement>,
    section: &ModelMeshSection,
    binding: &batch::SectionBinding,
) {
    if let Some(placement) = placement {
        batch
            .builder
            .append_section(placement, section, binding, false);
    } else {
        batch.builder.append_transient_section(section, binding);
    }
}

/// Finds or creates one batch builder keyed by draw state and lightmap flag.
fn find_or_create_batch(
    batches: &mut Vec<LocalBatchBuilder>,
    state: MaterialDrawState,
    lightmapped: bool,
) -> usize {
    let sprite = state.blend == BlendMode::AlphaBlend;

    if let Some(index) = batches
        .iter()
        .position(|batch| batch.state == state && (sprite || batch.lightmapped == lightmapped))
    {
        return index;
    }

    let lightmapped = lightmapped || sprite;

    batches.push(LocalBatchBuilder {
        state,
        lightmapped,
        section_indices: Vec::new(),
        builder: BatchBuilder::new(state, lightmapped, Default::default()),
    });

    batches.len() - 1
}

/// Builds local meshes and batch plans from accumulated local batches.
fn finish_batches(
    batches: Vec<LocalBatchBuilder>,
    dynamic_meshes: &mut Vec<Mesh>,
    object_lighting: igix_world::PlacementLightingEffect,
) -> Vec<DynamicBatchPlan> {
    let mut plans = Vec::with_capacity(batches.len());

    for batch in batches {
        let mesh_index = dynamic_meshes.len();

        dynamic_meshes.push(crate::mesh::model_batch_mesh(
            &batch.builder.vertices,
            &batch.builder.indices,
        ));
        plans.push(DynamicBatchPlan {
            mesh_index,
            section_indices: batch.section_indices,
            lightmapped: batch.lightmapped,
            object_lighting,
            state: batch.state,
        });
    }

    plans
}
