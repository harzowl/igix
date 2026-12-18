use bevy::pbr::Material;
use bevy::prelude::{
    AlphaMode, App, Assets, Camera3d, ChildOf, Entity, GlobalTransform, IntoScheduleConfigs,
    Mesh3d, Startup, Time, Transform, Update, With,
};

use crate::camera::{baseline_projection, camera_transform, spawn_camera_transform};
use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainLightmapMaterial,
};
use crate::mesh::model_section_mesh;
use crate::scene::RenderSceneData;
use crate::spawn::{TerrainDrawEntity, spawn_scene};
use crate::systems::{
    CameraTracking, CloudMaterialHandles, ObjectFog, SkyDomeTarget, update_camera_tracking,
    update_clouds, update_object_fog, update_sky_dome, update_terrain_camera,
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
    assert_eq!(asset_count::<bevy::mesh::Mesh>(&app), 7);
    assert_eq!(asset_count::<bevy::image::Image>(&app), 5);
    assert_eq!(asset_count::<ModelMaterial>(&app), 4);
    assert_eq!(asset_count::<TerrainBaseMaterial>(&app), 1);
    assert_eq!(asset_count::<TerrainAdditiveMaterial>(&app), 1);
    assert_eq!(asset_count::<TerrainLightmapMaterial>(&app), 1);
    assert_eq!(asset_count::<SkyDomeMaterial>(&app), 1);
    assert_eq!(asset_count::<CloudMaterial>(&app), 2);
    assert_eq!(
        app.world().resource::<CloudMaterialHandles>().handles.len(),
        stats.sky_cloud_layer_count
    );
    assert_eq!(component_count::<ObjectFog>(&mut app), 2);
    assert_eq!(component_count::<TerrainDrawEntity>(&mut app), 3);
    assert_eq!(component_count::<SkyDomeTarget>(&mut app), 1);
    assert_eq!(component_count::<ChildOf>(&mut app), 4);
    assert_eq!(component_count::<Mesh3d>(&mut app), 10);

    let tracking = app.world().resource::<CameraTracking>();

    assert_eq!(tracking.snapshot, spawn_camera);
    assert!(!tracking.changed);
}

#[test]
fn spawn_scene_uploads_legacy_asset_attributes_and_sampler_data() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let expected_mesh = model_section_mesh(&world.models[0].sections[0]);
    let mut app = headless_app(scene);

    app.update();

    let meshes = app.world().resource::<Assets<bevy::mesh::Mesh>>();
    let first_mesh = meshes.iter().next().map(|(_, mesh)| mesh).expect("mesh");

    assert_eq!(first_mesh.count_vertices(), expected_mesh.count_vertices());
    assert_eq!(first_mesh.indices(), expected_mesh.indices());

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

    assert_eq!(model_material.alpha_mode(), AlphaMode::Blend);
}

#[test]
fn camera_movement_updates_object_fog_sky_and_cloud_uniforms() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let spawn = spawn_camera_transform(&world.spawn);
    let mut app = headless_app(scene);

    install_update_systems(&mut app);

    let camera = spawn_camera_entity(&mut app, spawn);

    app.update();

    let initial_fog = model_fog_ranges(&app);
    let moved = camera_transform(
        igix_core::RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 5.0,
        },
        0.5,
        0.0,
    );

    app.world_mut()
        .entity_mut(camera)
        .insert(GlobalTransform::from(moved));
    app.update();

    assert_camera_and_fog_moved(&mut app, &initial_fog);
    assert_sky_and_cloud_moved(&mut app);
}

fn install_update_systems(app: &mut App) {
    app.init_resource::<Time>();
    app.add_systems(
        Update,
        (
            update_camera_tracking,
            update_object_fog,
            update_terrain_camera,
            update_sky_dome,
            update_clouds,
        )
            .chain(),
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

fn assert_camera_and_fog_moved(app: &mut App, initial_fog: &[bevy::math::Vec4]) {
    let tracking = app.world().resource::<CameraTracking>().snapshot;

    assert!(approx(tracking.position.z, 5.0));
    assert!(approx(tracking.forward.x, 0.5_f32.sin()));
    assert_ne!(initial_fog, model_fog_ranges(app).as_slice());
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

fn headless_app(scene: RenderSceneData) -> App {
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
    app.init_resource::<CameraTracking>();
    app.init_resource::<CloudMaterialHandles>();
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

fn model_fog_ranges(app: &App) -> Vec<bevy::math::Vec4> {
    app.world()
        .resource::<Assets<ModelMaterial>>()
        .iter()
        .map(|(_, material)| material.fog_range())
        .collect()
}
