//! Terrain base, additive and lightmap draw mesh planning.

use std::collections::BTreeSet;

use bevy::mesh::Mesh;
use igix_world::{TerrainPass, WorldScene};

use crate::mesh::terrain_group_mesh;
use crate::scene::build::images::TextureTable;
use crate::scene::data::TerrainDrawPlan;

/// Outputs from building all terrain pass meshes and draw descriptors.
pub(crate) struct TerrainBuildResult {
    /// Terrain draw meshes in base, additive and lightmap order.
    pub meshes: Vec<Mesh>,

    /// Terrain draw descriptors aligned with `meshes`.
    pub draws: Vec<TerrainDrawPlan>,

    /// Number of terrain draw descriptors.
    pub draw_count: usize,

    /// Number of opaque base draw descriptors.
    pub base_count: usize,

    /// Number of additive secondary draw descriptors.
    pub additive_count: usize,

    /// Number of multiplicative lightmap draw descriptors.
    pub lightmap_count: usize,

    /// Total triangles across base and additive groups.
    pub triangle_count: usize,

    /// Number of distinct terrain pass materials planned.
    pub material_count: usize,
}

/// Builds every terrain draw mesh group and pass descriptor.
///
/// Surface draws are collected first so every base and additive draw precedes
/// lightmap draws regardless of cell ordering in the world scene.
pub(crate) fn build_terrain(world: &WorldScene, textures: &TextureTable) -> TerrainBuildResult {
    let terrain = &world.terrain;
    let mut result = TerrainBuildResult {
        meshes: Vec::new(),
        draws: Vec::new(),
        draw_count: 0,
        base_count: 0,
        additive_count: 0,
        lightmap_count: 0,
        triangle_count: 0,
        material_count: 0,
    };
    let mut base_materials = BTreeSet::new();
    let mut additive_materials = BTreeSet::new();
    let mut lightmap_materials = BTreeSet::new();

    collect_surface_draws(
        terrain,
        textures,
        &mut result,
        &mut base_materials,
        &mut additive_materials,
    );
    collect_lightmap_draws(terrain, textures, &mut result, &mut lightmap_materials);
    result.material_count =
        base_materials.len() + additive_materials.len() + lightmap_materials.len();

    result
}

/// Collects opaque base and additive secondary surface draws.
fn collect_surface_draws(
    terrain: &igix_world::TerrainScene,
    textures: &TextureTable,
    result: &mut TerrainBuildResult,
    base_materials: &mut BTreeSet<usize>,
    additive_materials: &mut BTreeSet<usize>,
) {
    for group in &terrain.mesh_groups {
        let pass = group.pass;
        let state = terrain.pass_states.state(pass);
        let mesh = terrain_group_mesh(group, pass);
        let texture_index = textures.terrain_index(group.base_texture_index);

        push_draw(result, mesh, texture_index, pass, state);
        result.triangle_count += group.indices.len() / 3;

        match pass {
            TerrainPass::Base => {
                result.base_count += 1;
                base_materials.insert(texture_index);
            }
            TerrainPass::Additive => {
                result.additive_count += 1;
                additive_materials.insert(texture_index);
            }
            TerrainPass::Lightmap => {}
        }
    }
}

/// Collects multiplicative lightmap draws after all surface draws.
fn collect_lightmap_draws(
    terrain: &igix_world::TerrainScene,
    textures: &TextureTable,
    result: &mut TerrainBuildResult,
    lightmap_materials: &mut BTreeSet<usize>,
) {
    for group in &terrain.mesh_groups {
        let Some(binding) = group.lightmap else {
            continue;
        };
        let mesh = terrain_group_mesh(group, TerrainPass::Lightmap);
        let texture_index = textures.lightmap_index(binding.texture_index);
        let state = terrain.pass_states.state(TerrainPass::Lightmap);

        push_draw(result, mesh, texture_index, TerrainPass::Lightmap, state);
        result.lightmap_count += 1;
        lightmap_materials.insert(texture_index);
    }
}

/// Appends one terrain draw mesh and increments shared draw counters.
fn push_draw(
    result: &mut TerrainBuildResult,
    mesh: Mesh,
    texture_index: usize,
    pass: TerrainPass,
    state: igix_world::MaterialDrawState,
) {
    let mesh_index = result.meshes.len();

    result.meshes.push(mesh);
    result.draws.push(TerrainDrawPlan {
        mesh_index,
        texture_index,
        pass,
        state,
    });
    result.draw_count += 1;
}
