//! Camera-distance terrain LOD rebuilds and batched terrain draw updates.

use std::collections::BTreeMap;

use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{Assets, Commands, Entity, Handle, Res, ResMut, Resource};
use igix_core::RenderPosition;
use igix_world::{
    MaterialDrawState, TERRAIN_LOD_GRID_SIZE, TerrainCell, TerrainPass, TerrainPassStates,
    TerrainSource,
};

use crate::material::{
    TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainLightmapMaterial, TerrainUniform,
};
use crate::scene::{TerrainDrawPlan, build_terrain_groups};
use crate::systems::CameraTracking;
use crate::terrain_draw::CreatedTerrainMaterial;
use crate::terrain_fingerprint::compute_fingerprints;
use crate::terrain_material_cache::{
    TerrainMaterialAssets, additive_material_handle, base_material_handle, lightmap_material_handle,
};

/// Ordered terrain batch key identifying one pass and global texture image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TerrainDrawKey {
    /// Pass order: zero for base, one for additive and two for lightmap.
    order: u8,

    /// Global texture image index bound by the batch.
    texture_index: usize,
}

impl TerrainDrawKey {
    /// Maps one terrain pass and global texture index onto its batch key.
    pub(crate) fn new(pass: TerrainPass, texture_index: usize) -> Self {
        let order = match pass {
            TerrainPass::Base => 0,
            TerrainPass::Additive => 1,
            TerrainPass::Lightmap => 2,
        };

        Self {
            order,
            texture_index,
        }
    }
}

/// Spawned entity and reusable mesh handle for one terrain batch.
#[derive(Debug, Clone)]
pub(crate) struct TerrainDrawSlot {
    /// Terrain draw entity displaying the mesh.
    pub(crate) entity: Entity,

    /// Reusable mesh asset handle updated in place on camera movement.
    pub(crate) mesh: Handle<Mesh>,

    /// Content fingerprint of the mesh currently stored in `mesh`.
    pub(crate) fingerprint: u64,
}

/// Terrain batches and material caches produced during startup spawning.
pub(crate) struct SpawnedTerrain {
    /// Initial batch slots keyed by pass and texture.
    pub(crate) draws: BTreeMap<TerrainDrawKey, TerrainDrawSlot>,

    /// Reusable base material handles keyed by global texture index.
    pub(crate) base_materials: BTreeMap<usize, Handle<TerrainBaseMaterial>>,

    /// Reusable additive material handles keyed by global texture index.
    pub(crate) additive_materials: BTreeMap<usize, Handle<TerrainAdditiveMaterial>>,

    /// Reusable lightmap material handles keyed by global lightmap texture index.
    pub(crate) lightmap_materials: BTreeMap<usize, Handle<TerrainLightmapMaterial>>,

    /// Reusable terrain fog mesh handle.
    pub(crate) fog_mesh: Handle<Mesh>,
}

/// Named inputs used to construct the terrain runtime resource at startup.
pub(crate) struct TerrainRuntimeInit {
    /// Owned terrain source data.
    pub(crate) source: TerrainSource,

    /// Global image handles indexed by texture-table index.
    pub(crate) images: Vec<Handle<Image>>,

    /// Global index of the first terrain atlas image.
    pub(crate) terrain_base: usize,

    /// Global index of the first terrain lightmap image.
    pub(crate) lightmap_base: usize,

    /// Explicit pass draw states copied from the terrain scene.
    pub(crate) pass_states: TerrainPassStates,

    /// Shared static terrain fog uniform used for new materials.
    pub(crate) uniform: TerrainUniform,

    /// Render-local camera position of the initial spawn cut.
    pub(crate) last_camera: RenderPosition,

    /// Initial batch slots and material caches from spawning.
    pub(crate) spawned: SpawnedTerrain,
}

/// One freshly batched terrain draw waiting to replace or spawn a slot.
struct PendingTerrainBatch {
    /// New batch mesh.
    mesh: Mesh,

    /// Terrain pass role.
    pass: TerrainPass,

    /// Legacy draw state used when creating a new material asset.
    state: MaterialDrawState,

    /// Global texture image index bound by the batch.
    texture_index: usize,

    /// Content fingerprint of the new mesh.
    fingerprint: u64,
}

/// Runtime state for rebuilding terrain geometry as the camera moves.
#[derive(Resource)]
pub(crate) struct TerrainRuntime {
    /// Owned terrain source data.
    source: TerrainSource,

    /// Global image handles indexed by texture-table index.
    images: Vec<Handle<Image>>,

    /// Global index of the first terrain atlas image.
    terrain_base: usize,

    /// Global index of the first terrain lightmap image.
    lightmap_base: usize,

    /// Explicit pass draw states copied from the terrain scene.
    pass_states: TerrainPassStates,

    /// Shared static terrain fog uniform used for new materials.
    uniform: TerrainUniform,

    /// Render-local camera position of the most recently built cut.
    last_camera: Option<RenderPosition>,

    /// Selected spatial cells of the most recently rebuilt cut.
    last_cells: Vec<TerrainCell>,

    /// Active terrain draw slots keyed by pass and texture.
    draws: BTreeMap<TerrainDrawKey, TerrainDrawSlot>,

    /// Cached base material handles keyed by global texture index.
    base_materials: BTreeMap<usize, Handle<TerrainBaseMaterial>>,

    /// Cached additive material handles keyed by global texture index.
    additive_materials: BTreeMap<usize, Handle<TerrainAdditiveMaterial>>,

    /// Cached lightmap material handles keyed by global texture index.
    lightmap_materials: BTreeMap<usize, Handle<TerrainLightmapMaterial>>,

    /// Reusable terrain fog mesh handle.
    fog_mesh: Handle<Mesh>,

    /// Content fingerprint of the mesh currently stored in `fog_mesh`.
    fog_fingerprint: u64,
}

impl TerrainRuntime {
    /// Builds runtime state from named initialization inputs.
    pub(crate) fn new(init: TerrainRuntimeInit) -> Self {
        let initial_cells = init
            .source
            .build_cut_cells(init.last_camera, TERRAIN_LOD_GRID_SIZE)
            .unwrap_or_default();
        let initial_groups = init
            .source
            .build_cut_groups(&initial_cells)
            .unwrap_or_default();
        let (fingerprints, fog_fingerprint) =
            compute_fingerprints(&initial_groups, init.terrain_base, init.lightmap_base);
        let mut spawned = init.spawned;

        for (key, slot) in &mut spawned.draws {
            slot.fingerprint = fingerprints.get(key).copied().unwrap_or(0);
        }

        Self {
            source: init.source,
            images: init.images,
            terrain_base: init.terrain_base,
            lightmap_base: init.lightmap_base,
            pass_states: init.pass_states,
            uniform: init.uniform,
            last_camera: Some(init.last_camera),
            last_cells: initial_cells,
            draws: spawned.draws,
            base_materials: spawned.base_materials,
            additive_materials: spawned.additive_materials,
            lightmap_materials: spawned.lightmap_materials,
            fog_mesh: spawned.fog_mesh,
            fog_fingerprint,
        }
    }
}

/// Rebuilds terrain geometry when the camera-driven cut topology changes.
pub(crate) fn update_terrain_runtime(
    tracking: Res<CameraTracking>,
    runtime: Option<ResMut<TerrainRuntime>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut base_assets: ResMut<Assets<TerrainBaseMaterial>>,
    mut additive_assets: ResMut<Assets<TerrainAdditiveMaterial>>,
    mut lightmap_assets: ResMut<Assets<TerrainLightmapMaterial>>,
) {
    let Some(mut runtime) = runtime else {
        return;
    };
    let camera = tracking.snapshot.position;
    let camera_local = RenderPosition {
        x: camera.x,
        y: camera.y,
        z: camera.z,
    };

    if runtime.last_camera == Some(camera_local) {
        return;
    }

    runtime.last_camera = Some(camera_local);

    if !runtime.source.has_terrain() {
        return;
    }

    let Ok(cells) = runtime
        .source
        .build_cut_cells(camera_local, TERRAIN_LOD_GRID_SIZE)
    else {
        return;
    };

    if cells == runtime.last_cells {
        return;
    }

    let Ok(groups) = runtime.source.build_cut_groups(&cells) else {
        return;
    };

    runtime.last_cells = cells;
    apply_cut_groups(
        &mut runtime,
        &groups,
        &mut TerrainMaterialAssets {
            base: &mut base_assets,
            additive: &mut additive_assets,
            lightmap: &mut lightmap_assets,
        },
        &mut commands,
        &mut meshes,
    );
}

/// Builds and applies one cut group list while reusing unchanged mesh assets.
fn apply_cut_groups(
    runtime: &mut TerrainRuntime,
    groups: &[igix_world::TerrainMeshGroup],
    assets: &mut TerrainMaterialAssets<'_>,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
) {
    let (fingerprints, fog_fingerprint) =
        compute_fingerprints(groups, runtime.terrain_base, runtime.lightmap_base);
    let built = build_terrain_groups(
        groups,
        &runtime.pass_states,
        runtime.terrain_base,
        runtime.lightmap_base,
    );
    let fog_mesh = built.fog_mesh;
    let pending = pending_batches(built.meshes, built.draws, &fingerprints);

    retire_stale_draws(&mut runtime.draws, &pending, commands, meshes);

    if runtime.fog_fingerprint != fog_fingerprint {
        let _ = meshes.insert(runtime.fog_mesh.id(), fog_mesh);
        runtime.fog_fingerprint = fog_fingerprint;
    }

    apply_pending_draws(runtime, pending, commands, meshes, assets);
}

/// Converts freshly built batch meshes into pending slots keyed by pass/texture.
fn pending_batches(
    meshes: Vec<Mesh>,
    draws: Vec<TerrainDrawPlan>,
    fingerprints: &BTreeMap<TerrainDrawKey, u64>,
) -> BTreeMap<TerrainDrawKey, PendingTerrainBatch> {
    let mut built_meshes: Vec<Option<Mesh>> = meshes.into_iter().map(Some).collect();
    let mut pending = BTreeMap::new();

    for draw in draws {
        let Some(mesh) = built_meshes.get_mut(draw.mesh_index).and_then(Option::take) else {
            continue;
        };
        let key = TerrainDrawKey::new(draw.pass, draw.texture_index);

        pending.insert(
            key,
            PendingTerrainBatch {
                mesh,
                pass: draw.pass,
                state: draw.state,
                texture_index: draw.texture_index,
                fingerprint: fingerprints.get(&key).copied().unwrap_or(0),
            },
        );
    }

    pending
}

/// Despawns terrain draw entities and assets absent from the new cut.
fn retire_stale_draws(
    draws: &mut BTreeMap<TerrainDrawKey, TerrainDrawSlot>,
    pending: &BTreeMap<TerrainDrawKey, PendingTerrainBatch>,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
) {
    let stale: Vec<TerrainDrawKey> = draws
        .keys()
        .filter(|key| !pending.contains_key(key))
        .copied()
        .collect();

    for key in stale {
        if let Some(slot) = draws.remove(&key) {
            commands.entity(slot.entity).despawn();
            meshes.remove(slot.mesh.id());
        }
    }
}

/// Updates existing draw meshes and spawns newly active terrain batches.
fn apply_pending_draws(
    runtime: &mut TerrainRuntime,
    pending: BTreeMap<TerrainDrawKey, PendingTerrainBatch>,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &mut TerrainMaterialAssets<'_>,
) {
    for (key, batch) in pending {
        apply_pending_batch(runtime, key, batch, commands, meshes, assets);
    }
}

/// Applies one pending batch to an existing slot or spawns a new draw slot.
fn apply_pending_batch(
    runtime: &mut TerrainRuntime,
    key: TerrainDrawKey,
    batch: PendingTerrainBatch,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &mut TerrainMaterialAssets<'_>,
) {
    if let Some(slot) = runtime.draws.get_mut(&key) {
        if slot.fingerprint != batch.fingerprint {
            let _ = meshes.insert(slot.mesh.id(), batch.mesh);
            slot.fingerprint = batch.fingerprint;
        }

        return;
    }

    let Some(image) = runtime
        .images
        .get(batch.texture_index)
        .or_else(|| runtime.images.first())
        .cloned()
    else {
        return;
    };
    let material = create_terrain_material(
        runtime,
        batch.pass,
        &image,
        batch.texture_index,
        batch.state,
        assets,
    );

    material.spawn_draw(
        commands,
        meshes,
        &mut runtime.draws,
        key,
        batch.mesh,
        batch.fingerprint,
    );
}

/// Creates or reuses the pass material needed for one pending batch.
fn create_terrain_material(
    runtime: &mut TerrainRuntime,
    pass: TerrainPass,
    image: &Handle<Image>,
    texture_index: usize,
    state: MaterialDrawState,
    assets: &mut TerrainMaterialAssets<'_>,
) -> CreatedTerrainMaterial {
    match pass {
        TerrainPass::Base => CreatedTerrainMaterial::Base {
            handle: base_material_handle(
                &mut runtime.base_materials,
                image,
                texture_index,
                state,
                runtime.uniform,
                assets.base,
            ),
        },
        TerrainPass::Additive => CreatedTerrainMaterial::Additive {
            handle: additive_material_handle(
                &mut runtime.additive_materials,
                image,
                texture_index,
                state,
                runtime.uniform,
                assets.additive,
            ),
        },
        TerrainPass::Lightmap => CreatedTerrainMaterial::Lightmap {
            handle: lightmap_material_handle(
                &mut runtime.lightmap_materials,
                image,
                texture_index,
                state,
                runtime.uniform,
                assets.lightmap,
            ),
        },
    }
}
