//! Opt-in runtime update checks for dynamic render entities.

use std::time::Duration;

use bevy::prelude::{App, Assets, Entity, Mesh3d, Time, Transform, Update};
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::corpus_root;

use super::spawn::headless_app;
use crate::dynamic::{DynamicSectionLink, update_dynamic_scene};
use crate::scene::RenderSceneData;

fn mesh_positions(app: &App, entity: Entity) -> Vec<[f32; 3]> {
    let Some(mesh_handle) = app.world().get::<Mesh3d>(entity) else {
        return Vec::new();
    };
    let meshes = app.world().resource::<Assets<bevy::mesh::Mesh>>();
    let Some(mesh) = meshes.get(&mesh_handle.0) else {
        return Vec::new();
    };

    mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
        .and_then(|values| match values {
            bevy::mesh::VertexAttributeValues::Float32x3(points) => Some(points.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn dynamic_links(app: &mut App) -> Vec<(Entity, usize)> {
    let mut query = app.world_mut().query::<(Entity, &DynamicSectionLink)>();

    query
        .iter(app.world())
        .map(|(entity, link)| (entity, link.placement_index))
        .collect()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_updates_character_vertices_and_train_transforms() {
    let root = DataRoot::open(corpus_root()).expect("retail data root opens");
    let mission = MissionPath::parse("location0/level1").expect("mission path parses");
    let world = igix_world::load_world(&root, &mission).expect("level1 world loads");
    let scene = RenderSceneData::from_world(&world);
    let mut app = headless_app(scene);

    app.init_resource::<Time>();
    app.add_systems(Update, update_dynamic_scene);
    app.update();

    let links = dynamic_links(&mut app);
    let character = links
        .iter()
        .find(|(_, index)| {
            matches!(
                world.placements[*index].kind,
                igix_world::PlacementKind::HumanSoldier
            )
        })
        .map(|(entity, _)| *entity)
        .expect("dynamic character entity");
    let trains: Vec<(Entity, Transform)> = links
        .iter()
        .filter(|(_, index)| world.placements[*index].kind == igix_world::PlacementKind::Train)
        .filter_map(|(entity, _)| {
            app.world()
                .get::<Transform>(*entity)
                .map(|transform| (*entity, *transform))
        })
        .collect();
    let before_positions = mesh_positions(&app, character);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(2.0));
    app.update();

    let after_positions = mesh_positions(&app, character);
    let moved_trains = trains
        .iter()
        .filter(|(entity, before)| {
            app.world()
                .get::<Transform>(*entity)
                .is_some_and(|after| after.translation != before.translation)
        })
        .count();

    assert!(links.len() > 50);
    assert!(!before_positions.is_empty());
    assert_ne!(before_positions, after_positions);
    assert!(moved_trains > 0);
}
