//! Model section meshes and static placement plans.

use bevy::mesh::Mesh;
use igix_world::{MaterialDrawState, WorldScene};

use crate::mesh::model_section_mesh;
use crate::scene::build::images::TextureTable;
use crate::scene::data::{ModelMeshPlan, ModelSectionPlan, PlacementPlan};

/// Outputs from building shared model meshes and placement plans.
pub(crate) struct ModelBuildResult {
    /// Shared non-empty section meshes.
    pub meshes: Vec<Mesh>,

    /// Per-model section plans in source order.
    pub plans: Vec<ModelMeshPlan>,

    /// Static placement roots in task order.
    pub placements: Vec<PlacementPlan>,

    /// Number of shared section meshes created.
    pub mesh_count: usize,

    /// Total triangles across shared section meshes.
    pub triangle_count: usize,

    /// Number of placement roots planned.
    pub placement_count: usize,

    /// Number of section entities planned under placements.
    pub entity_count: usize,

    /// Number of empty sections skipped across unique models.
    pub skipped_count: usize,

    /// Number of distinct shared model materials planned.
    pub material_count: usize,
}

/// Builds shared model meshes and all static placement plans.
pub(crate) fn build_models(world: &WorldScene, textures: &TextureTable) -> ModelBuildResult {
    let mut result = ModelBuildResult {
        meshes: Vec::new(),
        plans: Vec::with_capacity(world.models.len()),
        placements: Vec::with_capacity(world.placements.len()),
        mesh_count: 0,
        triangle_count: 0,
        placement_count: world.placements.len(),
        entity_count: 0,
        skipped_count: 0,
        material_count: 0,
    };

    for model in &world.models {
        let plan = build_model_plan(model, textures, &mut result);

        result.plans.push(plan);
    }

    for placement in &world.placements {
        let section_count = result
            .plans
            .get(placement.mesh_index)
            .map_or(0, |model| model.sections.len());

        result.entity_count += section_count;
        result.placements.push(build_placement(placement, textures));
    }

    result.material_count = count_shared_materials(&result.plans, &result.placements);

    result
}

/// Converts one shared model into non-empty section plans and meshes.
fn build_model_plan(
    model: &igix_world::ModelMesh,
    textures: &TextureTable,
    result: &mut ModelBuildResult,
) -> ModelMeshPlan {
    let mut sections = Vec::with_capacity(model.sections.len());

    for section in &model.sections {
        if section.vertices.is_empty() || section.indices.is_empty() {
            result.skipped_count += 1;
            continue;
        }

        let mesh_index = result.meshes.len();

        result.meshes.push(model_section_mesh(section));
        result.mesh_count += 1;
        result.triangle_count += section.indices.len() / 3;
        sections.push(ModelSectionPlan {
            mesh_index,
            texture_index: textures.model_index(section.texture_index),
            lightmap_page: section.lightmap_page,
            state: section.draw_state,
        });
    }

    ModelMeshPlan { sections }
}

/// Builds one static placement transform descriptor and its lightmap image list.
fn build_placement(
    placement: &igix_world::ModelPlacement,
    textures: &TextureTable,
) -> PlacementPlan {
    let lightmap_texture_indices = placement
        .lightmap
        .as_ref()
        .map(|binding| {
            binding
                .page_texture_indices
                .iter()
                .map(|index| textures.object_lightmap_index(*index))
                .collect()
        })
        .unwrap_or_default();

    PlacementPlan {
        transform: crate::camera::placement_transform(&placement.transform),
        mesh_index: placement.mesh_index,
        lightmap_texture_indices,
        baked_light: placement.baked_light,
    }
}

/// Shared model material key parts: texture, state, lightmap page and baked tint.
type MaterialKey = (usize, MaterialDrawState, Option<usize>, Option<[u8; 3]>);

/// Counts unique shared texture, state, lightmap-page and baked-tint materials.
fn count_shared_materials(plans: &[ModelMeshPlan], placements: &[PlacementPlan]) -> usize {
    let mut keys: Vec<MaterialKey> = Vec::new();

    for placement in placements {
        let Some(model) = plans.get(placement.mesh_index) else {
            continue;
        };
        let tint = placement
            .baked_light
            .map(|colour| [colour.red, colour.green, colour.blue]);

        for section in &model.sections {
            let lightmap = section.lightmap_page.and_then(|page| {
                placement
                    .lightmap_texture_indices
                    .get(usize::from(page))
                    .copied()
            });
            let key = (section.texture_index, section.state, lightmap, tint);

            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }

    keys.len()
}
