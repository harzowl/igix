use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::mesh::Indices;
use bevy::pbr::Material;
use bevy::prelude::{
    AlphaMode, App, Assets, Camera3d, DetectChanges, Entity, GlobalTransform, IntoScheduleConfigs,
    Mesh3d, PerspectiveProjection, Projection, Startup, Time, Transform, Update, Vec3, Visibility,
    With, Without,
};
use bevy::transform::TransformSystems;

use crate::camera::{PlayerSpawnCameraExt, RenderPositionExt, baseline_projection};
use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainLightmapMaterial,
};
use crate::scene::RenderSceneData;
use crate::spawn::{TerrainDrawEntity, spawn_scene};
use crate::systems::{
    CameraTracking, CloudMaterialHandles, ObjectCullBound, PresentationVariant, SkyDomeTarget,
    VIEW_MODEL_RENDER_LAYER, ViewModelBatchLink, ViewModelCamera, ViewModelTarget, ViewModelWeapon,
    update_camera_tracking, update_clouds, update_sky_dome, update_view_model_camera,
};
use crate::tests::approx;
use crate::tests::fixture;

#[test]
fn spawn_scene_inserts_expected_assets_and_entities() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();
    let spawn_camera = scene.spawn_camera;
    let mut app = headless_app(scene);

    app.update();

    let scene = app.world().resource::<RenderSceneData>();

    assert!(!scene.has_pending_assets());
    assert_eq!(asset_count::<bevy::mesh::Mesh>(&app), 6);
    assert_eq!(asset_count::<bevy::image::Image>(&app), 6);
    assert_eq!(asset_count::<ModelMaterial>(&app), 1);
    assert_eq!(asset_count::<TerrainBaseMaterial>(&app), 1);
    assert_eq!(asset_count::<TerrainAdditiveMaterial>(&app), 1);
    assert_eq!(asset_count::<TerrainLightmapMaterial>(&app), 1);
    assert_eq!(asset_count::<SkyDomeMaterial>(&app), 1);
    assert_eq!(asset_count::<CloudMaterial>(&app), 2);
    assert_eq!(
        app.world().resource::<CloudMaterialHandles>().handles.len(),
        stats.render_sky.sky_cloud_layer_count
    );
    assert_eq!(component_count::<TerrainDrawEntity>(&mut app), 3);
    assert_eq!(
        component_count::<ObjectCullBound>(&mut app),
        stats.render_model.model_section_entity_count
    );
    assert_eq!(component_count::<SkyDomeTarget>(&mut app), 1);
    assert_eq!(component_count::<NoFrustumCulling>(&mut app), 2);
    assert_eq!(component_count::<Mesh3d>(&mut app), 7);

    let tracking = app.world().resource::<CameraTracking>();

    assert_eq!(tracking.snapshot, spawn_camera);
    assert!(!tracking.changed);
}

#[test]
fn spawn_scene_uploads_legacy_asset_attributes_and_sampler_data() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let mut app = headless_app(scene);

    app.update();

    let meshes = app.world().resource::<Assets<bevy::mesh::Mesh>>();
    let first_mesh = meshes.iter().next().map(|(_, mesh)| mesh).expect("mesh");

    assert_eq!(first_mesh.count_vertices(), 12);
    assert_eq!(
        first_mesh.indices(),
        Some(&Indices::U32(vec![0, 2, 1, 3, 5, 4, 6, 8, 7, 9, 11, 10]))
    );

    let images = app.world().resource::<Assets<bevy::image::Image>>();
    let first_image = images.iter().next().map(|(_, image)| image).expect("image");

    assert_eq!(first_image.texture_descriptor.size.width, 1);
    assert_eq!(first_image.texture_descriptor.size.height, 1);
    assert_eq!(
        first_image.data.as_deref().expect("image data"),
        &[255, 255, 255, 255]
    );

    let model_material = app
        .world()
        .resource::<Assets<ModelMaterial>>()
        .iter()
        .next()
        .map(|(_, material)| material)
        .expect("model material");

    assert_eq!(model_material.alpha_mode(), AlphaMode::Opaque);
}

#[test]
fn camera_movement_updates_tracking_sky_and_cloud_uniforms() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let spawn = world.geometry.spawn.camera_transform();
    let mut app = headless_app(scene);

    install_update_systems(&mut app);

    let camera = spawn_camera_entity(&mut app, spawn);

    app.update();

    let moved = igix_core::RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 5.0,
    }
    .to_bevy_transform(0.5, 0.0);

    app.world_mut()
        .entity_mut(camera)
        .insert(GlobalTransform::from(moved));
    app.update();

    assert_camera_moved(&app);
    assert_sky_and_cloud_moved(&mut app);
    assert_terrain_materials_unchanged(&app);
}

fn install_update_systems(app: &mut App) {
    app.init_resource::<Time>();
    app.add_systems(
        Update,
        (update_camera_tracking, update_sky_dome, update_clouds).chain(),
    );
}

fn spawn_camera_entity(app: &mut App, spawn: Transform) -> Entity {
    let spawn_local = Transform::from_xyz(
        spawn.translation.x,
        spawn.translation.y,
        spawn.translation.z,
    )
    .with_rotation(spawn.rotation);

    app.world_mut()
        .spawn((
            Camera3d::default(),
            baseline_projection(),
            GlobalTransform::from(spawn),
            spawn_local,
        ))
        .id()
}

#[test]
fn view_model_transform_tracks_camera_in_the_same_propagated_frame() {
    let (mut app, camera, model) = spawn_view_model_scene();

    app.update();

    let (camera_global, model_global) = camera_and_model_transforms(&app, camera, model);

    assert_eq!(model_global.translation(), camera_global.translation());
    assert_eq!(model_global.rotation(), camera_global.rotation());
}

#[test]
fn view_model_transform_applies_world_vertical_landing_offset() {
    let (mut app, camera, model) = spawn_view_model_scene();

    app.world_mut()
        .entity_mut(model)
        .insert(test_view_model_weapon(-0.25, 0.0));
    app.update();

    let (camera_global, model_global) = camera_and_model_transforms(&app, camera, model);

    assert_eq!(model_global.translation().x, camera_global.translation().x);
    assert!((model_global.translation().y - (camera_global.translation().y - 0.25)).abs() < 1.0e-6);
    assert_eq!(model_global.translation().z, camera_global.translation().z);
    assert_eq!(model_global.rotation(), camera_global.rotation());
}

#[test]
fn view_model_transform_applies_recovered_forward_wall_offset() {
    let (mut app, camera, model) = spawn_view_model_scene();

    app.world_mut()
        .entity_mut(model)
        .insert(test_view_model_weapon(0.0, -0.25));
    app.update();

    let (camera_global, model_global) = camera_and_model_transforms(&app, camera, model);
    let forward = camera_global.rotation() * Vec3::NEG_Z;
    let expected = camera_global.translation() + forward * -0.25;

    assert!((model_global.translation().x - expected.x).abs() < 1.0e-6);
    assert!((model_global.translation().y - expected.y).abs() < 1.0e-6);
    assert!((model_global.translation().z - expected.z).abs() < 1.0e-6);
    assert_eq!(model_global.rotation(), camera_global.rotation());
}

#[test]
fn view_model_camera_tracks_main_camera_transform_and_projection() {
    let mut app = App::new();

    app.add_plugins(bevy::transform::TransformPlugin);
    app.add_systems(
        bevy::prelude::PostUpdate,
        update_view_model_camera.before(TransformSystems::Propagate),
    );

    let transform = Transform::from_xyz(3.0, 4.0, 5.0);
    let projection = Projection::Perspective(PerspectiveProjection {
        fov: 1.1,
        aspect_ratio: 16.0 / 9.0,
        ..Default::default()
    });
    let (main, overlay) = spawn_camera_pair(&mut app, transform, &projection);

    app.update();

    let main_global = *app
        .world()
        .get::<GlobalTransform>(main)
        .expect("main camera");
    let overlay_global = *app
        .world()
        .get::<GlobalTransform>(overlay)
        .expect("overlay camera");

    assert_eq!(overlay_global.translation(), main_global.translation());
    assert_eq!(overlay_global.rotation(), main_global.rotation());

    let Projection::Perspective(expected) = &projection else {
        panic!("expected perspective projection");
    };
    let Some(Projection::Perspective(actual)) = app.world().get::<Projection>(overlay) else {
        panic!("expected perspective overlay projection");
    };

    assert_eq!(actual.fov, expected.fov);
    assert_eq!(actual.aspect_ratio, expected.aspect_ratio);
    assert_eq!(actual.near, expected.near);
    assert_eq!(actual.far, expected.far);
}

/// Spawns one main camera and one view-model overlay camera for tracking tests.
fn spawn_camera_pair(
    app: &mut App,
    transform: Transform,
    projection: &Projection,
) -> (Entity, Entity) {
    let main = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            transform,
            projection.clone(),
            GlobalTransform::default(),
        ))
        .id();
    let overlay = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            ViewModelCamera,
            Transform::default(),
            baseline_projection(),
            GlobalTransform::default(),
        ))
        .id();

    (main, overlay)
}

/// Builds one test view-model weapon with gameplay pose offsets.
fn test_view_model_weapon(vertical_offset: f32, forward_offset: f32) -> ViewModelWeapon {
    ViewModelWeapon {
        weapon_id: 7,
        active: true,
        clip_id: None,
        clip_loops: false,
        clip_serial: 0,
        vertical_offset_metres: vertical_offset,
        forward_offset_metres: forward_offset,
        aim_x_radians: 0.0,
        aim_z_radians: 0.0,
    }
}

/// Returns one propagated camera and view-model global transform pair.
fn camera_and_model_transforms(
    app: &App,
    camera: Entity,
    model: Entity,
) -> (GlobalTransform, GlobalTransform) {
    let camera_global = *app.world().get::<GlobalTransform>(camera).expect("camera");
    let model_global = *app.world().get::<GlobalTransform>(model).expect("model");

    (camera_global, model_global)
}

/// Builds a minimal propagated camera and view-model entity pair.
fn spawn_view_model_scene() -> (App, Entity, Entity) {
    let mut app = App::new();

    app.add_plugins(bevy::transform::TransformPlugin);

    app.add_systems(
        bevy::prelude::PostUpdate,
        crate::systems::update_view_model_transform.before(TransformSystems::Propagate),
    );

    let transform = Transform::from_xyz(3.0, 4.0, 5.0);
    let camera = app
        .world_mut()
        .spawn((Camera3d::default(), transform, GlobalTransform::default()))
        .id();
    let model = app
        .world_mut()
        .spawn((
            crate::systems::ViewModelTarget,
            Transform::default(),
            GlobalTransform::default(),
        ))
        .id();

    (app, camera, model)
}

fn assert_camera_moved(app: &App) {
    let tracking = app.world().resource::<CameraTracking>().snapshot;

    assert!(approx(tracking.position.z, 5.0));
    assert!(approx(tracking.forward.x, 0.5_f32.sin()));
}

fn assert_sky_and_cloud_moved(app: &mut App) {
    let mut dome_query = app
        .world_mut()
        .query_filtered::<&Transform, With<SkyDomeTarget>>();
    let dome_translation = dome_query
        .iter(app.world())
        .next()
        .map(|transform| transform.translation)
        .expect("dome");

    assert!(approx(dome_translation.z, 5.0));

    let cloud = app
        .world()
        .resource::<Assets<CloudMaterial>>()
        .iter()
        .next()
        .map(|(_, material)| material)
        .expect("cloud");

    assert!(approx(cloud.uniform().camera_forward.x, 0.5_f32.sin()));
}

fn assert_terrain_materials_unchanged(app: &App) {
    assert!(
        !app.world()
            .resource_ref::<Assets<TerrainBaseMaterial>>()
            .is_changed()
    );
    assert!(
        !app.world()
            .resource_ref::<Assets<TerrainAdditiveMaterial>>()
            .is_changed()
    );
}

pub(crate) fn headless_app(scene: RenderSceneData) -> App {
    let mut app = App::new();

    app.insert_resource(scene);
    app.init_resource::<Assets<bevy::mesh::Mesh>>();
    app.init_resource::<Assets<bevy::image::Image>>();
    app.init_resource::<Assets<ModelMaterial>>();
    app.init_resource::<Assets<TerrainBaseMaterial>>();
    app.init_resource::<Assets<TerrainAdditiveMaterial>>();
    app.init_resource::<Assets<TerrainLightmapMaterial>>();
    app.init_resource::<Assets<SkyDomeMaterial>>();
    app.init_resource::<Assets<CloudMaterial>>();
    crate::plugin::init_runtime_resources(&mut app);
    app.add_systems(Startup, spawn_scene);

    app
}

fn asset_count<T: bevy::asset::Asset>(app: &App) -> usize {
    app.world().resource::<Assets<T>>().iter().count()
}

fn component_count<T: bevy::ecs::component::Component>(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&T>();

    query.iter(app.world()).count()
}

/// Adds one two-variant presentation object for the synthetic root placement.
fn push_presentation_variant(world: &mut igix_world::WorldScene, attachment_path: Vec<usize>) {
    let initial = world.geometry.placements[0].clone();
    let mut alternate = initial.clone();

    alternate.model_name = "alt".to_owned();
    world
        .presentation
        .presentation_objects
        .push(igix_world::PresentationObjectPlacement {
            raw_task_index: initial.raw_task_index,
            model_instance_index: initial.model_instance_index,
            attachment_path,
            variants: vec![initial, alternate],
        });
}

#[test]
fn spawn_scene_creates_toggleable_presentation_variants() {
    let mut world = fixture::synthetic_scene();
    push_presentation_variant(&mut world, Vec::new());

    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();

    assert_eq!(stats.render_presentation.presentation_object_count, 1);
    assert_eq!(stats.render_presentation.presentation_variant_count, 2);

    let mut app = headless_app(scene);

    app.update();

    let mut query = app.world_mut().query::<&PresentationVariant>();
    let mut flags: Vec<(String, bool)> = query
        .iter(app.world())
        .map(|variant| (variant.model_name.clone(), variant.active))
        .collect();

    flags.sort();
    assert_eq!(
        flags,
        vec![("alt".to_owned(), false), ("prop".to_owned(), true)]
    );
}

#[test]
fn attachment_only_presentation_variants_keep_root_static_batches() {
    let mut world = fixture::synthetic_scene();
    let baseline_batches = RenderSceneData::from_world(&world).plan.model_batches.len();
    assert!(baseline_batches > 0);

    push_presentation_variant(&mut world, vec![0]);

    let scene = RenderSceneData::from_world(&world);

    assert_eq!(scene.plan.model_batches.len(), baseline_batches);
}

#[test]
fn spawn_scene_creates_toggleable_view_model_variants() {
    let mut world = fixture::synthetic_scene();
    let part = world.geometry.models[0].clone();

    for weapon_id in [1, 2] {
        world
            .presentation
            .view_model
            .variants
            .push(igix_world::ViewModelVariant::new(weapon_id, part.clone(), part.clone()).build());
    }

    let mut app = view_model_app(world);

    app.update();

    let mut query = app.world_mut().query::<(&ViewModelWeapon, &Visibility)>();
    let mut states: Vec<(i32, bool, Visibility)> = query
        .iter(app.world())
        .map(|(weapon, visibility)| (weapon.weapon_id, weapon.active, *visibility))
        .collect();

    states.sort_by_key(|state| state.0);
    assert_eq!(states.len(), 8);
    assert!(
        states[..4]
            .iter()
            .all(|state| { state.0 == 1 && state.1 && state.2 == Visibility::Visible })
    );
    assert!(
        states[4..]
            .iter()
            .all(|state| { state.0 == 2 && !state.1 && state.2 == Visibility::Hidden })
    );

    assert_view_model_overlay_layers(&mut app);
}

/// Asserts every view-model batch shares the isolated overlay render layer.
fn assert_view_model_overlay_layers(app: &mut App) {
    let mut query = app.world_mut().query::<&RenderLayers>();
    let layers: Vec<RenderLayers> = query.iter(app.world()).cloned().collect();

    assert!(!layers.is_empty());
    assert!(
        layers
            .iter()
            .all(|layer| *layer == RenderLayers::layer(VIEW_MODEL_RENDER_LAYER))
    );

    let mut missing = app
        .world_mut()
        .query_filtered::<Entity, (With<ViewModelTarget>, Without<RenderLayers>)>();

    assert!(missing.iter(app.world()).next().is_none());
}

#[test]
fn spawn_hides_view_model_muzzle_flash_batches_until_firing() {
    let mut world = fixture::synthetic_scene();

    world.geometry.models[0].sections[0].draw_state =
        igix_world::MaterialDrawState::model_unlit_additive();

    push_view_model_variant(&mut world, 7);

    let mut app = view_model_app(world);

    app.update();

    let mut query = app
        .world_mut()
        .query::<(&ViewModelBatchLink, &Visibility)>();
    let states: Vec<(bool, Visibility)> = query
        .iter(app.world())
        .map(|(link, visibility)| (link.muzzle_flash, *visibility))
        .collect();

    assert!(states.iter().any(|(flash, _)| *flash));
    assert!(
        states
            .iter()
            .filter(|(flash, _)| *flash)
            .all(|(_, visibility)| *visibility == Visibility::Hidden)
    );
    assert!(
        states
            .iter()
            .filter(|(flash, _)| !*flash)
            .all(|(_, visibility)| *visibility == Visibility::Visible)
    );
}

/// Builds a headless app from one synthetic world.
fn view_model_app(world: igix_world::WorldScene) -> App {
    headless_app(RenderSceneData::from_world(&world))
}

/// Appends one synthetic view-model variant using the first model as hand and weapon.
fn push_view_model_variant(world: &mut igix_world::WorldScene, weapon_id: i32) {
    let part = world.geometry.models[0].clone();

    world
        .presentation
        .view_model
        .variants
        .push(igix_world::ViewModelVariant::new(weapon_id, part.clone(), part).build());
}

/// Builds one synthetic scene with a loaded transient effect model.
fn effect_model_scene() -> RenderSceneData {
    let mut world = fixture::synthetic_scene();

    world
        .presentation
        .effect_models
        .models
        .push(igix_world::EffectModel {
            model_name: "effect_prop".to_owned(),
            mesh: world.geometry.models[0].clone(),
        });

    RenderSceneData::from_world(&world)
}

/// Returns spawned transient effect model transforms.
fn transient_transform_count(app: &mut App) -> Vec<Transform> {
    let mut query = app
        .world_mut()
        .query_filtered::<&Transform, With<crate::transient_models::TransientModelEntity>>();

    query.iter(app.world()).copied().collect()
}

#[test]
fn transient_effect_model_instances_spawn_and_clear_from_published_descriptors() {
    let scene = effect_model_scene();

    assert_eq!(scene.plan.model_placements.effect_models.len(), 1);
    assert_eq!(
        scene.plan.model_placements.effect_models[0].model_name,
        "effect_prop"
    );

    let mut app = headless_app(scene);

    app.add_systems(
        bevy::prelude::PostUpdate,
        crate::transient_models::update_transient_models,
    );
    app.update();

    let spawn_transform = igix_world::SceneTransform {
        translation: igix_core::RenderPosition {
            x: 3.0,
            y: 1.25,
            z: -4.0,
        },
        rotation: igix_world::SceneRotation::identity(),
    };

    app.world_mut()
        .resource_mut::<crate::TransientModelInstances>()
        .replace(vec![crate::TransientModelInstance {
            model_name: "effect_prop".to_owned(),
            transform: spawn_transform,
            scale: 0.5,
        }]);
    app.update();
    assert_published_transient_transform(&mut app);

    app.world_mut()
        .resource_mut::<crate::TransientModelInstances>()
        .replace(Vec::new());
    app.update();

    assert!(transient_transform_count(&mut app).is_empty());
}

/// Asserts one published transient model's transform and uniform scale.
fn assert_published_transient_transform(app: &mut App) {
    let spawned = transient_transform_count(app);

    assert_eq!(spawned.len(), 1);
    assert!(approx(spawned[0].translation.x, 3.0));
    assert!(approx(spawned[0].translation.y, 1.25));
    assert!(approx(spawned[0].translation.z, -4.0));
    assert!(approx(spawned[0].scale.x, 0.5));
}
