//! Opt-in retail corpus checks for character, vehicle, holder and train placements.

mod support;

use igix_world::{PlacementKind, WorldScene};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_renders_character_vehicle_and_train_families() {
    let scene = support::world_scene("location0/level1");

    assert_eq!(
        support::placement_count(&scene, PlacementKind::HumanSoldier),
        29
    );
    assert_eq!(support::placement_count(&scene, PlacementKind::Car), 1);
    assert_eq!(support::placement_count(&scene, PlacementKind::Heli), 2);
    assert_eq!(support::placement_count(&scene, PlacementKind::Train), 23);
    assert_eq!(
        support::placement_count(&scene, PlacementKind::EnemyWeapon),
        26
    );
    assert_level1_character_mesh(&scene);
    assert_level1_family_lighting_and_anchors(&scene);
}

fn assert_level1_character_mesh(scene: &WorldScene) {
    let soldier = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.kind == PlacementKind::HumanSoldier)
        .expect("level1 soldier placement");
    let soldier_mesh = &scene.geometry.models[soldier.mesh_index];
    let bounds = soldier_mesh.bounds.expect("skinned soldier bounds");
    let height = bounds.max.y - bounds.min.y;

    assert_eq!(soldier_mesh.model_name, soldier.model_name);
    assert!(
        (1.6..=2.1).contains(&height),
        "skinned soldier height {height} is outside a standing human range"
    );
}

fn assert_level1_family_lighting_and_anchors(scene: &WorldScene) {
    assert!(
        scene.geometry.placements.iter().any(|placement| {
            placement.kind == PlacementKind::Train
                && scene.geometry.models[placement.mesh_index]
                    .magic_vertices
                    .len()
                    >= 2
        }),
        "train model lacks coupler magic anchors"
    );
    assert!(
        scene
            .geometry
            .placements
            .iter()
            .filter(|placement| matches!(
                placement.kind,
                PlacementKind::HumanSoldier
                    | PlacementKind::Car
                    | PlacementKind::Heli
                    | PlacementKind::Train
            ))
            .all(|placement| {
                placement.lightmap.is_some() || placement.baked_vertex_colours.is_some()
            })
    );

    let mut train_tasks: Vec<usize> = scene
        .geometry
        .placements
        .iter()
        .filter(|placement| placement.kind == PlacementKind::Train)
        .map(|placement| placement.raw_task_index)
        .collect();

    train_tasks.sort_unstable();
    train_tasks.dedup();
    assert_eq!(train_tasks.len(), 23);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_enemy_weapons_merge_their_mef_attachments() {
    let scene = support::world_scene("location0/level1");
    let weapon = scene
        .geometry
        .placements
        .iter()
        .find(|placement| {
            placement.kind == PlacementKind::EnemyWeapon
                && placement.model_name.as_str() == "103_01_1"
        })
        .expect("enemy carried weapon");
    let mesh = &scene.geometry.models[weapon.mesh_index];

    assert_eq!(mesh.attachments.len(), 2);
    assert!(mesh.sections.len() > 1);
    assert!(mesh.collision_parts.is_empty());
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level11_grounds_elevator_soldier_on_nearby_floor() {
    let scene = support::world_scene("location0/level11");
    let soldier = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 1939)
        .expect("level11 elevator soldier placement");
    let bounds = scene.geometry.models[soldier.mesh_index]
        .bounds
        .expect("skinned soldier bounds");
    let declared_y =
        soldier.source_position.z as f32 / 4096.0 - scene.geometry.origin_engine.y as f32;
    let feet_y = soldier.transform.translation.y + bounds.min.y;
    let drop = declared_y - feet_y;

    assert!(
        (0.5..1.5).contains(&drop),
        "elevator soldier should settle on the nearby floor, dropped {drop} m"
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level14_renders_female_soldiers_gun_holders_and_car() {
    let scene = support::world_scene("location0/level14");

    assert!(scene.geometry.terrain.geometry.mesh_groups.is_empty());
    assert_eq!(
        support::placement_count(&scene, PlacementKind::HumanSoldier),
        56
    );
    assert_eq!(
        support::placement_count(&scene, PlacementKind::HumanSoldierFemale),
        5
    );
    assert_eq!(support::placement_count(&scene, PlacementKind::Car), 1);
    assert_eq!(
        support::placement_count(&scene, PlacementKind::AiStationaryGunHolder),
        9
    );
    assert!(
        scene
            .geometry
            .placements
            .iter()
            .filter(|placement| matches!(
                placement.kind,
                PlacementKind::HumanSoldier
                    | PlacementKind::HumanSoldierFemale
                    | PlacementKind::Car
                    | PlacementKind::AiStationaryGunHolder
            ))
            .all(|placement| {
                placement.lightmap.is_some() || placement.baked_vertex_colours.is_some()
            })
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level11_actors_expose_loaded_collision_bounds() {
    let scene = support::world_scene("location0/level11");
    let resolved = scene
        .actor_collision_bounds()
        .expect("actor collision bounds");
    let soldier = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 1939)
        .expect("level11 elevator soldier placement");
    let bounds = resolved
        .iter()
        .find(|bounds| bounds.raw_task_index == 1939)
        .expect("resolved elevator soldier bounds");
    let local = scene.geometry.models[soldier.mesh_index]
        .bounds
        .expect("skinned soldier bounds");
    let center = soldier.transform.transform_point(local.center());
    let reference = soldier
        .source_position
        .to_engine()
        .rebase(scene.geometry.origin_engine);
    let half = local.half_extents();
    let expected_radius = (half.x * half.x + half.y * half.y + half.z * half.z).sqrt();

    assert!(
        resolved
            .iter()
            .all(|bounds| bounds.radius.is_finite() && bounds.radius > 0.5),
        "all actor placements must expose positive loaded model radii"
    );
    assert!((bounds.center_offset.x - (center.x - reference.x)).abs() < 1.0e-3);
    assert!((bounds.center_offset.y - (center.y - reference.y)).abs() < 1.0e-3);
    assert!((bounds.center_offset.z - (center.z - reference.z)).abs() < 1.0e-3);
    assert!((bounds.radius - expected_radius).abs() < 1.0e-3);

    let declared_y =
        soldier.source_position.z as f32 / 4096.0 - scene.geometry.origin_engine.y as f32;
    let feet_y = soldier.transform.translation.y + local.min.y;
    let drop = declared_y - feet_y;

    assert!((0.5..1.5).contains(&drop), "elevator soldier drop {drop}");
    assert!(
        (bounds.center_offset.y - (half.y - drop)).abs() < 1.0e-3,
        "grounded elevator soldier bounds must reflect the loaded support drop"
    );
}
