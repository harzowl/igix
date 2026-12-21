//! Opt-in retail corpus checks for runtime animation and motion sampling.

mod support;

use igix_core::RenderPosition;
use igix_world::{
    DynamicPlacementUpdate, PlacementKind, SceneDirection, SceneDynamics, SceneRotation, WorldScene,
};

fn origin() -> RenderPosition {
    RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    }
}

fn sample_at(dynamics: &SceneDynamics, time: f32) -> Vec<DynamicPlacementUpdate> {
    dynamics.sample(time, origin())
}

fn update_for(updates: &[DynamicPlacementUpdate], index: usize) -> &DynamicPlacementUpdate {
    updates
        .iter()
        .find(|update| update.placement_index == index)
        .expect("dynamic placement update")
}

fn assert_updates_finite(updates: &[DynamicPlacementUpdate]) {
    assert!(updates.iter().all(|update| {
        let p = update.transform.translation;
        let r = update.transform.rotation;

        p.x.is_finite()
            && p.y.is_finite()
            && p.z.is_finite()
            && r.x.is_finite()
            && r.y.is_finite()
            && r.z.is_finite()
            && r.w.is_finite()
            && update.sections.iter().flatten().all(|position| {
                position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
            })
            && update
                .section_normals
                .iter()
                .flatten()
                .all(|normal| normal.x.is_finite() && normal.y.is_finite() && normal.z.is_finite())
    }));
}

fn character_indices(scene: &WorldScene) -> Vec<usize> {
    scene
        .geometry
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placement)| {
            matches!(
                placement.kind,
                PlacementKind::HumanSoldier
                    | PlacementKind::HumanSoldierFemale
                    | PlacementKind::HumanSoldierRpg
            )
        })
        .map(|(index, _)| index)
        .collect()
}

fn changed_count(
    scene: &WorldScene,
    start: &[DynamicPlacementUpdate],
    later: &[DynamicPlacementUpdate],
    kind: PlacementKind,
) -> usize {
    scene
        .geometry
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placement)| placement.kind == kind)
        .filter(|(index, _)| {
            update_for(start, *index).transform != update_for(later, *index).transform
        })
        .count()
}

fn forward_x(rotation: SceneRotation) -> (f32, f32) {
    let direction = rotation.rotate_direction(SceneDirection::horizontal(1.0, 0.0));

    (direction.x, direction.z)
}

fn model_forward(rotation: SceneRotation) -> (f32, f32) {
    let direction = rotation.rotate_direction(SceneDirection::horizontal(0.0, -1.0));

    (direction.x, direction.z)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_animates_characters_and_trains() {
    let scene = support::world_scene("location0/level1");
    let dynamics = &scene.presentation.dynamics;

    assert_eq!(dynamics.animated_character_count(), 29);
    assert_eq!(dynamics.train_car_count(), 23);
    assert_eq!(dynamics.dynamic_placement_count(), 259);

    let start = sample_at(dynamics, 0.0);
    let later = sample_at(dynamics, 3.0);

    assert_updates_finite(&start);
    assert_updates_finite(&later);

    let posed_changes = character_indices(&scene)
        .iter()
        .filter(|&&index| update_for(&start, index).sections != update_for(&later, index).sections)
        .count();

    assert!(posed_changes > 0, "characters should animate over time");
    assert!(changed_count(&scene, &start, &later, PlacementKind::Train) > 0);
    assert!(changed_count(&scene, &start, &later, PlacementKind::Heli) > 0);
    assert_enemy_weapons_follow(&scene, &start, &later);
}

/// Asserts hand-carried enemy weapons stay attached and move with their owners.
fn assert_enemy_weapons_follow(
    scene: &WorldScene,
    start: &[DynamicPlacementUpdate],
    later: &[DynamicPlacementUpdate],
) {
    let mut checked = 0;
    let mut moved = 0;

    for (index, weapon) in scene.geometry.placements.iter().enumerate() {
        if weapon.kind != PlacementKind::EnemyWeapon {
            continue;
        }

        let parent_index = scene
            .geometry
            .placements
            .iter()
            .position(|placement| {
                placement.kind == PlacementKind::HumanSoldier
                    && placement.raw_task_index == weapon.raw_task_index
            })
            .expect("weapon parent character");
        let weapon_start = update_for(start, index).transform.translation;
        let parent_start = update_for(start, parent_index).transform.translation;
        let weapon_later = update_for(later, index).transform.translation;
        let dx = weapon_start.x - parent_start.x;
        let dy = weapon_start.y - parent_start.y;
        let dz = weapon_start.z - parent_start.z;
        let offset = (dx * dx + dy * dy + dz * dz).sqrt();

        assert!(offset > 0.05 && offset < 3.0, "weapon offset {offset} m");
        moved += usize::from(weapon_later != weapon_start);
        checked += 1;
    }

    assert_eq!(checked, 26);
    assert!(moved > 0, "animated hands should move carried weapons");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_rotates_objects_moves_vehicles_and_varies_character_poses() {
    let scene = support::world_scene("location0/level3");
    let dynamics = &scene.presentation.dynamics;
    let start = sample_at(dynamics, 0.0);
    let later = sample_at(dynamics, 2.0);

    assert_updates_finite(&start);
    assert_updates_finite(&later);

    let rotating = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::RotatingObject)
        .expect("level3 rotating object");
    let vehicle = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::Car)
        .expect("level3 car");
    let characters = character_indices(&scene);

    assert_ne!(
        update_for(&start, rotating).transform.rotation,
        update_for(&later, rotating).transform.rotation
    );
    assert_ne!(
        update_for(&start, vehicle).transform.translation,
        update_for(&later, vehicle).transform.translation
    );
    assert_dynamic_attachments_follow(&scene, &start, &later);
    assert!(characters.iter().any(|&index| {
        update_for(&start, index).transform.translation
            != update_for(&later, index).transform.translation
    }));
    assert!(same_model_poses_vary(&scene, &characters, &start));
}

fn same_model_poses_vary(
    scene: &WorldScene,
    characters: &[usize],
    start: &[DynamicPlacementUpdate],
) -> bool {
    let mut seen: Vec<(usize, &str)> = Vec::new();

    for &index in characters {
        let placement = &scene.geometry.placements[index];
        let current = update_for(start, index);

        if seen.iter().any(|(other_index, model)| {
            *model == placement.model_name
                && update_for(start, *other_index).sections != current.sections
        }) {
            return true;
        }

        seen.push((index, placement.model_name.as_str()));
    }

    false
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level14_turrets_track_viewer_and_stationary_characters_look_aim() {
    let scene = support::world_scene("location0/level14");
    let dynamics = &scene.presentation.dynamics;

    assert_eq!(dynamics.animated_character_count(), 61);

    let turret_index = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::AiStationaryGunHolder)
        .expect("level14 turret");
    let turret = &scene.geometry.placements[turret_index];
    let (fx, fz) = forward_x(turret.transform.rotation);
    let behind = RenderPosition {
        x: turret.transform.translation.x - fx * 5.0,
        y: turret.transform.translation.y,
        z: turret.transform.translation.z - fz * 5.0,
    };
    let turret_update = dynamics
        .sample(0.0, behind)
        .into_iter()
        .find(|update| update.placement_index == turret_index)
        .expect("turret update");

    assert_ne!(turret_update.transform.rotation, turret.transform.rotation);
    assert_look_aim(&scene, dynamics);
}

fn assert_look_aim(scene: &WorldScene, dynamics: &SceneDynamics) {
    let soldier_index = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::HumanSoldier)
        .expect("level14 soldier");
    let soldier = &scene.geometry.placements[soldier_index];
    let (fx, fz) = model_forward(soldier.transform.rotation);
    let side_target = RenderPosition {
        x: soldier.transform.translation.x - fz * 4.0,
        y: soldier.transform.translation.y,
        z: soldier.transform.translation.z + fx * 4.0,
    };
    let update = dynamics
        .sample(0.0, side_target)
        .into_iter()
        .find(|update| update.placement_index == soldier_index)
        .expect("soldier update");
    let (aimed_x, aimed_z) = model_forward(update.transform.rotation);
    let target_dx = side_target.x - soldier.transform.translation.x;
    let target_dz = side_target.z - soldier.transform.translation.z;
    let target_length = target_dx.hypot(target_dz);
    let dot = (aimed_x * target_dx + aimed_z * target_dz) / target_length;

    assert!(dot > 0.99, "stationary soldier should aim toward viewer");
}

/// Asserts attachments of every vehicle root move with their parent.
fn assert_dynamic_attachments_follow(
    scene: &WorldScene,
    start: &[DynamicPlacementUpdate],
    later: &[DynamicPlacementUpdate],
) {
    let mut checked = 0;

    for (root_index, root) in scene.geometry.placements.iter().enumerate() {
        if !matches!(
            root.kind,
            PlacementKind::Car | PlacementKind::Heli | PlacementKind::Plane
        ) {
            continue;
        }

        for (attachment_index, attachment) in scene.geometry.placements.iter().enumerate() {
            if attachment.attachment_path.is_empty()
                || attachment.raw_task_index != root.raw_task_index
                || attachment.model_instance_index != root.model_instance_index
            {
                continue;
            }

            let start_parent = update_for(start, root_index).transform;
            let start_child = update_for(start, attachment_index).transform;
            let later_parent = update_for(later, root_index).transform;
            let later_child = update_for(later, attachment_index).transform;
            let parent_dx = later_parent.translation.x - start_parent.translation.x;
            let parent_dy = later_parent.translation.y - start_parent.translation.y;
            let parent_dz = later_parent.translation.z - start_parent.translation.z;
            let child_dx = later_child.translation.x - start_child.translation.x;
            let child_dy = later_child.translation.y - start_child.translation.y;
            let child_dz = later_child.translation.z - start_child.translation.z;

            assert!((parent_dx - child_dx).abs() < 1.0e-4);
            assert!((parent_dy - child_dy).abs() < 1.0e-4);
            assert!((parent_dz - child_dz).abs() < 1.0e-4);
            checked += 1;
        }
    }

    assert!(checked > 0, "vehicle attachments should be checked");
}
