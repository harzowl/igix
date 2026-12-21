//! Terrain base, additive and lightmap draw mesh planning.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use bevy::mesh::Mesh;
use igix_world::{MaterialDrawState, TerrainMeshGroup, TerrainPass, TerrainPassStates, WorldScene};

use crate::mesh::terrain_batch_mesh;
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

/// Ordering key combining a terrain surface pass with its global texture index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SurfaceBatchKey {
    /// Pass selecting the draw state and mesh vertex attribute layout.
    pass: TerrainPass,

    /// Global image index of the terrain texture sampled by this batch.
    texture_index: usize,
}

impl Ord for SurfaceBatchKey {
    fn cmp(&self, other: &Self) -> Ordering {
        let rank = |pass: TerrainPass| match pass {
            TerrainPass::Base => 0_u8,
            TerrainPass::Additive => 1_u8,
            TerrainPass::Lightmap => 2_u8,
        };

        rank(self.pass)
            .cmp(&rank(other.pass))
            .then_with(|| self.texture_index.cmp(&other.texture_index))
    }
}

impl PartialOrd for SurfaceBatchKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl TerrainBuildResult {
    /// Builds every terrain draw mesh group and pass descriptor for one cut.
    pub(crate) fn build(world: &WorldScene, textures: &TextureTable) -> Self {
        Self::from_groups(
            &world.geometry.terrain.geometry.mesh_groups,
            &world.geometry.terrain.lighting.pass_states,
            textures.terrain_base(),
            textures.lightmap_base(),
        )
    }

    /// Builds batched terrain draw meshes and descriptors from one LOD cut.
    pub(crate) fn from_groups(
        groups: &[TerrainMeshGroup],
        pass_states: &TerrainPassStates,
        terrain_base: usize,
        lightmap_base: usize,
    ) -> Self {
        let mut result = Self {
            meshes: Vec::new(),
            draws: Vec::new(),
            draw_count: 0,
            base_count: 0,
            additive_count: 0,
            lightmap_count: 0,
            triangle_count: 0,
            material_count: 0,
        };
        let mut surface_batches: BTreeMap<SurfaceBatchKey, Vec<&TerrainMeshGroup>> =
            BTreeMap::new();
        let mut lightmap_batches: BTreeMap<usize, Vec<&TerrainMeshGroup>> = BTreeMap::new();
        let mut base_materials = BTreeSet::new();
        let mut additive_materials = BTreeSet::new();

        collect_surface_batches(
            groups,
            terrain_base,
            &mut surface_batches,
            &mut base_materials,
            &mut additive_materials,
        );
        collect_lightmap_batches(groups, lightmap_base, &mut lightmap_batches);

        emit_surface_batches(pass_states, &surface_batches, &mut result);
        emit_lightmap_batches(pass_states, &lightmap_batches, &mut result);
        result.material_count =
            base_materials.len() + additive_materials.len() + lightmap_batches.len();

        result
    }
}

/// Groups opaque base and additive secondary groups by pass and global texture.
fn collect_surface_batches<'a>(
    groups: &'a [TerrainMeshGroup],
    terrain_base: usize,
    batches: &mut BTreeMap<SurfaceBatchKey, Vec<&'a TerrainMeshGroup>>,
    base_materials: &mut BTreeSet<usize>,
    additive_materials: &mut BTreeSet<usize>,
) {
    for group in groups {
        let texture_index = terrain_base + group.base_texture_index;
        let materials = match group.pass {
            TerrainPass::Base => &mut *base_materials,
            TerrainPass::Additive => &mut *additive_materials,
            TerrainPass::Lightmap => continue,
        };

        materials.insert(texture_index);
        batches
            .entry(SurfaceBatchKey {
                pass: group.pass,
                texture_index,
            })
            .or_default()
            .push(group);
    }
}

/// Groups lightmap draw inputs by their global chunk texture index.
fn collect_lightmap_batches<'a>(
    groups: &'a [TerrainMeshGroup],
    lightmap_base: usize,
    batches: &mut BTreeMap<usize, Vec<&'a TerrainMeshGroup>>,
) {
    for group in groups {
        let Some(binding) = group.lightmap else {
            continue;
        };

        let texture_index = lightmap_base + binding.texture_index;
        batches.entry(texture_index).or_default().push(group);
    }
}

/// Emits one batched mesh and descriptor per pass and terrain texture.
fn emit_surface_batches(
    pass_states: &TerrainPassStates,
    batches: &BTreeMap<SurfaceBatchKey, Vec<&TerrainMeshGroup>>,
    result: &mut TerrainBuildResult,
) {
    for (key, groups) in batches {
        let pass = key.pass;
        let state = pass_states.state(pass);
        let mesh = terrain_batch_mesh(groups, pass);

        result.triangle_count += groups
            .iter()
            .map(|group| group.indices.len() / 3)
            .sum::<usize>();
        push_draw(result, mesh, key.texture_index, pass, state);

        if pass == TerrainPass::Base {
            result.base_count += 1;
        } else {
            result.additive_count += 1;
        }
    }
}

/// Emits one batched mesh and descriptor per lightmap chunk texture.
fn emit_lightmap_batches(
    pass_states: &TerrainPassStates,
    batches: &BTreeMap<usize, Vec<&TerrainMeshGroup>>,
    result: &mut TerrainBuildResult,
) {
    let state = pass_states.state(TerrainPass::Lightmap);

    for (texture_index, groups) in batches {
        let mesh = terrain_batch_mesh(groups, TerrainPass::Lightmap);

        push_draw(result, mesh, *texture_index, TerrainPass::Lightmap, state);
        result.lightmap_count += 1;
    }
}

/// Appends one terrain draw mesh and increments shared draw counters.
fn push_draw(
    result: &mut TerrainBuildResult,
    mesh: Mesh,
    texture_index: usize,
    pass: TerrainPass,
    state: MaterialDrawState,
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
