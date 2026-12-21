//! Opt-in runtime update checks for dynamic render entities.

use std::time::Duration;

use bevy::mesh::{MeshVertexAttribute, VertexAttributeValues};
use bevy::prelude::{App, Assets, Entity, Mesh3d, Time, Transform, Update};
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::corpus_root;

use super::spawn::headless_app;
use crate::dynamic::{CharacterAnimationSelection, DynamicSectionLink, update_dynamic_scene};
use crate::scene::RenderSceneData;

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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_updates_character_vertices_and_train_transforms() {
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
}

/// Asserts skinned vertices and train transforms advanced after the dynamic update.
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
    assert!(moved_trains > 0);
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
