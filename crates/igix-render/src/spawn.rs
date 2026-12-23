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
use igix_world::TerrainPass;

use crate::camera::CameraSnapshot;
use crate::effect_art::{EffectArtHandles, EffectDecalHandle, EffectSpriteHandles};
use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainFog, TerrainLightmapMaterial, TerrainUniform,
};
use crate::scene::EffectArtImagePlan;
use crate::scene::{CloudLayerPlan, RenderSceneData, SkyPlan, TerrainDrawPlan};
use crate::sprite_runtime::{SpriteBatchInit, SpriteRuntime};
use crate::systems::{CameraTracking, CloudMaterialHandles, LodRuntime, SkyDomeTarget};
use crate::terrain_runtime::{
    SpawnedTerrain, TerrainDrawKey, TerrainDrawSlot, TerrainRuntime, TerrainRuntimeInit,
};

/// Bundled asset collections used while spawning one static render scene.
#[derive(SystemParam)]
pub(crate) struct SpawnContext<'w, 's> {
    /// Entity command queue for spawned scene roots and children.
    pub(crate) commands: Commands<'w, 's>,

    /// Mesh asset collection receiving model, terrain, dome and cloud meshes.
    meshes: ResMut<'w, Assets<Mesh>>,

    /// Image asset collection receiving decoded display-space textures.
    images: ResMut<'w, Assets<Image>>,

    /// Shared model material assets with static lighting and category fog constants.
    pub(crate) model_materials: ResMut<'w, Assets<ModelMaterial>>,

    /// Opaque terrain base material assets.
    terrain_base_materials: ResMut<'w, Assets<TerrainBaseMaterial>>,

    /// Additive terrain secondary material assets.
    terrain_additive_materials: ResMut<'w, Assets<TerrainAdditiveMaterial>>,

    /// Multiplicative terrain lightmap material assets.
    terrain_lightmap_materials: ResMut<'w, Assets<TerrainLightmapMaterial>>,

    /// Unlit sky dome material assets.
    sky_dome_materials: ResMut<'w, Assets<SkyDomeMaterial>>,

    /// Cloud layer material assets.
    cloud_materials: ResMut<'w, Assets<CloudMaterial>>,

    /// Handles to spawned cloud materials for per-frame scrolling.
    cloud_handles: ResMut<'w, CloudMaterialHandles>,

    /// Camera tracking resource initialized from the spawn pose.
    tracking: ResMut<'w, CameraTracking>,
}

impl SpawnContext<'_, '_> {
    /// Extracts sorting geometry for one newly spawned sprite batch entity.
    pub(crate) fn sprite_batch_init(
        &self,
        mesh: Handle<Mesh>,
        entity: Entity,
        dynamic: bool,
    ) -> Option<SpriteBatchInit> {
        self.meshes
            .get(&mesh)
            .and_then(|asset| SpriteBatchInit::from_mesh(mesh, entity, dynamic, asset))
    }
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

    let effect_art_handles = build_effect_art_handles(&scene.plan.effect_art, &image_handles);
    context.commands.insert_resource(effect_art_handles);

    let model_meshes = add_meshes(&mut context.meshes, assets.model_meshes);
    let terrain_meshes = add_meshes(&mut context.meshes, assets.terrain_meshes);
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
    );
    let sprite_batches = spawn_models(&mut context, &mut scene, &model_meshes, &image_handles);

    spawn_sky(
        &mut context,
        &scene.plan.sky,
        &image_handles,
        &spawn_camera,
        dome_mesh,
        cloud_mesh,
    );
    context
        .commands
        .insert_resource(SpriteRuntime::new(sprite_batches));

    insert_terrain_runtime(
        &mut context,
        &scene,
        image_handles,
        terrain_uniform,
        spawned_terrain,
        spawn_camera,
    );
}

/// Inserts terrain runtime state and records the initial camera snapshot.
fn insert_terrain_runtime(
    context: &mut SpawnContext<'_, '_>,
    scene: &RenderSceneData,
    image_handles: Vec<Handle<Image>>,
    terrain_uniform: TerrainUniform,
    spawned_terrain: SpawnedTerrain,
    spawn_camera: CameraSnapshot,
) {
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

/// Builds uploaded effect art handles from the scene plan and image table.
fn build_effect_art_handles(
    plan: &EffectArtImagePlan,
    images: &[Handle<Image>],
) -> EffectArtHandles {
    let sprites = plan
        .sprites
        .iter()
        .filter_map(|sprite| {
            let image = images.get(sprite.image_index)?.clone();

            Some(EffectSpriteHandles {
                file_name: sprite.file_name.clone(),
                image,
                frames: sprite.frames.clone(),
            })
        })
        .collect();
    let decals = plan
        .decals
        .iter()
        .filter_map(|decal| {
            Some(EffectDecalHandle {
                name: decal.name.clone(),
                image: images.get(decal.image_index)?.clone(),
            })
        })
        .collect();
    let snow = plan.snow.and_then(|index| images.get(index).cloned());
    let fallback_image = images.first().cloned();

    EffectArtHandles {
        sprites,
        decals,
        snow,
        fallback_image,
    }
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

    SpawnedTerrain {
        draws: spawned_draws,
        base_materials: caches.base,
        additive_materials: caches.additive,
        lightmap_materials: caches.lightmap,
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

/// Spawns static and dynamic model batches and collects sprite sorting data.
fn spawn_models(
    context: &mut SpawnContext<'_, '_>,
    scene: &mut RenderSceneData,
    model_meshes: &[Handle<Mesh>],
    image_handles: &[Handle<Image>],
) -> Vec<SpriteBatchInit> {
    let mut sprites = context.spawn_model_batches(&scene.plan, model_meshes, image_handles);
    sprites.extend(context.spawn_presentation_models(&scene.plan, image_handles, model_meshes));
    sprites.extend(
        context.spawn_lod_placements(crate::model_spawn::LodSpawnAssets {
            plan: &scene.plan,
            meshes: model_meshes,
            images: image_handles,
        }),
    );
    context.commands.insert_resource(LodRuntime {
        scene: scene.plan.lod.clone(),
    });

    let dynamic = context.spawn_dynamic_scene(scene, model_meshes, image_handles);
    sprites.extend(dynamic);
    context.spawn_view_model(&scene.plan, model_meshes, image_handles);

    let transient_library =
        context.build_transient_model_library(&scene.plan, model_meshes, image_handles);
    context.commands.insert_resource(transient_library);

    sprites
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
    let uniform = plan.initial_cloud_uniform(layer, spawn_camera);
    let texture = images[layer.texture_index].clone();
    let material = CloudMaterial::new(
        texture,
        plan.cloud_state,
        uniform,
        layer.motion.x_speed,
        layer.motion.y_speed,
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
