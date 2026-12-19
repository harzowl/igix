//! Startup asset insertion and static entity spawning.

use std::collections::BTreeMap;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{
    Assets, Commands, Component, Entity, Handle, Mesh3d, MeshMaterial3d, ResMut, Transform,
    Visibility,
};
use igix_core::RenderPosition;
use igix_world::{MaterialDrawState, TerrainPass};

use crate::camera::CameraSnapshot;
use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainFog, TerrainFogMaterial, TerrainLightmapMaterial, TerrainUniform,
};
use crate::scene::{
    CloudLayerPlan, ModelBatchPlan, RenderSceneData, ScenePlan, SkyPlan, TerrainDrawPlan,
    initial_cloud_uniform,
};
use crate::systems::{CameraTracking, CloudMaterialHandles, ObjectCullBound, SkyDomeTarget};
use crate::terrain_runtime::{
    SpawnedTerrain, TerrainDrawKey, TerrainDrawSlot, TerrainRuntime, TerrainRuntimeInit,
};

/// Bundled asset collections used while spawning one static render scene.
#[derive(SystemParam)]
pub(crate) struct SpawnContext<'w, 's> {
    /// Entity command queue for spawned scene roots and children.
    commands: Commands<'w, 's>,

    /// Mesh asset collection receiving model, terrain, dome and cloud meshes.
    meshes: ResMut<'w, Assets<Mesh>>,

    /// Image asset collection receiving decoded display-space textures.
    images: ResMut<'w, Assets<Image>>,

    /// Shared model material assets with static lighting and category fog constants.
    model_materials: ResMut<'w, Assets<ModelMaterial>>,

    /// Opaque terrain base material assets.
    terrain_base_materials: ResMut<'w, Assets<TerrainBaseMaterial>>,

    /// Additive terrain secondary material assets.
    terrain_additive_materials: ResMut<'w, Assets<TerrainAdditiveMaterial>>,

    /// Multiplicative terrain lightmap material assets.
    terrain_lightmap_materials: ResMut<'w, Assets<TerrainLightmapMaterial>>,

    /// Alpha-blended terrain fog overlay materials.
    terrain_fog_materials: ResMut<'w, Assets<TerrainFogMaterial>>,

    /// Unlit sky dome material assets.
    sky_dome_materials: ResMut<'w, Assets<SkyDomeMaterial>>,

    /// Cloud layer material assets.
    cloud_materials: ResMut<'w, Assets<CloudMaterial>>,

    /// Handles to spawned cloud materials for per-frame scrolling.
    cloud_handles: ResMut<'w, CloudMaterialHandles>,

    /// Camera tracking resource initialized from the spawn pose.
    tracking: ResMut<'w, CameraTracking>,
}

/// Marker component for spawned static terrain draw entities.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct TerrainDrawEntity;

/// Consumes pending CPU assets and spawns the complete static render scene.
pub(crate) fn spawn_scene(mut scene: ResMut<RenderSceneData>, mut context: SpawnContext<'_, '_>) {
    let Some(assets) = scene.take_assets() else {
        return;
    };

    context.cloud_handles.handles.clear();

    let image_handles = add_images(&mut context.images, assets.images);
    let model_meshes = add_meshes(&mut context.meshes, assets.model_meshes);
    let terrain_meshes = add_meshes(&mut context.meshes, assets.terrain_meshes);
    let terrain_fog_mesh = context.meshes.add(assets.terrain_fog_mesh);
    let dome_mesh = context.meshes.add(assets.sky_dome_mesh);
    let cloud_mesh = context.meshes.add(assets.cloud_quad_mesh);
    let spawn_camera = scene.spawn_camera;

    let terrain_uniform = scene.plan.terrain_fog.uniform();
    let spawned_terrain = spawn_terrain(
        &mut context,
        &scene.plan.terrain_draws,
        &terrain_meshes,
        &image_handles,
        &scene.plan.terrain_fog,
        terrain_fog_mesh,
    );
    spawn_model_batches(&mut context, &scene.plan, &model_meshes, &image_handles);
    spawn_sky(
        &mut context,
        &scene.plan.sky,
        &image_handles,
        &spawn_camera,
        dome_mesh,
        cloud_mesh,
    );

    let runtime = TerrainRuntime::new(TerrainRuntimeInit {
        source: scene.terrain_runtime.source.clone(),
        images: image_handles,
        terrain_base: scene.terrain_runtime.offsets.terrain_base,
        lightmap_base: scene.terrain_runtime.offsets.lightmap_base,
        pass_states: scene.terrain_runtime.pass_states,
        uniform: terrain_uniform,
        last_camera: RenderPosition {
            x: spawn_camera.position.x,
            y: spawn_camera.position.y,
            z: spawn_camera.position.z,
        },
        spawned: spawned_terrain,
    });
    context.commands.insert_resource(runtime);
    context.tracking.snapshot = spawn_camera;
    context.tracking.changed = false;
}

/// Adds all display-space image assets and returns handles in table order.
fn add_images(images: &mut Assets<Image>, assets: Vec<Image>) -> Vec<Handle<Image>> {
    assets.into_iter().map(|image| images.add(image)).collect()
}

/// Adds all CPU meshes to the mesh asset collection in source order.
fn add_meshes(meshes: &mut Assets<Mesh>, assets: Vec<Mesh>) -> Vec<Handle<Mesh>> {
    assets.into_iter().map(|mesh| meshes.add(mesh)).collect()
}

/// Material caches and fog constants shared while spawning terrain draws.
struct TerrainSpawnCaches {
    /// Cached base material handles keyed by global texture index.
    base: BTreeMap<usize, Handle<TerrainBaseMaterial>>,

    /// Cached additive material handles keyed by global texture index.
    additive: BTreeMap<usize, Handle<TerrainAdditiveMaterial>>,

    /// Cached lightmap material handles keyed by global texture index.
    lightmap: BTreeMap<usize, Handle<TerrainLightmapMaterial>>,

    /// Static terrain fog uniform for new surface materials.
    uniform: TerrainUniform,
}

/// Spawns terrain draw entities and creates shared pass materials on demand.
fn spawn_terrain(
    context: &mut SpawnContext<'_, '_>,
    draws: &[TerrainDrawPlan],
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
    fog: &TerrainFog,
    fog_mesh: Handle<Mesh>,
) -> SpawnedTerrain {
    let mut caches = TerrainSpawnCaches {
        base: BTreeMap::new(),
        additive: BTreeMap::new(),
        lightmap: BTreeMap::new(),
        uniform: fog.uniform(),
    };
    let mut spawned_draws: BTreeMap<TerrainDrawKey, TerrainDrawSlot> = BTreeMap::new();

    for draw in draws {
        let mesh = meshes[draw.mesh_index].clone();
        let key = TerrainDrawKey::new(draw.pass, draw.texture_index);
        let entity = spawn_terrain_draw(context, draw, mesh.clone(), images, &mut caches);

        spawned_draws.insert(
            key,
            TerrainDrawSlot {
                entity,
                mesh,
                fingerprint: 0,
            },
        );
    }

    spawn_terrain_fog(context, fog, fog_mesh.clone());

    SpawnedTerrain {
        draws: spawned_draws,
        base_materials: caches.base,
        additive_materials: caches.additive,
        lightmap_materials: caches.lightmap,
        fog_mesh,
    }
}

/// Creates one terrain draw entity using or caching its pass material.
fn spawn_terrain_draw(
    context: &mut SpawnContext<'_, '_>,
    draw: &TerrainDrawPlan,
    mesh: Handle<Mesh>,
    images: &[Handle<Image>],
    caches: &mut TerrainSpawnCaches,
) -> Entity {
    match draw.pass {
        TerrainPass::Base => {
            let handle = terrain_material_handle(
                &mut caches.base,
                draw.texture_index,
                images,
                &mut context.terrain_base_materials,
                |texture| TerrainBaseMaterial::new(texture, draw.state, caches.uniform),
            );

            spawn_terrain_entity(context, mesh, handle)
        }
        TerrainPass::Additive => {
            let handle = terrain_material_handle(
                &mut caches.additive,
                draw.texture_index,
                images,
                &mut context.terrain_additive_materials,
                |texture| TerrainAdditiveMaterial::new(texture, draw.state, caches.uniform),
            );

            spawn_terrain_entity(context, mesh, handle)
        }
        TerrainPass::Lightmap => {
            let handle = terrain_material_handle(
                &mut caches.lightmap,
                draw.texture_index,
                images,
                &mut context.terrain_lightmap_materials,
                |texture| TerrainLightmapMaterial::new(texture, draw.state, caches.uniform),
            );

            spawn_terrain_entity(context, mesh, handle)
        }
    }
}

/// Spawns the terrain fog overlay material and single geometry entity.
fn spawn_terrain_fog(context: &mut SpawnContext<'_, '_>, fog: &TerrainFog, fog_mesh: Handle<Mesh>) {
    let material = context.terrain_fog_materials.add(TerrainFogMaterial::new(
        fog.uniform(),
        MaterialDrawState::terrain_fog(),
    ));

    spawn_terrain_entity(context, fog_mesh, material);
}

/// Returns an existing terrain material handle or creates it from a texture.
fn terrain_material_handle<T: bevy::asset::Asset>(
    handles: &mut BTreeMap<usize, Handle<T>>,
    texture_index: usize,
    images: &[Handle<Image>],
    assets: &mut Assets<T>,
    create: impl FnOnce(Handle<Image>) -> T,
) -> Handle<T> {
    if let Some(handle) = handles.get(&texture_index) {
        return handle.clone();
    }

    let texture = images[texture_index].clone();
    let handle = assets.add(create(texture));

    handles.insert(texture_index, handle.clone());

    handle
}

/// Spawns one terrain draw mesh entity with a concrete material handle.
fn spawn_terrain_entity<M: bevy::pbr::Material>(
    context: &mut SpawnContext<'_, '_>,
    mesh: Handle<Mesh>,
    material: Handle<M>,
) -> Entity {
    context
        .commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::default(),
            TerrainDrawEntity,
        ))
        .id()
}

/// Spawns one world-space entity per merged model material batch.
fn spawn_model_batches(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) {
    for batch in &plan.model_batches {
        spawn_model_batch(context, plan, batch, meshes, images);
    }
}

/// Creates the shared material and mesh entity for one static model batch.
fn spawn_model_batch(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    batch: &ModelBatchPlan,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) {
    let Some(mesh) = meshes.get(batch.mesh_index) else {
        return;
    };
    let Some(texture) = images.get(plan.model_atlas_index) else {
        return;
    };
    let mut uniform = plan.model_lighting.model_uniform(&batch.state);

    uniform.lightmap =
        bevy::math::Vec4::new(if batch.lightmapped { 1.0 } else { 0.0 }, 1.0, 0.0, 0.0);

    let lightmap = if batch.lightmapped {
        images
            .get(plan.object_lightmap_atlas_index)
            .unwrap_or(&images[0])
            .clone()
    } else {
        images[0].clone()
    };
    let material = context.model_materials.add(ModelMaterial::new(
        texture.clone(),
        lightmap,
        batch.state,
        uniform,
    ));

    context.commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::default(),
        ObjectCullBound {
            center: batch.cull_center,
            radius: batch.cull_radius,
        },
    ));
}

/// Spawns the sky dome and every projected cloud layer entity.
fn spawn_sky(
    context: &mut SpawnContext<'_, '_>,
    plan: &SkyPlan,
    images: &[Handle<Image>],
    spawn_camera: &CameraSnapshot,
    dome_mesh: Handle<Mesh>,
    cloud_mesh: Handle<Mesh>,
) {
    let dome_material = context
        .sky_dome_materials
        .add(SkyDomeMaterial::new(plan.dome_state));

    context.commands.spawn((
        Mesh3d(dome_mesh),
        MeshMaterial3d(dome_material),
        Transform::from_translation(spawn_camera.position),
        Visibility::default(),
        SkyDomeTarget,
    ));

    for layer in &plan.cloud_layers {
        let handle = spawn_cloud_layer(context, plan, layer, images, spawn_camera, &cloud_mesh);

        context.cloud_handles.handles.push(handle);
    }
}

/// Spawns one full-screen cloud layer and returns its material handle.
fn spawn_cloud_layer(
    context: &mut SpawnContext<'_, '_>,
    plan: &SkyPlan,
    layer: &CloudLayerPlan,
    images: &[Handle<Image>],
    spawn_camera: &CameraSnapshot,
    cloud_mesh: &Handle<Mesh>,
) -> Handle<CloudMaterial> {
    let uniform = initial_cloud_uniform(plan, layer, spawn_camera);
    let texture = images[layer.texture_index].clone();
    let material = CloudMaterial::new(
        texture,
        plan.cloud_state,
        uniform,
        layer.x_speed,
        layer.y_speed,
    );
    let handle = context.cloud_materials.add(material);

    context.commands.spawn((
        Mesh3d(cloud_mesh.clone()),
        MeshMaterial3d(handle.clone()),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));

    handle
}
