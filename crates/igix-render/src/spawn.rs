//! Startup asset insertion and static entity spawning.

use std::collections::BTreeMap;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::image::Image;
use bevy::math::Vec4;
use bevy::mesh::Mesh;
use bevy::prelude::{
    Assets, ChildOf, Commands, Component, Handle, Mesh3d, MeshMaterial3d, ResMut, Transform,
    Visibility,
};
use igix_world::{MaterialDrawState, TerrainPass};

use crate::camera::CameraSnapshot;
use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainFog, TerrainFogMaterial, TerrainLightmapMaterial,
};
use crate::scene::{
    CloudLayerPlan, ModelMeshPlan, PlacementPlan, RenderSceneData, ScenePlan, SkyPlan,
    TerrainDrawPlan, initial_cloud_uniform,
};
use crate::systems::{CameraTracking, CloudMaterialHandles, SkyDomeTarget};

/// Cached model material key components and created material handle.
type MaterialCache = Vec<(
    usize,
    MaterialDrawState,
    Option<usize>,
    Option<[u8; 3]>,
    Handle<ModelMaterial>,
)>;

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

    spawn_terrain(
        &mut context,
        &scene.plan.terrain_draws,
        &terrain_meshes,
        &image_handles,
        &scene.plan.terrain_fog,
        &spawn_camera,
        terrain_fog_mesh,
    );
    spawn_placements(&mut context, &scene.plan, &model_meshes, &image_handles);
    spawn_sky(
        &mut context,
        &scene.plan.sky,
        &image_handles,
        &spawn_camera,
        dome_mesh,
        cloud_mesh,
    );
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

/// Spawns terrain draw entities and creates shared pass materials on demand.
fn spawn_terrain(
    context: &mut SpawnContext<'_, '_>,
    draws: &[TerrainDrawPlan],
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
    fog: &TerrainFog,
    spawn_camera: &CameraSnapshot,
    fog_mesh: Handle<Mesh>,
) {
    let mut base_handles: BTreeMap<usize, Handle<TerrainBaseMaterial>> = BTreeMap::new();
    let mut additive_handles: BTreeMap<usize, Handle<TerrainAdditiveMaterial>> = BTreeMap::new();
    let mut lightmap_handles: BTreeMap<usize, Handle<TerrainLightmapMaterial>> = BTreeMap::new();
    let uniform = fog.uniform(spawn_camera);

    for draw in draws {
        let mesh = meshes[draw.mesh_index].clone();

        match draw.pass {
            TerrainPass::Base => {
                let handle = terrain_material_handle(
                    &mut base_handles,
                    draw.texture_index,
                    images,
                    &mut context.terrain_base_materials,
                    |texture| TerrainBaseMaterial::new(texture, draw.state, uniform),
                );

                spawn_terrain_entity(context, mesh, handle);
            }
            TerrainPass::Additive => {
                let handle = terrain_material_handle(
                    &mut additive_handles,
                    draw.texture_index,
                    images,
                    &mut context.terrain_additive_materials,
                    |texture| TerrainAdditiveMaterial::new(texture, draw.state, uniform),
                );

                spawn_terrain_entity(context, mesh, handle);
            }
            TerrainPass::Lightmap => {
                let handle = terrain_material_handle(
                    &mut lightmap_handles,
                    draw.texture_index,
                    images,
                    &mut context.terrain_lightmap_materials,
                    |texture| TerrainLightmapMaterial::new(texture, draw.state),
                );

                spawn_terrain_entity(context, mesh, handle);
            }
        }
    }

    spawn_terrain_fog(context, fog, spawn_camera, fog_mesh);
}

/// Spawns the terrain fog overlay material and single geometry entity.
fn spawn_terrain_fog(
    context: &mut SpawnContext<'_, '_>,
    fog: &TerrainFog,
    spawn_camera: &CameraSnapshot,
    fog_mesh: Handle<Mesh>,
) {
    let uniform = fog.uniform(spawn_camera);
    let material = context.terrain_fog_materials.add(TerrainFogMaterial::new(
        uniform,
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
) {
    context.commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::default(),
        TerrainDrawEntity,
    ));
}

/// Spawns model placement roots and textured section children.
fn spawn_placements(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) {
    let mut cache: MaterialCache = Vec::new();

    for placement in &plan.placements {
        let Some(model) = plan.model_meshes.get(placement.mesh_index) else {
            continue;
        };

        let sections =
            build_placement_sections(context, plan, placement, model, images, &mut cache);
        spawn_placement_entities(context, placement, &sections, meshes);
    }
}

/// Builds per-section mesh and shared material bindings for one placement.
fn build_placement_sections(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    placement: &PlacementPlan,
    model: &ModelMeshPlan,
    images: &[Handle<Image>],
    cache: &mut MaterialCache,
) -> Vec<(usize, Handle<ModelMaterial>)> {
    model
        .sections
        .iter()
        .map(|section| {
            let lightmap_image = section.lightmap_page.and_then(|page| {
                placement
                    .lightmap_texture_indices
                    .get(usize::from(page))
                    .copied()
            });
            let baked_light = placement
                .baked_light
                .map(|colour| [colour.red, colour.green, colour.blue]);
            let handle = shared_model_material(
                context,
                plan,
                section,
                lightmap_image,
                baked_light,
                images,
                cache,
            );

            (section.mesh_index, handle)
        })
        .collect()
}

/// Returns or creates one placement-independent model material per texture and state.
fn shared_model_material(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    section: &crate::scene::ModelSectionPlan,
    lightmap_image: Option<usize>,
    baked_light: Option<[u8; 3]>,
    images: &[Handle<Image>],
    cache: &mut MaterialCache,
) -> Handle<ModelMaterial> {
    let key = (
        section.texture_index,
        section.state,
        lightmap_image,
        baked_light,
    );

    if let Some((_, _, _, _, handle)) = cache.iter().find(|(texture, state, lightmap, tint, _)| {
        *texture == key.0 && *state == key.1 && *lightmap == key.2 && *tint == key.3
    }) {
        return handle.clone();
    }

    let mut uniform = plan.model_lighting.model_uniform(&section.state);
    uniform.lightmap.x = if lightmap_image.is_some() { 1.0 } else { 0.0 };

    if lightmap_image.is_none()
        && let Some(colour) = baked_light
    {
        let scale = |channel: u8| f32::from(channel) / 255.0;

        uniform.ambient = Vec4::new(scale(colour[0]), scale(colour[1]), scale(colour[2]), 0.0);
        uniform.light_direction.w = 0.0;
    }

    let texture = images[section.texture_index].clone();
    let lightmap = images[lightmap_image.unwrap_or(0)].clone();
    let material = ModelMaterial::new(texture, lightmap, section.state, uniform);
    let handle = context.model_materials.add(material);

    cache.push((key.0, key.1, key.2, key.3, handle.clone()));

    handle
}

/// Spawns one placement root and its shared section child entities.
fn spawn_placement_entities(
    context: &mut SpawnContext<'_, '_>,
    placement: &PlacementPlan,
    sections: &[(usize, Handle<ModelMaterial>)],
    meshes: &[Handle<Mesh>],
) {
    let root = context
        .commands
        .spawn((placement.transform, Visibility::default()))
        .id();

    for (mesh_index, material) in sections {
        let mesh = meshes[*mesh_index].clone();
        let material = material.clone();

        context.commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::default(),
            ChildOf(root),
        ));
    }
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
