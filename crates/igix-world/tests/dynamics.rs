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
    let direction = rotation.rotate_direction(SceneDirection {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    });

    (direction.x, direction.z)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_animates_characters_and_trains() {
    let scene = support::world_scene("location0/level1");
    let dynamics = &scene.dynamics;

    assert_eq!(dynamics.animated_character_count(), 29);
    assert_eq!(dynamics.train_car_count(), 23);
    assert_eq!(dynamics.dynamic_placement_count(), 54);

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
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_rotates_objects_moves_vehicles_and_varies_character_poses() {
    let scene = support::world_scene("location0/level3");
    let dynamics = &scene.dynamics;
    let start = sample_at(dynamics, 0.0);
    let later = sample_at(dynamics, 2.0);

    assert_updates_finite(&start);
    assert_updates_finite(&later);

    let rotating = scene
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::RotatingObject)
        .expect("level3 rotating object");
    let vehicle = scene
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
        let placement = &scene.placements[index];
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
    let dynamics = &scene.dynamics;

    assert_eq!(dynamics.animated_character_count(), 61);

    let turret_index = scene
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::AiStationaryGunHolder)
        .expect("level14 turret");
    let turret = &scene.placements[turret_index];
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
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::HumanSoldier)
        .expect("level14 soldier");
    let soldier = &scene.placements[soldier_index];
    let (fx, fz) = forward_x(soldier.transform.rotation);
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
    let (aimed_x, aimed_z) = forward_x(update.transform.rotation);
    let target_dx = side_target.x - soldier.transform.translation.x;
    let target_dz = side_target.z - soldier.transform.translation.z;
    let target_length = target_dx.hypot(target_dz);
    let dot = (aimed_x * target_dx + aimed_z * target_dz) / target_length;

    assert!(dot > 0.99, "stationary soldier should aim toward viewer");
}
