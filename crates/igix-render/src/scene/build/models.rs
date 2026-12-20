//! Merged static model batches and separate local-space dynamic sections.

use bevy::math::Vec3;
use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{BlendMode, MaterialDrawState, ModelPlacement, WorldScene};

use crate::mesh::model_batch_mesh;
use crate::scene::build::batch::{BatchBuilder, append_section, prepare_section};
use crate::scene::build::dynamic::collect_dynamic_placement;
use crate::scene::build::images::TextureTable;
use crate::scene::build::viewmodel::build_view_model;
use crate::scene::data::{DynamicPlacementPlan, ModelBatchPlan, ViewModelPlan};

/// Outputs from building merged static batches and dynamic section meshes.
pub(crate) struct ModelBuildResult {
    /// Static merged batch meshes followed by dynamic local-space batch meshes.
    pub meshes: Vec<Mesh>,

    /// Material and culling plans for each static model batch.
    pub batches: Vec<ModelBatchPlan>,

    /// Dynamic placement descriptors referencing appended local-space meshes.
    pub dynamic_placements: Vec<DynamicPlacementPlan>,

    /// Camera-relative view-model batch plan.
    pub view_model: ViewModelPlan,

    /// Number of model meshes created across static batches and dynamic sections.
    pub mesh_count: usize,

    /// Total triangles across model meshes.
    pub triangle_count: usize,

    /// Number of source placements represented in the output.
    pub placement_count: usize,

    /// Number of model entities planned.
    pub entity_count: usize,

    /// Number of empty source sections skipped across unique models.
    pub skipped_count: usize,

    /// Number of shared model materials planned.
    pub material_count: usize,
}

/// Builds merged static model meshes and dynamic local-space batch meshes.
pub(crate) fn build_models(world: &WorldScene, textures: &TextureTable) -> ModelBuildResult {
    let mut builders: Vec<BatchBuilder> = Vec::new();
    let mut dynamic_meshes = Vec::new();
    let mut dynamic_placements = Vec::new();
    let (triangle_count, dynamic_count) = collect_geometry(
        world,
        textures,
        &mut builders,
        &mut dynamic_meshes,
        &mut dynamic_placements,
    );
    let mut result = ModelBuildResult {
        meshes: Vec::with_capacity(builders.len() + dynamic_meshes.len()),
        batches: Vec::with_capacity(builders.len()),
        dynamic_placements,
        view_model: ViewModelPlan::default(),
        mesh_count: 0,
        triangle_count,
        placement_count: world.placements.len(),
        entity_count: 0,
        skipped_count: count_empty_sections(world),
        material_count: 0,
    };

    finish_batches(builders, &mut result);
    append_dynamic_meshes(&mut result, dynamic_meshes, dynamic_count);
    result.view_model = build_view_model(world, textures, &mut result.meshes);
    result.entity_count = result.mesh_count;
    result.material_count = result.mesh_count;

    result
}

/// Accumulates static batches and dynamic section meshes across all placements.
fn collect_geometry(
    world: &WorldScene,
    textures: &TextureTable,
    builders: &mut Vec<BatchBuilder>,
    dynamic_meshes: &mut Vec<Mesh>,
    dynamic_placements: &mut Vec<DynamicPlacementPlan>,
) -> (usize, usize) {
    let mut triangle_count = 0;

    for (placement_index, placement) in world.placements.iter().enumerate() {
        let Some(model) = world.models.get(placement.mesh_index) else {
            continue;
        };

        if world.dynamics.is_dynamic_placement(placement_index) {
            triangle_count += collect_dynamic_placement(
                placement_index,
                placement,
                model,
                textures,
                dynamic_meshes,
                dynamic_placements,
            );
            continue;
        }

        triangle_count += collect_static_placement(placement, model, textures, builders);
    }

    (triangle_count, dynamic_meshes.len())
}

/// Appends one static placement's sections into shared material batches.
fn collect_static_placement(
    placement: &ModelPlacement,
    model: &igix_world::ModelMesh,
    textures: &TextureTable,
    builders: &mut Vec<BatchBuilder>,
) -> usize {
    let mut triangle_count = 0;

    for section in &model.sections {
        let Some(binding) = prepare_section(placement, section, textures) else {
            continue;
        };
        let batch_index = find_or_create_builder(builders, binding.state, binding.lightmapped);

        append_section(
            &mut builders[batch_index],
            placement,
            section,
            &binding,
            true,
        );
        triangle_count += section.indices.len() / 3;
    }

    triangle_count
}

/// Finds a matching batch builder or appends a new one.
fn find_or_create_builder(
    builders: &mut Vec<BatchBuilder>,
    state: MaterialDrawState,
    lightmapped: bool,
) -> usize {
    let sprite = state.blend == BlendMode::AlphaBlend;

    if let Some(index) = builders
        .iter()
        .position(|batch| batch.state == state && (sprite || batch.lightmapped == lightmapped))
    {
        return index;
    }

    // Sprite batches sample the object-lightmap atlas so lightmapped and
    // unlightmapped sections can share one camera-sorted transparent mesh,
    // while unlightmapped sections carry a sentinel UV that skips the sample.
    builders.push(BatchBuilder::new(state, lightmapped || sprite));

    builders.len() - 1
}

/// Converts builders into meshes, batch plans and culling bounds.
fn finish_batches(builders: Vec<BatchBuilder>, result: &mut ModelBuildResult) {
    for builder in builders {
        let mesh_index = result.meshes.len();
        let (cull_center, cull_radius) = cull_bounds(builder.min, builder.max);

        result
            .meshes
            .push(model_batch_mesh(&builder.vertices, &builder.indices));
        result.batches.push(ModelBatchPlan {
            mesh_index,
            state: builder.state,
            lightmapped: builder.lightmapped,
            cull_center,
            cull_radius,
        });
        result.mesh_count += 1;
    }
}

/// Appends dynamic section meshes and offsets their plan mesh indices.
fn append_dynamic_meshes(
    result: &mut ModelBuildResult,
    dynamic_meshes: Vec<Mesh>,
    dynamic_count: usize,
) {
    let offset = result.meshes.len();

    for placement in &mut result.dynamic_placements {
        for batch in &mut placement.batches {
            batch.mesh_index += offset;
        }
    }

    result.meshes.extend(dynamic_meshes);
    result.mesh_count += dynamic_count;
}

/// Computes bounding-sphere centre and radius from min and max corners.
fn cull_bounds(min: RenderPosition, max: RenderPosition) -> (Vec3, f32) {
    let center = Vec3::new(
        (min.x + max.x) * 0.5,
        (min.y + max.y) * 0.5,
        (min.z + max.z) * 0.5,
    );
    let radius = Vec3::new(
        (max.x - min.x) * 0.5,
        (max.y - min.y) * 0.5,
        (max.z - min.z) * 0.5,
    )
    .length();

    (center, radius)
}

/// Counts empty sections across unique world models.
fn count_empty_sections(world: &WorldScene) -> usize {
    world
        .models
        .iter()
        .flat_map(|model| model.sections.iter())
        .filter(|section| section.vertices.is_empty() || section.indices.is_empty())
        .count()
}
