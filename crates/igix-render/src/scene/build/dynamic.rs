//! Local-space material batches for dynamic model placements.

use bevy::mesh::Mesh;
use igix_world::{BlendMode, MaterialDrawState, ModelMesh, ModelPlacement};

use crate::scene::build::batch::{self, BatchBuilder};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{DynamicBatchPlan, DynamicPlacementPlan, render_position_vec3};

/// Accumulating local-space batch for one dynamic placement material key.
struct DynamicBatchBuilder {
    /// Legacy draw state with uniform lighting disabled.
    state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    lightmapped: bool,

    /// Vertex and index buffers for concatenated sections.
    builder: BatchBuilder,

    /// Model section indices concatenated into this batch.
    section_indices: Vec<usize>,
}

/// Creates local-space material batches for one dynamic placement.
pub(super) fn collect_dynamic_placement(
    placement_index: usize,
    placement: &ModelPlacement,
    model: &ModelMesh,
    textures: &TextureTable,
    dynamic_meshes: &mut Vec<Mesh>,
    dynamic_placements: &mut Vec<DynamicPlacementPlan>,
) -> usize {
    let local_center = model.bounds.map_or(bevy::math::Vec3::ZERO, |bounds| {
        render_position_vec3(bounds.center())
    });
    let local_radius = model.bounding_radius.max(0.01);
    let mut batches = Vec::new();
    let mut triangle_count = 0;
    let mut vertex_offset = 0_usize;

    for (section_index, section) in model.sections.iter().enumerate() {
        let Some(binding) =
            batch::prepare_section(placement, section, textures, &mut vertex_offset)
        else {
            continue;
        };
        let batch_index = find_or_create_batch(&mut batches, binding.state, binding.lightmapped);

        batch::append_section(
            &mut batches[batch_index].builder,
            placement,
            section,
            &binding,
            false,
        );
        batches[batch_index].section_indices.push(section_index);
        triangle_count += section.indices.len() / 3;
    }

    let plans = finish_dynamic_batches(batches, dynamic_meshes);

    dynamic_placements.push(DynamicPlacementPlan {
        placement_index,
        initial_transform: placement.transform,
        local_center,
        local_radius,
        batches: plans,
    });

    triangle_count
}

/// Finds or creates one dynamic batch builder keyed by draw state and lightmap flag.
fn find_or_create_batch(
    batches: &mut Vec<DynamicBatchBuilder>,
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

    batches.push(DynamicBatchBuilder {
        state,
        lightmapped,
        builder: BatchBuilder::new(state, lightmapped),
        section_indices: Vec::new(),
    });

    batches.len() - 1
}

/// Builds local meshes and batch plans from accumulated dynamic batches.
fn finish_dynamic_batches(
    batches: Vec<DynamicBatchBuilder>,
    dynamic_meshes: &mut Vec<Mesh>,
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
            state: batch.state,
            lightmapped: batch.lightmapped,
        });
    }

    plans
}
