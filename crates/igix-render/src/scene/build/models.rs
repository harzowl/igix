//! Merged static model batches and separate local-space dynamic sections.

use std::collections::HashSet;

use bevy::math::Vec3;
use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{
    BlendMode, DetailMeshCategory, MaterialDrawState, ModelPlacement, PlacementKind, WorldScene,
};

use crate::mesh::model_batch_mesh;
use crate::scene::build::batch::{BatchBuilder, SectionBinding};
use crate::scene::build::dynamic::{
    DynamicLodModel, LocalBatchGeometry, collect_dynamic_placement,
};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{
    EffectModelPlan, LodLevelPlan, LodPlacementPlan, ModelBatchPlan, ModelPlacementPlans,
    PresentationObjectPlan, PresentationVariantPlan, ViewModelPlan,
};
use crate::systems::ObjectCullBound;

/// Built model meshes, batches, dynamic placements and build statistics.
pub(crate) struct ModelBuildSummary {
    /// Static merged batch meshes followed by dynamic local-space batch meshes.
    pub meshes: Vec<Mesh>,

    /// Material and culling plans for each static model batch.
    pub batches: Vec<ModelBatchPlan>,

    /// Dynamic, presentation and LOD placement descriptors.
    pub model_placements: ModelPlacementPlans,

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

/// Outputs from building merged static batches and dynamic section meshes.
pub(crate) struct ModelBuildResult {
    /// Built model meshes, batches, dynamic placements and build statistics.
    pub build_summary: ModelBuildSummary,

    /// Camera-relative view-model batch plan.
    pub view_model: ViewModelPlan,
}

impl ModelBuildResult {
    /// Builds merged static model meshes and dynamic local-space batch meshes.
    pub(crate) fn build(world: &WorldScene, textures: &TextureTable) -> Self {
        let mut builders: Vec<BatchBuilder> = Vec::new();
        let mut local_meshes = Vec::new();
        let mut model_placements = ModelPlacementPlans::default();
        let geometry = collect_geometry(
            world,
            textures,
            &mut builders,
            &mut local_meshes,
            &mut model_placements,
        );
        collect_effect_models(world, textures, &mut local_meshes, &mut model_placements);

        let presentation_variant_count = model_placements
            .presentation_objects
            .iter()
            .map(|object| {
                object
                    .variants
                    .iter()
                    .map(|variant| variant.batches.len())
                    .sum::<usize>()
            })
            .sum();
        let mut result = Self {
            build_summary: ModelBuildSummary {
                meshes: Vec::with_capacity(builders.len() + local_meshes.len()),
                batches: Vec::with_capacity(builders.len()),
                model_placements,
                mesh_count: 0,
                triangle_count: geometry.triangle_count,
                placement_count: world.geometry.placements.len(),
                entity_count: 0,
                skipped_count: count_empty_sections(world),
                material_count: 0,
                presentation_object_count: world.presentation.presentation_objects.len(),
                presentation_variant_count,
            },
            view_model: ViewModelPlan::default(),
        };

        finish_batches(builders, &mut result);
        append_local_meshes(&mut result, local_meshes, geometry.local_mesh_count);
        result.view_model = ViewModelPlan::build(world, textures, &mut result.build_summary.meshes);
        result.build_summary.entity_count = result.build_summary.mesh_count;
        result.build_summary.material_count = result.build_summary.mesh_count;

        result
    }
}

/// Triangle and local mesh totals from collecting all model geometry.
struct GeometryCounts {
    /// Triangles summed across static batches and dynamic or presentation sections.
    triangle_count: usize,

    /// Number of local-space meshes appended during collection.
    local_mesh_count: usize,
}

/// Accumulates static batches and dynamic section meshes across all placements.
fn collect_geometry(
    world: &WorldScene,
    textures: &TextureTable,
    builders: &mut Vec<BatchBuilder>,
    local_meshes: &mut Vec<Mesh>,
    plans: &mut ModelPlacementPlans,
) -> GeometryCounts {
    let presentation_tasks: HashSet<usize> = world
        .presentation
        .presentation_objects
        .iter()
        .map(|object| object.raw_task_index)
        .collect();
    let triangle_count = {
        let mut state = PlacementCollectState {
            builders,
            local_meshes,
            plans,
        };

        collect_placements(world, textures, &presentation_tasks, &mut state)
    };
    let presentation_triangles = collect_presentation_objects(
        world,
        textures,
        local_meshes,
        &mut plans.presentation_objects,
    );

    GeometryCounts {
        triangle_count: triangle_count + presentation_triangles,
        local_mesh_count: local_meshes.len(),
    }
}

/// Reports whether a placement is replaced by an initial presentation variant.
fn is_presentation_placement_initial(
    world: &WorldScene,
    placement: &ModelPlacement,
    presentation_tasks: &HashSet<usize>,
) -> bool {
    (presentation_tasks.contains(&placement.raw_task_index) && placement.attachment_path.is_empty())
        || is_presentation_attachment_initial(world, placement)
}

/// Reports whether a placement is the initial model of an attachment variant group.
fn is_presentation_attachment_initial(world: &WorldScene, placement: &ModelPlacement) -> bool {
    !placement.attachment_path.is_empty()
        && world
            .presentation
            .presentation_objects
            .iter()
            .any(|object| {
                object.raw_task_index == placement.raw_task_index
                    && object.model_instance_index == placement.model_instance_index
                    && object.attachment_path == placement.attachment_path
                    && object.variants.first().is_some_and(|initial| {
                        initial
                            .model_name
                            .eq_ignore_ascii_case(&placement.model_name)
                    })
            })
}

/// Mutable collection targets shared across placement routing.
struct PlacementCollectState<'a> {
    /// Static merged batch builders.
    builders: &'a mut Vec<BatchBuilder>,

    /// Local-space meshes appended for dynamic and LOD placements.
    local_meshes: &'a mut Vec<Mesh>,

    /// Dynamic, presentation and LOD placement plans.
    plans: &'a mut ModelPlacementPlans,
}

/// Collects static, dynamic and skipped placements in source order.
fn collect_placements(
    world: &WorldScene,
    textures: &TextureTable,
    presentation_tasks: &HashSet<usize>,
    state: &mut PlacementCollectState<'_>,
) -> usize {
    let mut triangle_count = 0;

    for (placement_index, placement) in world.geometry.placements.iter().enumerate() {
        let Some(model) = world.geometry.models.get(placement.mesh_index) else {
            continue;
        };

        triangle_count += collect_placement_entry(
            world,
            textures,
            presentation_tasks,
            state,
            placement_index,
            placement,
            model,
        );
    }

    triangle_count
}

/// Collects one placement into its dynamic, presentation, LOD or static path.
fn collect_placement_entry(
    world: &WorldScene,
    textures: &TextureTable,
    presentation_tasks: &HashSet<usize>,
    state: &mut PlacementCollectState<'_>,
    placement_index: usize,
    placement: &ModelPlacement,
    model: &igix_world::ModelMesh,
) -> usize {
    if world
        .presentation
        .dynamics
        .is_dynamic_placement(placement_index)
    {
        let instance_count = world
            .presentation
            .dynamics
            .rotor_copy_count(placement_index);
        let lod_models = dynamic_lod_models(world, placement);

        return collect_dynamic_placement(
            placement_index,
            placement,
            model,
            &lod_models,
            textures,
            instance_count,
            state.local_meshes,
            &mut state.plans.dynamic_placements,
        );
    }

    if is_presentation_placement_initial(world, placement, presentation_tasks) {
        return 0;
    }

    if should_collect_lod(world, placement) {
        return collect_lod_placement(
            world,
            placement,
            textures,
            state.local_meshes,
            &mut state.plans.lod_placements,
        );
    }

    collect_static_placement(placement, model, textures, state.builders)
}

/// Reports whether one static placement has a multi-level runtime LOD entry.
fn should_collect_lod(world: &WorldScene, placement: &ModelPlacement) -> bool {
    if placement.kind == PlacementKind::Wire {
        return false;
    }

    if placement.kind == PlacementKind::SplineSegment {
        return world
            .presentation
            .lod
            .generated_mesh_levels(placement.raw_task_index)
            .is_some_and(|levels| levels.len() > 1);
    }

    world
        .presentation
        .lod
        .has_multiple_levels(&placement.model_name)
}

/// One loaded mesh source selected for an LOD level plan.
struct LevelMeshSource {
    /// Zero-based LOD level index.
    level_index: usize,

    /// Index into `WorldGeometry::models`.
    mesh_index: usize,

    /// Model stem associated with this level.
    model_name: String,
}

/// Resolves every loaded mesh source for one placement's LOD chain.
fn resolve_level_meshes(
    world: &WorldScene,
    placement: &ModelPlacement,
) -> Option<Vec<LevelMeshSource>> {
    if placement.kind == PlacementKind::SplineSegment
        && let Some(levels) = world
            .presentation
            .lod
            .generated_mesh_levels(placement.raw_task_index)
    {
        return Some(
            levels
                .iter()
                .enumerate()
                .map(|(level_index, mesh_index)| LevelMeshSource {
                    level_index,
                    mesh_index: *mesh_index,
                    model_name: placement.model_name.clone(),
                })
                .collect(),
        );
    }

    let entry = world.presentation.lod.entry(&placement.model_name)?;

    Some(
        entry
            .levels
            .iter()
            .enumerate()
            .map(|(level_index, level)| LevelMeshSource {
                level_index,
                mesh_index: level.mesh_index,
                model_name: level.model_name.clone(),
            })
            .collect(),
    )
}

/// One built LOD level and its source triangle count.
struct BuiltLodLevel {
    /// Local-space level plan.
    plan: LodLevelPlan,

    /// Source triangles represented by this level.
    triangles: usize,
}

/// Builds one LOD level plan from a resolved model mesh source.
fn build_lod_level(
    world: &WorldScene,
    placement: &ModelPlacement,
    source: LevelMeshSource,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
) -> Option<BuiltLodLevel> {
    let model = world.geometry.models.get(source.mesh_index)?;
    let triangles = model
        .sections
        .iter()
        .map(|section| section.indices.len() / 3)
        .sum();
    let mut level_placement = placement.clone();

    level_placement.mesh_index = source.mesh_index;
    level_placement.model_name = source.model_name;

    let geometry = LocalBatchGeometry::collect(&level_placement, model, textures, local_meshes);

    Some(BuiltLodLevel {
        plan: LodLevelPlan {
            level_index: source.level_index,
            local_center: geometry.local_center,
            batches: geometry.batches,
        },
        triangles,
    })
}

/// Builds local-space LOD level plans for one static placement.
fn collect_lod_placement(
    world: &WorldScene,
    placement: &ModelPlacement,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
    lod_placements: &mut Vec<LodPlacementPlan>,
) -> usize {
    let Some(level_meshes) = resolve_level_meshes(world, placement) else {
        return 0;
    };
    let mut levels = Vec::with_capacity(level_meshes.len());
    let mut triangle_count = 0;

    for source in level_meshes {
        let Some(built) = build_lod_level(world, placement, source, textures, local_meshes) else {
            continue;
        };

        triangle_count += built.triangles;
        levels.push(built.plan);
    }

    if !levels.is_empty() {
        lod_placements.push(LodPlacementPlan {
            raw_task_index: placement.raw_task_index,
            model_name: placement.model_name.clone(),
            category: lod_category(placement.kind),
            initial_transform: placement.transform,
            object_radius: placement.local_radius,
            levels,
        });
    }

    triangle_count
}

/// Builds transient effect model batches in model-local coordinates.
fn collect_effect_models(
    world: &WorldScene,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
    plans: &mut ModelPlacementPlans,
) {
    for effect_model in &world.presentation.effect_models.models {
        let geometry =
            LocalBatchGeometry::collect_transient(&effect_model.mesh, textures, local_meshes);

        plans.effect_models.push(EffectModelPlan {
            model_name: effect_model.model_name.clone(),
            batches: geometry.batches,
        });
    }
}

/// Resolves higher skinned character LOD models loaded for one dynamic placement.
fn dynamic_lod_models<'a>(
    world: &'a WorldScene,
    placement: &ModelPlacement,
) -> Vec<DynamicLodModel<'a>> {
    if !matches!(
        placement.kind,
        PlacementKind::HumanSoldier
            | PlacementKind::HumanSoldierFemale
            | PlacementKind::HumanSoldierRpg
    ) {
        return Vec::new();
    }

    let Some(entry) = world.presentation.lod.entry(&placement.model_name) else {
        return Vec::new();
    };

    entry
        .levels
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(level_index, level)| {
            world
                .geometry
                .models
                .get(level.mesh_index)
                .map(|model| DynamicLodModel { level_index, model })
        })
        .collect()
}

/// Maps one placement family to its recovered LOD scale category.
fn lod_category(kind: PlacementKind) -> DetailMeshCategory {
    match kind {
        PlacementKind::SplineSegment | PlacementKind::Wire => DetailMeshCategory::Spline,
        PlacementKind::HumanSoldier
        | PlacementKind::HumanSoldierFemale
        | PlacementKind::HumanSoldierRpg => DetailMeshCategory::Bone,
        _ => DetailMeshCategory::Rigid,
    }
}

/// Builds local-space plans for every selectable presentation object variant.
fn collect_presentation_objects(
    world: &WorldScene,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
    presentation_objects: &mut Vec<PresentationObjectPlan>,
) -> usize {
    let mut triangle_count = 0;

    for object in &world.presentation.presentation_objects {
        let collected = collect_object_variants(world, object, textures, local_meshes);

        triangle_count += collected.triangle_count;

        if collected.variants.is_empty() {
            continue;
        }

        presentation_objects.push(PresentationObjectPlan {
            raw_task_index: object.raw_task_index,
            model_instance_index: object.model_instance_index,
            attachment_path: object.attachment_path.clone(),
            variants: collected.variants,
        });
    }

    triangle_count
}

/// Variant plans and triangle total collected for one presentation object.
struct PresentationVariantCollection {
    /// Variant plans in source order, omitting placements without model data.
    variants: Vec<PresentationVariantPlan>,

    /// Triangles summed across all collected variant batches.
    triangle_count: usize,
}

/// Collects every decoded variant of one presentation object.
fn collect_object_variants(
    world: &WorldScene,
    object: &igix_world::PresentationObjectPlacement,
    textures: &TextureTable,
    local_meshes: &mut Vec<Mesh>,
) -> PresentationVariantCollection {
    let initial_model_name = object.variants.first().map(|variant| &variant.model_name);
    let mut variants = Vec::with_capacity(object.variants.len());
    let mut triangle_count = 0;

    for placement in &object.variants {
        let Some(model) = world.geometry.models.get(placement.mesh_index) else {
            continue;
        };
        let geometry = LocalBatchGeometry::collect(placement, model, textures, local_meshes);
        let active_initially = initial_model_name
            .is_some_and(|initial| initial.eq_ignore_ascii_case(&placement.model_name));

        triangle_count += geometry.triangle_count;
        variants.push(PresentationVariantPlan {
            model_name: placement.model_name.clone(),
            local_center: geometry.local_center,
            local_radius: geometry.local_radius,
            active_initially,
            batches: geometry.batches,
            initial_transform: placement.transform,
        });
    }

    PresentationVariantCollection {
        variants,
        triangle_count,
    }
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
        let Some(binding) = SectionBinding::prepare(placement, section, textures) else {
            continue;
        };
        let batch_index = find_or_create_builder(
            builders,
            binding.state,
            binding.lightmapped,
            placement.shading.lighting_effect,
        );

        builders[batch_index].append_section(placement, section, &binding, true);
        triangle_count += section.indices.len() / 3;
    }

    triangle_count
}

/// Finds a matching batch builder or appends a new one.
fn find_or_create_builder(
    builders: &mut Vec<BatchBuilder>,
    state: MaterialDrawState,
    lightmapped: bool,
    lighting_effect: igix_world::PlacementLightingEffect,
) -> usize {
    let sprite = state.blend == BlendMode::AlphaBlend;

    if let Some(index) = builders.iter().position(|batch| {
        batch.state == state
            && batch.lighting_effect == lighting_effect
            && (sprite || batch.lightmapped == lightmapped)
    }) {
        return index;
    }

    // Sprite batches sample the object-lightmap atlas so lightmapped and
    // unlightmapped sections can share one camera-sorted transparent mesh,
    // while unlightmapped sections carry a sentinel UV that skips the sample.
    builders.push(BatchBuilder::new(
        state,
        lightmapped || sprite,
        lighting_effect,
    ));

    builders.len() - 1
}

/// Converts builders into meshes, batch plans and culling bounds.
fn finish_batches(builders: Vec<BatchBuilder>, result: &mut ModelBuildResult) {
    for builder in builders {
        let mesh_index = result.build_summary.meshes.len();
        let cull_bound = cull_bounds(builder.min, builder.max);

        result
            .build_summary
            .meshes
            .push(model_batch_mesh(&builder.vertices, &builder.indices));
        result.build_summary.batches.push(ModelBatchPlan {
            mesh_index,
            lightmapped: builder.lightmapped,
            cull_center: cull_bound.center,
            cull_radius: cull_bound.radius,
            object_lighting: builder.lighting_effect,
            state: builder.state,
        });
        result.build_summary.mesh_count += 1;
    }
}

/// Appends dynamic section meshes and offsets their plan mesh indices.
fn append_local_meshes(result: &mut ModelBuildResult, local_meshes: Vec<Mesh>, local_count: usize) {
    let offset = result.build_summary.meshes.len();

    for placement in &mut result.build_summary.model_placements.dynamic_placements {
        for batch in &mut placement.batches {
            batch.mesh_index += offset;
        }

        for level in &mut placement.lod_levels {
            for batch in &mut level.batches {
                batch.mesh_index += offset;
            }
        }
    }

    for object in &mut result.build_summary.model_placements.presentation_objects {
        for variant in &mut object.variants {
            for batch in &mut variant.batches {
                batch.mesh_index += offset;
            }
        }
    }

    for placement in &mut result.build_summary.model_placements.lod_placements {
        for level in &mut placement.levels {
            for batch in &mut level.batches {
                batch.mesh_index += offset;
            }
        }
    }

    for model in &mut result.build_summary.model_placements.effect_models {
        for batch in &mut model.batches {
            batch.mesh_index += offset;
        }
    }

    result.build_summary.meshes.extend(local_meshes);
    result.build_summary.mesh_count += local_count;
}

/// Computes bounding-sphere centre and radius from min and max corners.
fn cull_bounds(min: RenderPosition, max: RenderPosition) -> ObjectCullBound {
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

    ObjectCullBound { center, radius }
}

/// Counts empty sections across unique world models.
fn count_empty_sections(world: &WorldScene) -> usize {
    world
        .geometry
        .models
        .iter()
        .flat_map(|model| model.sections.iter())
        .filter(|section| section.vertices.is_empty() || section.indices.is_empty())
        .count()
}
