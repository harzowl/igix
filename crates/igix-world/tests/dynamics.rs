//! Opt-in retail corpus checks for runtime animation and motion sampling.

mod support;

use igix_assets::DataRoot;
use igix_core::{MissionPath, RenderPosition};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::{GameplaySession, SoundChannel, SoundPlaybackFlags, SoundPlaybackParameters};
use igix_test_support::corpus_root;
use igix_world::{
    DynamicPlacementUpdate, PlacementKind, SceneDirection, SceneDynamics, SceneRotation,
    SceneTransform, VehicleControlInput, VehicleRuntime, WorldScene,
};

fn origin() -> RenderPosition {
    RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    }
}

/// Loads one corpus level with an active gameplay session and vehicle runtime.
fn runtime_level(level_path: &str) -> (WorldScene, GameplaySession, VehicleRuntime) {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse(level_path).expect("valid mission path");
    let world = WorldScene::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("world scene");
    let session = GameplaySession::builder()
        .root(&root)
        .mission_path(&mission)
        .spawn_position(WorldVector::new(1.0, 0.0, 2.0))
        .spawn_yaw(45.0)
        .build()
        .expect("gameplay session");
    let runtime = world.presentation.dynamics.vehicle_runtime();

    (world, session, runtime)
}

/// Projects session AnimTask drives into world runtime vehicle controls.
fn runtime_controls(session: &GameplaySession) -> Vec<VehicleControlInput> {
    session
        .anim_task_drives()
        .iter()
        .filter_map(VehicleControlInput::from_anim_task_drive)
        .collect()
}

/// Advances gameplay and the world vehicle runtime together at 30 Hz ticks.
fn step_runtime(session: &mut GameplaySession, runtime: &mut VehicleRuntime, ticks: usize) {
    let collision = CollisionWorld::default();

    for _ in 0..ticks {
        session
            .step(&PlayerInput::default(), &[], &collision)
            .expect("gameplay step");

        let controls = runtime_controls(session);
        runtime.sync_car_ai_gates(session);
        runtime.step(1.0 / 30.0, &controls, &collision);
    }
}

/// Merges authored placement sampling with published runtime poses like the renderer.
fn merged_updates(
    dynamics: &SceneDynamics,
    runtime: &VehicleRuntime,
    time: f32,
) -> Vec<DynamicPlacementUpdate> {
    let mut updates = dynamics.sample(time, origin());

    for update in runtime.sample_updates_interpolated(1.0) {
        if let Some(existing) = updates
            .iter_mut()
            .find(|existing| existing.placement_index == update.placement_index)
        {
            existing.transform = update.transform;
        } else {
            updates.push(update);
        }
    }

    updates.sort_by_key(|update| update.placement_index);

    updates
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

/// Finds one root placement matching a raw mission task index.
fn root_placement_index(scene: &WorldScene, raw_task_index: usize) -> usize {
    scene
        .geometry
        .placements
        .iter()
        .position(|placement| {
            placement.raw_task_index == raw_task_index && placement.attachment_path.is_empty()
        })
        .expect("root placement")
}

/// Returns one runtime-sampled placement transform by index.
fn runtime_transform(runtime: &VehicleRuntime, index: usize) -> SceneTransform {
    runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == index)
        .expect("runtime placement")
        .transform
}

/// Advances gameplay and runtime until the heli has moved for 541 ticks.
fn advance_heli_moved_ticks(
    session: &mut GameplaySession,
    runtime: &mut VehicleRuntime,
    collision: &CollisionWorld,
    heli_index: usize,
    start: SceneTransform,
) -> SceneTransform {
    let mut moved_ticks = 0_usize;
    let mut end = start;

    for _ in 0..700 {
        session
            .step(&PlayerInput::default(), &[], collision)
            .expect("gameplay step");

        let controls = runtime_controls(session);

        runtime.sync_car_ai_gates(session);
        runtime.step(1.0 / 30.0, &controls, collision);
        end = runtime_transform(runtime, heli_index);

        if end.translation != start.translation {
            moved_ticks += 1;
        }

        if moved_ticks == 541 {
            break;
        }
    }

    assert_eq!(moved_ticks, 541);

    end
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_heli_matches_retail_flight_path() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level1");
    let collision = CollisionWorld::default();
    let heli_index = scene
        .geometry
        .placements
        .iter()
        .position(|placement| {
            placement.raw_task_index == 829 && placement.attachment_path.is_empty()
        })
        .expect("heli placement");
    let start = runtime_transform(&runtime, heli_index);
    let end = advance_heli_moved_ticks(&mut session, &mut runtime, &collision, heli_index, start);
    let delta_x = end.translation.x - start.translation.x;
    let delta_y = end.translation.y - start.translation.y;
    let delta_z = end.translation.z - start.translation.z;

    assert!((delta_x - 18.4960).abs() < 0.05, "dx {delta_x}");
    assert!((delta_y + 69.3768).abs() < 0.05, "dy {delta_y}");
    assert!((delta_z + 699.0965).abs() < 0.05, "dz {delta_z}");
    assert!((end.rotation.x + 0.087_212).abs() < 5.0e-4);
    assert!((end.rotation.y + 0.010_779).abs() < 5.0e-4);
    assert!((end.rotation.z + 0.047_890).abs() < 5.0e-4);
    assert!((end.rotation.w - 0.994_987).abs() < 5.0e-4);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_heli_rotor_copy_counts_match_qvm_definitions() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level1");

    for (model, expected) in [("711_01_1", 1), ("711_02_1", 17), ("712_01_1", 10)] {
        let index = scene
            .geometry
            .placements
            .iter()
            .position(|placement| placement.raw_task_index == 829 && placement.model_name == model)
            .expect("rotor placement");

        assert_eq!(
            scene.presentation.dynamics.rotor_copy_count(index),
            expected
        );
    }

    step_runtime(&mut session, &mut runtime, 3);

    let blade_index = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.raw_task_index == 829 && placement.model_name == "711_02_1")
        .expect("main blade placement");
    let update = runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == blade_index)
        .expect("main blade update");

    assert_eq!(update.replicas.len(), 16);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_animates_characters_and_trains() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level1");
    let dynamics = &scene.presentation.dynamics;

    assert_eq!(dynamics.animated_character_count(), 29);
    assert_eq!(dynamics.train_car_count(), 23);
    assert_eq!(dynamics.dynamic_placement_count(), 259);

    let start = merged_updates(dynamics, &runtime, 0.0);

    step_runtime(&mut session, &mut runtime, 90);

    let later = merged_updates(dynamics, &runtime, 3.0);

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
    assert_dynamic_attachments_follow(&scene, &start, &later);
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
fn level6_car_ai_routes_resolve_graph_drive_commands() {
    let scene = support::world_scene("location0/level6");
    let runtime = scene.presentation.dynamics.vehicle_runtime();
    let car_tasks: Vec<usize> = scene
        .geometry
        .placements
        .iter()
        .filter(|placement| {
            placement.kind == PlacementKind::Car && placement.attachment_path.is_empty()
        })
        .map(|placement| placement.raw_task_index)
        .collect();
    let commands = car_tasks
        .iter()
        .find_map(|raw_task_index| {
            runtime
                .car_ai_route_commands(*raw_task_index)
                .filter(|commands| !commands.is_empty())
        })
        .expect("CarAI commands");

    assert!(
        commands
            .iter()
            .any(|command| matches!(command.command, 2 | 3) && command.node.is_some())
    );
    assert!(commands.iter().any(|command| command.command == 8));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_motion_advances_at_frame_cadence() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level1");
    let collision = CollisionWorld::default();
    let heli = root_placement_index(&scene, 829);
    let helicopter_character = root_placement_index(&scene, 828);
    let train_character = root_placement_index(&scene, 879);
    let start = runtime.sample_updates();

    for _ in 0..1200 {
        session
            .advance(1.0 / 60.0, &PlayerInput::default(), &[], &collision)
            .expect("gameplay frame");

        let controls = runtime_controls(&session);
        runtime.step(1.0 / 60.0, &controls, &collision);
    }

    let later = runtime.sample_updates();

    for (name, index) in [
        ("helicopter", heli),
        ("helicopter character", helicopter_character),
        ("train character", train_character),
    ] {
        let before = update_for(&start, index).transform.translation;
        let after = update_for(&later, index).transform.translation;
        let distance = ((after.x - before.x).powi(2)
            + (after.y - before.y).powi(2)
            + (after.z - before.z).powi(2))
        .sqrt();

        assert!(
            distance > 1.0,
            "{name} should move at frame cadence: {distance}"
        );
    }
}

/// Samples one interpolated root placement at the runtime render phase.
fn interpolated_position(runtime: &VehicleRuntime, placement_index: usize) -> RenderPosition {
    let updates = runtime.sample_updates_interpolated(runtime.interpolation_alpha());

    update_for(&updates, placement_index).transform.translation
}

/// Advances one frame at `delta` and checks the shared interpolation clock phase.
fn step_cutscene_frame(
    session: &mut GameplaySession,
    runtime: &mut VehicleRuntime,
    collision: &CollisionWorld,
    delta: f64,
    frame: usize,
) {
    session
        .advance(delta, &PlayerInput::default(), &[], collision)
        .expect("gameplay frame");

    let controls = runtime_controls(session);

    runtime.sync_car_ai_gates(session);
    runtime.step(delta, &controls, collision);

    let elapsed = (frame + 1) as f64 * delta;
    let ticks = ((elapsed * 30.0) + 1.0e-6).floor();
    let expected_alpha = (elapsed * 30.0 - ticks).clamp(0.0, 1.0) as f32;

    assert!(
        (runtime.interpolation_alpha() - expected_alpha).abs() < 1.0e-4,
        "interpolation clock drifted at frame {frame}"
    );
}

/// Returns the largest adjacent-frame step ratio after the helicopter gets moving.
fn smooth_heli_jump_ratio(
    session: &mut GameplaySession,
    runtime: &mut VehicleRuntime,
    heli: usize,
    gated_train: usize,
    gated_start: RenderPosition,
) -> f64 {
    let collision = CollisionWorld::default();
    let delta = 1.0 / 144.0;
    let mut previous: Option<RenderPosition> = None;
    let mut previous_step = 0.0_f64;
    let mut max_jump_ratio = 0.0_f64;
    let mut moved = false;

    for frame in 0..288 {
        step_cutscene_frame(session, runtime, &collision, delta, frame);

        let heli_position = interpolated_position(runtime, heli);
        let train_position = interpolated_position(runtime, gated_train);

        assert_eq!(
            train_position, gated_start,
            "container-gated train moved early"
        );

        if let Some(last) = previous {
            let step = ((heli_position.x - last.x).powi(2)
                + (heli_position.y - last.y).powi(2)
                + (heli_position.z - last.z).powi(2))
            .sqrt() as f64;

            if step > 1.0e-5 {
                moved = true;
            }

            if previous_step > 0.004 {
                max_jump_ratio = max_jump_ratio.max(step / previous_step);
            }

            previous_step = step;
        }

        previous = Some(heli_position);
    }

    assert!(moved, "helicopter should move during the opening cutscene");

    max_jump_ratio
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_gates_disabled_train_and_interpolates_heli_smoothly() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level1");
    let heli = root_placement_index(&scene, 829);
    let gated_train = root_placement_index(&scene, 814);
    let gated_start = runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == gated_train)
        .expect("train update")
        .transform
        .translation;
    let max_jump_ratio =
        smooth_heli_jump_ratio(&mut session, &mut runtime, heli, gated_train, gated_start);

    assert!(
        max_jump_ratio < 2.0,
        "helicopter interpolation jumped by {max_jump_ratio}"
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_rotates_objects_moves_vehicles_and_varies_character_poses() {
    let (scene, mut session, mut runtime) = runtime_level("location0/level3");
    let dynamics = &scene.presentation.dynamics;
    let start = merged_updates(dynamics, &runtime, 0.0);

    step_runtime(&mut session, &mut runtime, 60);

    let later = merged_updates(dynamics, &runtime, 2.0);

    assert_updates_finite(&start);
    assert_updates_finite(&later);

    let rotating = scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.kind == PlacementKind::RotatingObject)
        .expect("level3 rotating object");

    let characters = character_indices(&scene);

    assert_ne!(
        update_for(&start, rotating).transform.rotation,
        update_for(&later, rotating).transform.rotation
    );

    assert!(
        any_vehicle_moved(&scene, &start, &later),
        "runtime vehicle should move"
    );
    assert_dynamic_attachments_follow(&scene, &start, &later);
    assert!(characters.iter().any(|&index| {
        update_for(&start, index).transform.translation
            != update_for(&later, index).transform.translation
    }));
    assert!(same_model_poses_vary(&scene, &characters, &start));
}

/// Reports whether any vehicle transform differs between two runtime samples.
fn any_vehicle_moved(
    scene: &WorldScene,
    start: &[DynamicPlacementUpdate],
    later: &[DynamicPlacementUpdate],
) -> bool {
    scene
        .geometry
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placement)| {
            matches!(
                placement.kind,
                PlacementKind::Car | PlacementKind::Heli | PlacementKind::Plane
            )
        })
        .any(|(index, _)| {
            update_for(start, index).transform.translation
                != update_for(later, index).transform.translation
        })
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
    let (scene, _session, mut runtime) = runtime_level("location0/level14");
    let dynamics = &scene.presentation.dynamics;

    assert_eq!(dynamics.animated_character_count(), 61);

    let turret_index = scene
        .geometry
        .placements
        .iter()
        .position(|placement| {
            placement.kind == PlacementKind::Attachment && placement.model_name == "456_12_1"
        })
        .expect("level14 AI gun attachment");
    let turret = &scene.geometry.placements[turret_index];
    let (fx, fz) = forward_x(turret.transform.rotation);
    let behind = RenderPosition {
        x: turret.transform.translation.x - fx * 5.0,
        y: turret.transform.translation.y,
        z: turret.transform.translation.z - fz * 5.0,
    };

    runtime.set_viewer_position(behind);
    runtime.step_tick(&[], &CollisionWorld::default());

    let turret_update = runtime
        .sample_updates()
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
            PlacementKind::Car | PlacementKind::Heli | PlacementKind::Plane | PlacementKind::Train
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

            let expected = attachment_expected_translation(
                update_for(start, root_index).transform,
                update_for(start, attachment_index).transform,
                update_for(later, root_index).transform,
            );
            let actual = update_for(later, attachment_index).transform.translation;

            assert!((actual.x - expected.x).abs() < 1.0e-3);
            assert!((actual.y - expected.y).abs() < 1.0e-3);
            assert!((actual.z - expected.z).abs() < 1.0e-3);
            checked += 1;
        }
    }

    assert!(checked > 0, "vehicle attachments should be checked");
}

/// Composes one attachment's initial local offset onto its later parent transform.
fn attachment_expected_translation(
    start_parent: SceneTransform,
    start_child: SceneTransform,
    later_parent: SceneTransform,
) -> RenderPosition {
    let inverse = SceneRotation {
        x: -start_parent.rotation.x,
        y: -start_parent.rotation.y,
        z: -start_parent.rotation.z,
        w: start_parent.rotation.w,
    };
    let delta = RenderPosition {
        x: start_child.translation.x - start_parent.translation.x,
        y: start_child.translation.y - start_parent.translation.y,
        z: start_child.translation.z - start_parent.translation.z,
    };
    let local_translation = inverse.rotate_position(delta);
    let expected_offset = later_parent.rotation.rotate_position(local_translation);

    RenderPosition {
        x: later_parent.translation.x + expected_offset.x,
        y: later_parent.translation.y + expected_offset.y,
        z: later_parent.translation.z + expected_offset.z,
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_vehicle_option_fields_reach_runtime_gates_and_viewcone() {
    let (_world, mut session, mut runtime) = runtime_level("location0/level7");
    let locate = |runtime: &VehicleRuntime| {
        runtime
            .option_states()
            .into_iter()
            .find(|state| state.raw_task_index == 1046)
            .expect("level7 car option state")
    };
    let state = locate(&runtime);

    assert_eq!(state.viewcone_alpha_degrees, 180.0);
    assert_eq!(state.viewcone_gamma_degrees, 120.0);
    assert_eq!(state.viewcone_length_metres, 90.0);
    assert!(!state.open_door);
    assert!(!state.can_fire);

    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("gameplay flow step");
    runtime.sync_vehicle_option_gates(&session);

    assert!(locate(&runtime).can_fire);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_magic_door_attachments_reach_vehicle_runtime() {
    let (level1, _session1, runtime1) = runtime_level("location0/level1");
    let car = runtime1
        .door_states()
        .into_iter()
        .find(|door| door.raw_task_index == 809)
        .expect("level1 car door state");

    assert_eq!(car.kind, igix_world::VehicleDoorKind::Car);
    assert_eq!(car.axis, 0);
    assert!(!car.open);
    assert_eq!(car.current, 0.0);
    assert!((car.target - (-118.0_f32).to_radians()).abs() < 1.0e-5);
    assert!((car.speed_per_tick - 30.0_f32.to_radians() / 30.0).abs() < 1.0e-6);

    let initial = level1.geometry.placements[car.placement_index].transform;
    let update = runtime1
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == car.placement_index)
        .expect("closed door update");

    assert!((update.transform.translation.x - initial.translation.x).abs() < 1.0e-4);
    assert!((update.transform.translation.y - initial.translation.y).abs() < 1.0e-4);
    assert!((update.transform.translation.z - initial.translation.z).abs() < 1.0e-4);

    let (_level6, _session6, runtime6) = runtime_level("location0/level6");
    let heli = runtime6
        .door_states()
        .into_iter()
        .find(|door| door.raw_task_index == 1300)
        .expect("level6 heli door state");

    assert_eq!(heli.kind, igix_world::VehicleDoorKind::Heli);
    assert_eq!(heli.axis, 1);
    assert!(!heli.open);
    assert_eq!(heli.current, 0.0);
    assert_eq!(heli.target, 2.65);
    assert!((heli.speed_per_tick - 0.02).abs() < 1.0e-6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_rudder_attachments_follow_loaded_channels_and_plane_controls() {
    let (scene, _session, mut runtime) = runtime_level("location0/level3");
    let aileron_index = plane_attachment_placement(&scene, "702_06_1");
    let gamma_index = plane_attachment_placement(&scene, "702_08_1");
    let left_index = plane_attachment_placement(&scene, "702_14_1");
    let right_index = plane_attachment_placement(&scene, "702_13_1");
    let initial = runtime.rudder_states();

    assert!(initial.iter().all(|state| state.deflection_radians == 0.0));
    assert!(
        initial
            .iter()
            .any(|state| state.channel == "RUDDER_AILERON" && state.angle_degrees == 10.0)
    );

    step_plane_rudder_controls(&mut runtime);

    let states = runtime.rudder_states();
    let aileron = rudder_state(&states, aileron_index);
    let gamma = rudder_state(&states, gamma_index);
    let left = rudder_state(&states, left_index);
    let right = rudder_state(&states, right_index);

    assert!(aileron.deflection_radians < 0.0);
    assert!((aileron.deflection_radians - gamma.deflection_radians * 2.0).abs() < 1.0e-5);
    assert!((aileron.deflection_radians - left.deflection_radians).abs() < 1.0e-5);
    assert!((aileron.deflection_radians + right.deflection_radians).abs() < 1.0e-5);

    let updates = runtime.sample_updates();
    let closed = scene.geometry.placements[aileron_index].transform.rotation;

    assert_ne!(
        update_for(&updates, aileron_index).transform.rotation,
        closed
    );
}

fn plane_attachment_placement(scene: &WorldScene, model: &str) -> usize {
    scene
        .geometry
        .placements
        .iter()
        .position(|placement| placement.raw_task_index == 1442 && placement.model_name == model)
        .expect("plane attachment placement")
}

fn step_plane_rudder_controls(runtime: &mut VehicleRuntime) {
    let mut parameters = vec![-1.0; 32];

    parameters[3] = 1.0;
    parameters[2] = 0.5;
    parameters[1] = 0.0;
    parameters[0] = 1.0;

    for dispatch_count in 1..=4 {
        let control = VehicleControlInput {
            raw_task_index: 1442,
            running: true,
            dispatch_count,
            parameters: parameters.clone(),
            dispatches: Vec::new(),
        };

        runtime.step_tick(&[control], &CollisionWorld::default());
    }
}

fn rudder_state(
    states: &[igix_world::VehicleRudderState],
    placement_index: usize,
) -> igix_world::VehicleRudderState {
    states
        .iter()
        .find(|state| state.placement_index == placement_index)
        .expect("rudder state")
        .clone()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_gear_attachments_follow_loaded_angles_modes_and_gear_toggle() {
    let (scene, _session, mut runtime) = runtime_level("location0/level3");
    let retract = plane_attachment_placement(&scene, "702_10_1");
    let left = plane_attachment_placement(&scene, "702_12_1");
    let right = plane_attachment_placement(&scene, "702_15_1");
    let initial = runtime.gear_states();

    assert_gear_spec(&initial, retract, 110.0, 1);
    assert_gear_spec(&initial, left, 90.0, 0);
    assert_gear_spec(&initial, right, -90.0, 0);
    assert_eq!(gear_state(&initial, retract).current_radians, 0.0);

    step_plane_part_controls(&mut runtime, false, false, 12, 0.5);

    let deployed = runtime.gear_states();

    assert!(gear_state(&deployed, retract).steering_radians.abs() > 0.2);
    assert_eq!(gear_state(&deployed, left).steering_radians, 0.0);

    step_plane_part_controls(&mut runtime, false, true, 30, 0.5);

    let extended = runtime.gear_states();
    let retract = gear_state(&extended, retract);
    let left = gear_state(&extended, left);
    let right = gear_state(&extended, right);

    assert!(retract.current_radians > 0.5);
    assert!(left.current_radians > 0.5);
    assert!(right.current_radians < -0.5);
    assert_eq!(left.gear_phase, 0xff);
    assert_eq!(retract.steering_radians, 0.0);

    let updates = runtime.sample_updates();
    let closed = scene.geometry.placements[left.placement_index]
        .transform
        .rotation;

    assert_ne!(
        update_for(&updates, left.placement_index)
            .transform
            .rotation,
        closed
    );
}

fn assert_gear_spec(
    states: &[igix_world::VehicleGearState],
    placement_index: usize,
    angle_degrees: f32,
    mode: i32,
) {
    let state = gear_state(states, placement_index);

    assert_eq!(state.angle_degrees, angle_degrees);
    assert_eq!(state.mode, mode);
}

fn gear_state(
    states: &[igix_world::VehicleGearState],
    placement_index: usize,
) -> igix_world::VehicleGearState {
    states
        .iter()
        .find(|state| state.placement_index == placement_index)
        .expect("gear state")
        .clone()
}

fn step_plane_part_controls(
    runtime: &mut VehicleRuntime,
    toggle_canopy: bool,
    toggle_gear: bool,
    ticks: usize,
    third: f32,
) {
    for dispatch_count in 1..=ticks {
        let mut parameters = vec![-1.0; 32];

        parameters[..4].copy_from_slice(&[0.0, 0.0, third, 1.0]);
        parameters[5] = if toggle_canopy && dispatch_count == 1 {
            1.0
        } else {
            -1.0
        };
        parameters[6] = if toggle_gear && dispatch_count == 1 {
            1.0
        } else {
            -1.0
        };

        let control = VehicleControlInput {
            raw_task_index: 1442,
            running: true,
            dispatch_count: dispatch_count as u64,
            parameters,
            dispatches: Vec::new(),
        };

        runtime.step_tick(&[control], &CollisionWorld::default());
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_cockpit_and_hatch_attachments_follow_loaded_angles_and_latches() {
    let (scene, _session, mut runtime) = runtime_level("location0/level3");
    let cockpit_index = plane_attachment_placement(&scene, "702_03_1");
    let hatch_index = plane_attachment_placement(&scene, "702_11_1");

    let initial_cockpit = cockpit_state(&runtime.cockpit_states(), cockpit_index);
    let initial_hatch = hatch_state(&runtime.hatch_states(), hatch_index);

    assert_eq!(initial_cockpit.angle_degrees, 60.0);
    assert!(!initial_cockpit.canopy_open);
    assert_eq!(initial_cockpit.current_radians, 0.0);
    assert_eq!(initial_hatch.angle_degrees, 90.0);
    assert_eq!(initial_hatch.current_radians, 0.0);

    step_plane_part_controls(&mut runtime, true, false, 20, 0.0);

    let cockpit = cockpit_state(&runtime.cockpit_states(), cockpit_index);
    let hatch = hatch_state(&runtime.hatch_states(), hatch_index);

    assert!(cockpit.canopy_open);
    assert!(cockpit.current_radians > 0.2);
    assert_eq!(hatch.current_radians, 0.0);

    assert_retail_surface_rotated(&scene, &runtime, cockpit_index);

    step_plane_part_controls(&mut runtime, true, true, 900, 0.0);

    let cockpit = cockpit_state(&runtime.cockpit_states(), cockpit_index);
    let hatch = hatch_state(&runtime.hatch_states(), hatch_index);

    assert!(!cockpit.canopy_open);
    assert!(cockpit.current_radians < 1.0e-3);
    assert!((hatch.current_radians - 90.0_f32.to_radians()).abs() < 1.0e-4);
    assert_eq!(hatch.hatch_phase, 0);

    assert_retail_surface_rotated(&scene, &runtime, hatch_index);
}

fn assert_retail_surface_rotated(
    scene: &WorldScene,
    runtime: &VehicleRuntime,
    placement_index: usize,
) {
    let updates = runtime.sample_updates();
    let closed = scene.geometry.placements[placement_index]
        .transform
        .rotation;

    assert_ne!(
        update_for(&updates, placement_index).transform.rotation,
        closed
    );
}

fn cockpit_state(
    states: &[igix_world::VehicleCockpitState],
    placement_index: usize,
) -> igix_world::VehicleCockpitState {
    states
        .iter()
        .find(|state| state.placement_index == placement_index)
        .expect("cockpit state")
        .clone()
}

fn hatch_state(
    states: &[igix_world::VehicleHatchState],
    placement_index: usize,
) -> igix_world::VehicleHatchState {
    states
        .iter()
        .find(|state| state.placement_index == placement_index)
        .expect("hatch state")
        .clone()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_ai_stationary_guns_use_loaded_limits_rates_and_sound() {
    let (scene, _session, mut runtime) = runtime_level("location0/level14");
    let states = runtime.ai_gun_states();

    assert_eq!(states.len(), 10);

    let initial = ai_gun_state(&states, 96);
    let gun_index = initial.placement_index;
    let gun = &scene.geometry.placements[gun_index];

    assert_ai_gun_initial(&initial, gun);

    let (fx, fz) = forward_x(gun.transform.rotation);
    let target = RenderPosition {
        x: gun.transform.translation.x - fx * 5.0,
        y: gun.transform.translation.y,
        z: gun.transform.translation.z - fz * 5.0,
    };

    runtime.set_viewer_position(target);
    runtime.step_tick(&[], &CollisionWorld::default());
    assert_ai_gun_turning(&runtime, 96, gun_index);

    for _ in 0..119 {
        runtime.step_tick(&[], &CollisionWorld::default());
    }

    assert_ai_gun_aligned(&runtime, 96, gun_index);
    assert_ai_gun_update_changed(&runtime, gun_index, gun.transform.rotation);
}

fn assert_ai_gun_initial(state: &igix_world::AiGunState, gun: &igix_world::ModelPlacement) {
    assert_eq!(gun.model_name, "456_12_1");
    assert!(support::approx(state.yaw_limit_degrees, 180.0));
    assert!(support::approx(state.min_pitch_degrees, -90.0));
    assert!(support::approx(state.max_pitch_degrees, -10.0));
    assert!(support::approx(state.yaw_speed_degrees_per_second, 60.0));
    assert!(support::approx(state.pitch_speed_degrees_per_second, 60.0));
    assert_eq!(state.sound_name, "tank_turret");
    assert!(!state.sound_active);
    assert_eq!(state.firing.ammo_remaining, 10000);
}

fn assert_ai_gun_turning(runtime: &VehicleRuntime, raw_task_index: usize, gun_index: usize) {
    let turning = ai_gun_state(&runtime.ai_gun_states(), raw_task_index);

    assert!((turning.yaw_degrees.abs() - 2.0).abs() < 1.0e-2);
    assert!((turning.pitch_degrees + 10.0).abs() < 1.0e-2);
    assert!(turning.sound_active);

    let sound = runtime
        .sound_states()
        .into_iter()
        .find(|state| state.placement_index == gun_index)
        .expect("AI gun movement sound");

    assert_eq!(sound.sound_name, "tank_turret");
    assert!(sound.active);
}

fn assert_ai_gun_aligned(runtime: &VehicleRuntime, raw_task_index: usize, gun_index: usize) {
    let aligned = ai_gun_state(&runtime.ai_gun_states(), raw_task_index);

    assert!((aligned.yaw_degrees.abs() - 180.0).abs() < 1.0e-2);
    assert!((aligned.pitch_degrees + 10.0).abs() < 1.0e-2);
    assert!(!aligned.sound_active);
    assert!(aligned.firing.ammo_remaining < 10000);
    assert!(aligned.firing.recoil_degrees > 0.0);
    assert!(
        runtime
            .sound_states()
            .iter()
            .all(|state| state.placement_index != gun_index)
    );
}

fn assert_ai_gun_update_changed(
    runtime: &VehicleRuntime,
    gun_index: usize,
    initial_rotation: SceneRotation,
) {
    let update = runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == gun_index)
        .expect("AI gun update");

    assert_ne!(update.transform.rotation, initial_rotation);
}

fn ai_gun_state(
    states: &[igix_world::AiGunState],
    raw_task_index: usize,
) -> igix_world::AiGunState {
    states
        .iter()
        .find(|state| state.raw_task_index == raw_task_index)
        .expect("AI gun state")
        .clone()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_radar_dish_attachment_sweeps_with_loaded_rate_and_sound_parameter() {
    let (scene, session, mut runtime) = runtime_level("location0/level3");
    let dish = scene
        .geometry
        .placements
        .iter()
        .position(|placement| {
            placement.raw_task_index == 1224 && placement.model_name == "436_02_1"
        })
        .expect("level3 radar dish attachment");

    assert_radar_dish_initial(&radar_state(&runtime.radar_dish_states(), dish));
    assert_radar_dish_sweep(&scene, &session, &mut runtime, dish);
    assert_radar_dish_stops(&session, &mut runtime, dish);
}

fn assert_radar_dish_initial(state: &igix_world::RadarDishState) {
    assert_eq!(state.raw_task_index, 1224);
    assert_eq!(state.sound_name, "radardishsounds");
    assert_eq!(state.rate_degrees_per_second, 90.0);
    assert_eq!(state.acceleration_degrees_per_second_squared, 15.0);
    assert_eq!(state.current_rate_degrees_per_second, 90.0);
    assert_eq!(state.angle_degrees, 0.0);
    assert_eq!(state.sound_parameter, 1.0);
}

fn assert_radar_dish_sweep(
    scene: &WorldScene,
    session: &GameplaySession,
    runtime: &mut VehicleRuntime,
    dish: usize,
) {
    for _ in 0..30 {
        runtime.step_tick(&[], &CollisionWorld::default());
    }

    let turning = radar_state(&runtime.radar_dish_states(), dish);
    let initial_pose = scene.geometry.placements[dish].transform;
    let update = runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == dish)
        .expect("radar dish update");

    assert!((turning.angle_degrees - 90.0).abs() < 1.0e-3);
    assert_eq!(update.transform.translation, initial_pose.translation);
    assert_ne!(update.transform.rotation, initial_pose.rotation);

    let sound = radar_sound_state(runtime, dish);
    let specs = session.named_sound_specs(&sound.sound_name);

    assert!(sound.active);
    assert_eq!(sound.sound_name, "radardishsounds");
    assert_eq!(sound.parameters, vec![1.0]);
    assert_eq!(specs.len(), 3);
    assert!(radar_engine_volume(session, &sound, &specs) > 0.99);
}

fn assert_radar_dish_stops(session: &GameplaySession, runtime: &mut VehicleRuntime, dish: usize) {
    let initial_sound = radar_sound_state(runtime, dish);
    let specs = session.named_sound_specs(&initial_sound.sound_name);

    runtime.stop_radar_dish(dish);

    for _ in 0..10 {
        runtime.step_tick(&[], &CollisionWorld::default());
    }

    let slowing = radar_state(&runtime.radar_dish_states(), dish);
    let slowing_sound = radar_sound_state(runtime, dish);
    let slowing_volume = radar_engine_volume(session, &slowing_sound, &specs);

    assert!((slowing.current_rate_degrees_per_second - 85.0).abs() < 1.0e-3);
    assert!(slowing_volume < 0.95 && slowing_volume > 0.93);

    for _ in 0..200 {
        runtime.step_tick(&[], &CollisionWorld::default());
    }

    let stopped = radar_state(&runtime.radar_dish_states(), dish);
    let stop_angle = stopped.angle_degrees;

    runtime.step_tick(&[], &CollisionWorld::default());

    assert_eq!(stopped.current_rate_degrees_per_second, 0.0);
    assert_eq!(stopped.sound_parameter, 0.0);
    assert_eq!(
        radar_state(&runtime.radar_dish_states(), dish).angle_degrees,
        stop_angle
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_radar_dish_attachments_keep_distinct_authored_rates_and_sources() {
    let (_scene, _session, runtime) = runtime_level("location0/level14");
    let states = runtime.radar_dish_states();

    assert_radar_rate(&states, 134, 320.0);
    assert_radar_rate(&states, 2247, 35.0);
    assert_radar_rate(&states, 2247, 520.0);
    assert!(states.iter().any(|state| {
        state.raw_task_index == 878
            && state.rate_degrees_per_second == 999.0
            && state.acceleration_degrees_per_second_squared == 900.0
    }));

    let shared = states
        .iter()
        .filter(|state| state.raw_task_index == 2247)
        .collect::<Vec<_>>();
    let mut placement_indices = shared
        .iter()
        .map(|state| state.placement_index)
        .collect::<Vec<_>>();

    placement_indices.sort_unstable();
    placement_indices.dedup();
    assert_eq!(placement_indices.len(), 3);

    let sources = runtime
        .sound_states()
        .into_iter()
        .filter(|state| state.raw_task_index == 2247)
        .collect::<Vec<_>>();

    assert_eq!(sources.len(), 3);
    assert!(
        sources
            .iter()
            .all(|state| state.sound_name == "radardishsounds" && state.active)
    );
}

fn assert_radar_rate(states: &[igix_world::RadarDishState], raw: usize, rate: f32) {
    assert!(
        states
            .iter()
            .any(|state| state.raw_task_index == raw && state.rate_degrees_per_second == rate)
    );
}

fn radar_state(
    states: &[igix_world::RadarDishState],
    placement_index: usize,
) -> igix_world::RadarDishState {
    states
        .iter()
        .find(|state| state.placement_index == placement_index)
        .expect("radar dish state")
        .clone()
}

fn radar_sound_state(
    runtime: &VehicleRuntime,
    placement_index: usize,
) -> igix_world::WorldSoundState {
    runtime
        .sound_states()
        .into_iter()
        .find(|state| state.placement_index == placement_index)
        .expect("radar dish sound state")
}

fn radar_engine_volume(
    session: &GameplaySession,
    sound: &igix_world::WorldSoundState,
    specs: &[igix_gameplay::definitions::SoundPlaybackSpec],
) -> f32 {
    let parameters = SoundPlaybackParameters::from_floats(&sound.parameters);
    let position = sound.position;
    let request = session
        .sound_playback_request_for_spec(
            0,
            2,
            &specs[2],
            WorldVector::new(
                f64::from(position.x),
                f64::from(position.y),
                f64::from(position.z),
            ),
            SoundPlaybackFlags {
                simple: false,
                relative_to_microphone: false,
                channel: SoundChannel::Effects,
            },
            &parameters,
        )
        .expect("radar engine request");

    request.mix.volume
}

/// Asserts loaded intact and destroyed variants exist for one magic attachment.
fn assert_explode_magic_variants(scene: &WorldScene, target: &igix_world::ExplodeMagicObjectState) {
    let variants = scene
        .presentation
        .presentation_objects
        .iter()
        .find(|object| {
            object.raw_task_index == target.raw_task_index
                && object.attachment_path == target.attachment_path
        })
        .expect("loaded attachment variant group");

    assert!(variants.variants.iter().any(|variant| {
        variant
            .model_name
            .eq_ignore_ascii_case(&target.intact_model)
    }));
    assert!(variants.variants.iter().any(|variant| {
        variant
            .model_name
            .eq_ignore_ascii_case(&target.destroyed_model)
    }));
}

/// Asserts one loaded magic object destroys once at its authored threshold.
fn assert_explode_magic_destroys_once(
    runtime: &mut VehicleRuntime,
    target: &igix_world::ExplodeMagicObjectState,
) {
    let destroyed = runtime.apply_explosion(target.position, 10.0, 0.0, target.threshold);

    assert!(
        destroyed
            .iter()
            .any(|state| state.placement_index == target.placement_index)
    );

    let stored = runtime
        .explode_magic_object_states()
        .into_iter()
        .find(|state| state.placement_index == target.placement_index)
        .expect("retained magic object state");

    assert!(stored.destroyed);
    assert!(stored.accumulated_blast >= stored.threshold);
    assert!(
        runtime
            .apply_explosion(target.position, 10.0, 0.0, target.threshold)
            .iter()
            .all(|state| state.placement_index != target.placement_index)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_explode_magic_objects_accumulate_blast_and_destroy() {
    let (scene, _session, mut runtime) = runtime_level("location0/level1");
    let states = runtime.explode_magic_object_states();
    let target = states
        .iter()
        .find(|state| {
            !state.destroyed_model.is_empty()
                && !state.attachment_path.is_empty()
                && state.threshold > 0.0
        })
        .expect("loaded explode magic object")
        .clone();

    assert!(states.len() >= 14);
    assert!(!target.destroyed);
    assert!(!target.intact_model.is_empty());
    assert!(
        !target
            .intact_model
            .eq_ignore_ascii_case(&target.destroyed_model)
    );
    assert_eq!(target.destroyed_model, "300_02_1");
    assert_eq!(target.sound_name, "explo_02_m");
    assert!(target.effect.horizontal_scale > 0.0);
    assert!(target.effect.vertical_scale > 0.0);
    assert!(target.effect.fragment_count >= 0);
    assert!(target.effect.fireball_count >= 0);
    assert_explode_magic_variants(&scene, &target);
    assert_explode_magic_destroys_once(&mut runtime, &target);
}

/// Computes one render-local forward offset target for a rocket pod placement.
fn rocket_target_in_front(
    scene: &WorldScene,
    placement_index: usize,
    distance: f32,
) -> RenderPosition {
    let transform = scene
        .geometry
        .placements
        .get(placement_index)
        .expect("rocket pod placement")
        .transform;
    let forward = transform
        .rotation
        .rotate_direction(SceneDirection::horizontal(0.0, -1.0));

    RenderPosition {
        x: transform.translation.x + forward.x * distance,
        y: transform.translation.y + forward.y * distance,
        z: transform.translation.z + forward.z * distance,
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level7_rocket_pods_use_loaded_cooldown_and_launch_missile() {
    let (scene, _session, mut runtime) = runtime_level("location0/level7");
    let pod = runtime
        .rocket_pod_states()
        .into_iter()
        .next()
        .expect("loaded rocket pod");
    let target = rocket_target_in_front(&scene, pod.placement_index, 200.0);
    let collision = CollisionWorld::default();

    assert_eq!(pod.cooldown_limit_ticks, 450);
    assert_eq!(pod.launches, 0);
    runtime.set_rocket_targets(&[target]);

    for _ in 0..500 {
        runtime.step_tick(&[], &collision);

        if runtime
            .rocket_pod_states()
            .iter()
            .any(|state| state.placement_index == pod.placement_index && state.launches > 0)
        {
            break;
        }
    }

    let launched = runtime
        .rocket_pod_states()
        .into_iter()
        .find(|state| state.placement_index == pod.placement_index)
        .expect("retained pod state");

    assert!(launched.launches > 0);
    assert_eq!(launched.last_target, Some(target));
    assert!(runtime.rocket_missile_states().iter().any(|missile| {
        missile.placement_index == pod.placement_index
            && missile.model_name == "700_10_1"
            && missile.target == target
    }));
}
