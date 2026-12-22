//! Opt-in runtime update checks for dynamic render entities.

use std::time::Duration;

use bevy::mesh::{MeshVertexAttribute, VertexAttributeValues};
use bevy::prelude::{App, Assets, Entity, Mesh3d, Time, Transform, Update};
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::corpus_root;

use super::spawn::headless_app;
use crate::camera::CameraSnapshot;
use crate::dynamic::{
    CharacterAnimationSelection, DynamicSectionLink, bevy_transform, update_dynamic_scene,
};
use crate::scene::RenderSceneData;
use crate::systems::ObjectCullBound;
use crate::task_override::DynamicTaskOverrides;

fn mesh_for(app: &App, entity: Entity) -> Option<&bevy::mesh::Mesh> {
    let mesh_handle = app.world().get::<Mesh3d>(entity)?;

    app.world()
        .resource::<Assets<bevy::mesh::Mesh>>()
        .get(&mesh_handle.0)
}

fn mesh_vectors(app: &App, entity: Entity, attribute: MeshVertexAttribute) -> Vec<[f32; 3]> {
    match mesh_for(app, entity).and_then(|mesh| mesh.attribute(attribute)) {
        Some(VertexAttributeValues::Float32x3(points)) => points.clone(),
        _ => Vec::new(),
    }
}

fn mesh_positions(app: &App, entity: Entity) -> Vec<[f32; 3]> {
    mesh_vectors(app, entity, bevy::mesh::Mesh::ATTRIBUTE_POSITION)
}

fn mesh_normals(app: &App, entity: Entity) -> Vec<[f32; 4]> {
    match mesh_for(app, entity).and_then(|mesh| mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_TANGENT))
    {
        Some(VertexAttributeValues::Float32x4(normals)) => normals.clone(),
        _ => Vec::new(),
    }
}

fn dynamic_links(app: &mut App) -> Vec<(Entity, usize)> {
    let mut query = app.world_mut().query::<(Entity, &DynamicSectionLink)>();

    query
        .iter(app.world())
        .map(|(entity, link)| (entity, link.position.placement_index))
        .collect()
}

/// Collects initial transform snapshots for all train batch entities.
fn train_transforms(
    app: &App,
    links: &[(Entity, usize)],
    world: &igix_world::WorldScene,
) -> Vec<(Entity, Transform)> {
    links
        .iter()
        .filter(|(_, index)| {
            world.geometry.placements[*index].kind == igix_world::PlacementKind::Train
        })
        .filter_map(|(entity, _)| {
            app.world()
                .get::<Transform>(*entity)
                .map(|transform| (*entity, *transform))
        })
        .collect()
}

/// Asserts one dynamic character carries its mission task selection link.
fn assert_character_selection(
    app: &App,
    world: &igix_world::WorldScene,
    links: &[(Entity, usize)],
    character: Entity,
) {
    let placement_index = links
        .iter()
        .find(|(entity, _)| *entity == character)
        .expect("character link")
        .1;
    let selection = app
        .world()
        .get::<CharacterAnimationSelection>(character)
        .expect("dynamic character animation selection");

    assert_eq!(
        selection.raw_task_index,
        world.geometry.placements[placement_index].raw_task_index
    );
}

fn scene_transform(x: f32, y: f32, z: f32) -> igix_world::SceneTransform {
    igix_world::SceneTransform {
        translation: igix_core::RenderPosition { x, y, z },
        rotation: igix_world::SceneRotation::identity(),
    }
}

fn culling_camera() -> CameraSnapshot {
    CameraSnapshot {
        position: bevy::prelude::Vec3::ZERO,
        forward: bevy::prelude::Vec3::NEG_Z,
        right: bevy::prelude::Vec3::X,
        up: bevy::prelude::Vec3::Y,
        aspect: 16.0 / 9.0,
        tan_half_fov_y: 0.75,
    }
}

#[test]
fn runtime_task_override_transform_drives_culling_bound() {
    let bound = ObjectCullBound {
        center: bevy::prelude::Vec3::new(0.0, 0.0, -10.0),
        radius: 1.0,
    };
    let camera = culling_camera();
    let authored = scene_transform(0.0, 0.0, 0.0);
    let mut overrides = DynamicTaskOverrides::default();

    assert!(
        bound
            .using_runtime_transform(7, authored, &overrides)
            .is_visible(&camera)
    );

    overrides.replace(vec![
        igix_world::DynamicPlacementUpdate::builder()
            .placement_index(7)
            .transform(scene_transform(100.0, 0.0, 0.0))
            .build(),
    ]);

    assert!(
        !bound
            .using_runtime_transform(7, authored, &overrides)
            .is_visible(&camera)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_updates_character_vertices_and_applies_published_train_pose() {
    let (world, mut app) = level1_dynamic_app();
    let links = dynamic_links(&mut app);
    let (character, placement_index) = links
        .iter()
        .find(|(_, index)| {
            matches!(
                world.geometry.placements[*index].kind,
                igix_world::PlacementKind::HumanSoldier
            )
        })
        .map(|(entity, index)| (*entity, *index))
        .expect("dynamic character entity");
    let trains = train_transforms(&app, &links, &world);
    assert_character_selection(&app, &world, &links, character);

    pin_camera_to_placement(&mut app, &world, placement_index);

    let before_positions = mesh_positions(&app, character);
    let before_normals = mesh_normals(&app, character);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(2.0));
    app.update();

    assert_dynamic_scene_advanced(
        &app,
        character,
        before_positions,
        before_normals,
        &trains,
        links.len(),
    );
    assert_published_train_pose_applied(&mut app, &world, &links);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_applies_rotor_replica_transforms() {
    let (world, mut app) = level1_dynamic_app();
    let rotor_index = world
        .geometry
        .placements
        .iter()
        .position(|placement| placement.raw_task_index == 829 && placement.model_name == "711_02_1")
        .expect("main blade placement");
    let primary = igix_world::SceneTransform {
        translation: igix_core::RenderPosition {
            x: 10.0,
            y: 2.0,
            z: -3.0,
        },
        rotation: igix_world::SceneRotation::around_up(15.0),
    };
    let replica = igix_world::SceneTransform {
        translation: primary.translation,
        rotation: igix_world::SceneRotation::around_up(45.0),
    };
    let published = igix_world::DynamicPlacementUpdate::builder()
        .placement_index(rotor_index)
        .transform(primary)
        .replicas(vec![replica])
        .build();

    publish_runtime_updates(&mut app, vec![published]);

    let primary_entity = rotor_entity(&mut app, rotor_index, 0);
    let replica_entity = rotor_entity(&mut app, rotor_index, 1);

    assert_eq!(
        *app.world()
            .get::<Transform>(primary_entity)
            .expect("primary transform"),
        bevy_transform(primary)
    );
    assert_eq!(
        *app.world()
            .get::<Transform>(replica_entity)
            .expect("replica transform"),
        bevy_transform(replica)
    );
}

/// Publishes runtime updates and advances one render frame.
fn publish_runtime_updates(app: &mut App, updates: Vec<igix_world::DynamicPlacementUpdate>) {
    app.world_mut()
        .resource_mut::<DynamicTaskOverrides>()
        .replace(updates);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(1.0 / 30.0));
    app.update();
}

/// Finds one spawned dynamic entity for a placement and copy index.
fn rotor_entity(app: &mut App, placement_index: usize, copy_index: usize) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &DynamicSectionLink)>();

    query
        .iter(app.world())
        .find_map(|(entity, link)| {
            (link.position.placement_index == placement_index && link.copy_index == copy_index)
                .then_some(entity)
        })
        .expect("dynamic copy entity")
}

/// Loads the level 1 render scene with the dynamic update system installed.
fn level1_dynamic_app() -> (igix_world::WorldScene, App) {
    let root = DataRoot::open(corpus_root()).expect("retail data root opens");
    let mission = MissionPath::parse("location0/level1").expect("mission path parses");
    let world = igix_world::WorldScene::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level1 world loads");
    let scene = RenderSceneData::from_world(&world);
    let mut app = headless_app(scene);

    app.init_resource::<Time>();
    app.add_systems(Update, update_dynamic_scene);
    app.update();

    (world, app)
}

/// Publishes one runtime train pose and asserts the renderer applies it unchanged.
fn assert_published_train_pose_applied(
    app: &mut App,
    world: &igix_world::WorldScene,
    links: &[(Entity, usize)],
) {
    let (entity, placement_index) = links
        .iter()
        .find(|(_, index)| {
            world.geometry.placements[*index].kind == igix_world::PlacementKind::Train
        })
        .map(|(entity, index)| (*entity, *index))
        .expect("train placement");
    let mut transform = world.geometry.placements[placement_index].transform;
    transform.translation.x += 17.0;

    let published = igix_world::DynamicPlacementUpdate::builder()
        .placement_index(placement_index)
        .transform(transform)
        .build();

    publish_runtime_updates(app, vec![published]);

    let actual = app
        .world()
        .get::<Transform>(entity)
        .expect("train entity transform");

    assert_eq!(*actual, bevy_transform(transform));
}

/// Asserts skinned vertices advanced while train transforms await runtime poses.
fn assert_dynamic_scene_advanced(
    app: &App,
    character: Entity,
    before_positions: Vec<[f32; 3]>,
    before_normals: Vec<[f32; 4]>,
    trains: &[(Entity, Transform)],
    links_len: usize,
) {
    let after_positions = mesh_positions(app, character);
    let after_normals = mesh_normals(app, character);
    let moved_trains = trains
        .iter()
        .filter(|(entity, before)| {
            app.world()
                .get::<Transform>(*entity)
                .is_some_and(|after| after.translation != before.translation)
        })
        .count();

    assert!(links_len > 50);
    assert!(!before_positions.is_empty());
    assert!(!before_normals.is_empty());
    assert_ne!(before_positions, after_positions);
    assert_ne!(before_normals, after_normals);
    assert_eq!(before_normals.len(), after_normals.len());
    assert_eq!(
        moved_trains, 0,
        "renderer must not integrate train motion without published runtime poses"
    );
}

/// Places the test camera at one dynamic placement so culling keeps it posed.
fn pin_camera_to_placement(app: &mut App, world: &igix_world::WorldScene, placement_index: usize) {
    let position = world.geometry.placements[placement_index]
        .transform
        .translation;

    app.world_mut()
        .resource_mut::<crate::systems::CameraTracking>()
        .snapshot
        .position = bevy::math::Vec3::new(position.x, position.y, position.z);
}
