//! Merged static model batches and separate local-space dynamic sections.

use std::collections::HashSet;

use bevy::math::Vec3;
use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{BlendMode, MaterialDrawState, ModelPlacement, WorldScene};

use crate::mesh::model_batch_mesh;
use crate::scene::build::batch::{BatchBuilder, append_section, prepare_section};
use crate::scene::build::dynamic::{collect_dynamic_placement, collect_local_batches};
use crate::scene::build::images::TextureTable;
use crate::scene::build::viewmodel::build_view_model;
use crate::scene::data::{
    DynamicPlacementPlan, ModelBatchPlan, PresentationObjectPlan, PresentationVariantPlan,
    ViewModelPlan,
};

/// Outputs from building merged static batches and dynamic section meshes.
pub(crate) struct ModelBuildResult {
    /// Static merged batch meshes followed by dynamic local-space batch meshes.
    pub meshes: Vec<Mesh>,

    /// Material and culling plans for each static model batch.
    pub batches: Vec<ModelBatchPlan>,

    /// Dynamic placement descriptors referencing appended local-space meshes.
    pub dynamic_placements: Vec<DynamicPlacementPlan>,

    /// Selectable object model variants referencing appended local-space meshes.
    pub presentation_objects: Vec<PresentationObjectPlan>,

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

    /// Number of presentation objects with selectable model variants.
    pub presentation_object_count: usize,

    /// Number of presentation model variant entities or batches planned.
    pub presentation_variant_count: usize,
}

/// Builds merged static model meshes and dynamic local-space batch meshes.
pub(crate) fn build_models(world: &WorldScene, textures: &TextureTable) -> ModelBuildResult {
    let mut builders: Vec<BatchBuilder> = Vec::new();
    let mut local_meshes = Vec::new();
    let mut dynamic_placements = Vec::new();
    let mut presentation_objects = Vec::new();
    let (triangle_count, local_mesh_count) = collect_geometry(
        world,
        textures,
        &mut builders,
        &mut local_meshes,
        &mut dynamic_placements,
        &mut presentation_objects,
    );
    let presentation_variant_count = presentation_objects
        .iter()
        .map(|object| {
            object
                .variants
                .iter()
                .map(|variant| variant.batches.len())
                .sum::<usize>()
        })
        .sum();
    let mut result = ModelBuildResult {
        meshes: Vec::with_capacity(builders.len() + local_meshes.len()),
        batches: Vec::with_capacity(builders.len()),
        dynamic_placements,
        presentation_objects,
        view_model: ViewModelPlan::default(),
        mesh_count: 0,
        triangle_count,
        placement_count: world.placements.len(),
        entity_count: 0,
        skipped_count: count_empty_sections(world),
        material_count: 0,
        presentation_object_count: world.presentation_objects.len(),
        presentation_variant_count,
    };

    finish_batches(builders, &mut result);
    append_local_meshes(&mut result, local_meshes, local_mesh_count);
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
    local_meshes: &mut Vec<Mesh>,
    dynamic_placements: &mut Vec<DynamicPlacementPlan>,
    presentation_objects: &mut Vec<PresentationObjectPlan>,
) -> (usize, usize) {
    let mut triangle_count = 0;
    let presentation_tasks: HashSet<usize> = world
        .presentation_objects
        .iter()
        .map(|object| object.raw_task_index)
        .collect();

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
                local_meshes,
                dynamic_placements,
            );
            continue;
        }

        if presentation_tasks.contains(&placement.raw_task_index)
            && placement.attachment_path.is_empty()
        {
            continue;
        }

        triangle_count += collect_static_placement(placement, model, textures, builders);
    }

    let presentation_triangles =
        collect_presentation_objects(world, textures, local_meshes, presentation_objects);

    (triangle_count + presentation_triangles, local_meshes.len())
}

/// Builds local-space plans for every selectable presentation object variant.
fn collect_presentation_objects(
    world: &WorldScene,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
    presentation_objects: &mut Vec<PresentationObjectPlan>,
) -> usize {
    let mut triangle_count = 0;

    for object in &world.presentation_objects {
        let (variants, triangles) = collect_object_variants(world, object, textures, local_meshes);

        triangle_count += triangles;

        if variants.is_empty() {
            continue;
        }

        presentation_objects.push(PresentationObjectPlan {
            raw_task_index: object.raw_task_index,
            variants,
        });
    }

    triangle_count
}

/// Collects every decoded variant of one presentation object.
fn collect_object_variants(
    world: &WorldScene,
    object: &igix_world::PresentationObjectPlacement,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
) -> (Vec<PresentationVariantPlan>, usize) {
    let initial_kind = object.variants.first().map(|variant| variant.kind);
    let initial_model = world.placements.iter().find(|placement| {
        placement.raw_task_index == object.raw_task_index
            && placement.attachment_path.is_empty()
            && Some(placement.kind) == initial_kind
    });
    let mut variants = Vec::with_capacity(object.variants.len());
    let mut triangle_count = 0;

    for placement in &object.variants {
        let Some(model) = world.models.get(placement.mesh_index) else {
            continue;
        };
        let geometry = collect_local_batches(placement, model, textures, local_meshes);
        let active_initially = initial_model.is_some_and(|initial| {
            initial
                .model_name
                .eq_ignore_ascii_case(&placement.model_name)
        });

        triangle_count += geometry.triangle_count;
        variants.push(PresentationVariantPlan {
            model_name: placement.model_name.clone(),
            initial_transform: placement.transform,
            local_center: geometry.local_center,
            local_radius: geometry.local_radius,
            active_initially,
            batches: geometry.batches,
        });
    }

    (variants, triangle_count)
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
fn append_local_meshes(result: &mut ModelBuildResult, local_meshes: Vec<Mesh>, local_count: usize) {
    let offset = result.meshes.len();

    for placement in &mut result.dynamic_placements {
        for batch in &mut placement.batches {
            batch.mesh_index += offset;
        }
    }

    for object in &mut result.presentation_objects {
        for variant in &mut object.variants {
            for batch in &mut variant.batches {
                batch.mesh_index += offset;
            }
        }
    }

    result.meshes.extend(local_meshes);
    result.mesh_count += local_count;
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
