//! Session preparation, settings wiring and window default tests.

use std::path::PathBuf;

use bevy::input::ButtonInput;
use bevy::prelude::KeyCode;
use bevy::window::{CursorGrabMode, CursorOptions, PresentMode};
use igix_settings::Settings;

use crate::session::ViewerSession;
use crate::tests::approx;
use crate::tests::fixture;
use crate::window::sync_cursor;

fn settings_with_mission(mission: &str) -> Settings {
    let mut settings = Settings::default();

    settings.paths.game_dir = PathBuf::from("synthetic-data");
    settings.viewer.mission = mission.to_owned();

    settings
}

#[test]
fn prepare_wires_settings_into_window_camera_hud_and_hints() {
    let (world, render) = fixture::world_and_render();
    let mut settings = settings_with_mission("location0/level2");

    settings.controls.move_speed = 33.0;
    settings.controls.boost_multiplier = 3.0;
    settings.hud.visible = false;
    settings.display.width = 1600;
    settings.display.height = 900;
    settings.display.vsync = false;
    settings.display.gamma = 1.5;
    settings.controls.mouse_invert = true;

    let session = ViewerSession::builder()
        .settings(settings)
        .world(&world)
        .render_scene(render)
        .build()
        .expect("valid session");
    let window = session.window_config();
    let text = session.initial_hud_text();

    assert_eq!(window.title, "IGIX - location0/level2");
    assert_eq!(window.width, 1600);
    assert_eq!(window.height, 900);
    assert!(!window.vsync);
    assert!(approx(session.state().camera.yaw(), 0.5));
    assert!(approx(session.state().camera.pitch(), 0.1));
    assert!(approx(session.state().camera.current_speed(), 33.0));
    assert!(approx(session.state().display_gamma, 1.5));
    assert!(!session.state().input.hud_visible());
    assert!(text.contains("Mission: location0/level2"), "{text}");
    assert!(text.contains("tasks 12"), "{text}");
    assert!(text.contains("speed 33.00 m/s"), "{text}");
    assert!(text.contains("Frame: 0.00 ms | 0.0 FPS"), "{text}");
    assert!(
        text.contains("Hint: Click the focused window to capture the mouse"),
        "{text}"
    );
}

#[test]
fn default_window_config_is_resizable_1280x720_vsync_with_mission_title() {
    let (world, render) = fixture::world_and_render();
    let session = ViewerSession::builder()
        .settings(settings_with_mission("location0/level1"))
        .world(&world)
        .render_scene(render)
        .build()
        .expect("valid session");
    let config = session.window_config();
    let window = config.to_bevy_window();

    assert_eq!(config.width, 1280);
    assert_eq!(config.height, 720);
    assert!(config.vsync);
    assert_eq!(window.title, "IGIX - location0/level1");
    assert_eq!(window.present_mode, PresentMode::AutoVsync);
    assert!(window.resizable);
    assert!(approx(window.resolution.width(), 1280.0));
    assert!(approx(window.resolution.height(), 720.0));

    let mut disabled = settings_with_mission("location0/level1");

    disabled.display.vsync = false;

    let (second_world, second_render) = fixture::world_and_render();
    let no_vsync = ViewerSession::builder()
        .settings(disabled)
        .world(&second_world)
        .render_scene(second_render)
        .build()
        .expect("valid session");

    assert_eq!(
        no_vsync.window_config().to_bevy_window().present_mode,
        PresentMode::AutoNoVsync
    );
}

#[test]
fn prepare_rejects_invalid_settings_before_window_or_state() {
    let (world, render) = fixture::world_and_render();
    let mut invalid_mission = settings_with_mission("../level1");
    let error = ViewerSession::builder()
        .settings(invalid_mission.clone())
        .world(&world)
        .render_scene(render.clone())
        .build()
        .expect_err("invalid mission");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "viewer.mission");
    assert!(error.to_string().contains("invalid mission path"));

    invalid_mission.viewer.mission = "location0/level1".to_owned();
    invalid_mission.controls.move_speed = 0.0;

    let error = ViewerSession::builder()
        .settings(invalid_mission)
        .world(&world)
        .render_scene(render)
        .build()
        .expect_err("invalid speed");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "controls.move_speed");
    assert!(error.to_string().contains("greater than 0"));
}

#[test]
fn prepare_applies_configured_input_and_rejects_invalid_tokens() {
    let (world, render) = fixture::world_and_render();
    let mut settings = settings_with_mission("location0/level1");

    settings.inputs.move_forward = "Up".into();

    let session = ViewerSession::builder()
        .settings(settings)
        .world(&world)
        .render_scene(render)
        .build()
        .expect("configured input session");
    let mut keys = ButtonInput::<KeyCode>::default();

    keys.press(KeyCode::ArrowUp);

    assert!(
        session
            .state()
            .input_bindings
            .player_input(&keys, None, Default::default(), true)
            .forward
    );

    let (invalid_world, invalid_render) = fixture::world_and_render();
    let mut invalid = settings_with_mission("location0/level1");

    invalid.inputs.fire = "MouseUnknown".into();

    let error = ViewerSession::builder()
        .settings(invalid)
        .world(&invalid_world)
        .render_scene(invalid_render)
        .build()
        .expect_err("invalid configured input");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "inputs.fire");
    assert!(error.reason().contains("MouseUnknown"));
}

#[test]
fn cursor_options_follow_capture_state_without_cursor_warp() {
    let mut cursor = CursorOptions::default();

    sync_cursor(&mut cursor, true);
    assert!(!cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::Locked);

    sync_cursor(&mut cursor, false);
    assert!(cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::None);
}

/// Loaded level world, gameplay session, vehicle runtime and stage collision.
struct CollisionLevel {
    /// Assembled static world scene.
    world: igix_world::WorldScene,

    /// Active gameplay session driving AnimTasks.
    session: igix_gameplay::GameplaySession,

    /// Mutable fixed-step vehicle runtime.
    runtime: igix_world::VehicleRuntime,

    /// Stage collision built from models and terrain.
    collision: igix_gameplay::player::CollisionWorld,
}

/// Loaded retail level assets, mission path, world scene and stage collision.
struct LoadedLevel {
    /// Retail data root.
    root: igix_assets::DataRoot,

    /// Parsed mission path.
    mission: igix_core::MissionPath,

    /// Assembled static world scene.
    world: igix_world::WorldScene,

    /// Stage collision built from models and terrain.
    collision: igix_gameplay::player::CollisionWorld,
}

/// Loads one retail corpus level, its world scene and stage collision.
fn load_level(level: &str) -> LoadedLevel {
    let root = igix_assets::DataRoot::open(igix_test_support::corpus_root()).expect("corpus root");
    let mission =
        igix_core::MissionPath::parse(&format!("location0/{level}")).expect("mission path");
    let world = igix_world::WorldScene::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("world scene");
    let collision = crate::session::world_collision(&world, None).expect("stage collision");

    LoadedLevel {
        root,
        mission,
        world,
        collision,
    }
}

/// Builds one retail gameplay session at a supplied render-local spawn.
fn level_session(
    level: &LoadedLevel,
    spawn: igix_gameplay::player::WorldVector,
    yaw: f64,
) -> igix_gameplay::GameplaySession {
    let mut session = igix_gameplay::GameplaySession::builder()
        .root(&level.root)
        .mission_path(&level.mission)
        .spawn_yaw(yaw)
        .spawn_position(spawn)
        .build()
        .expect("gameplay session");

    session.set_model_magic_vertices(crate::session::world_model_magic_vertices(&level.world));

    session
}

/// Loads one retail corpus level with stage collision and a gameplay session.
fn collision_level(level: &str) -> CollisionLevel {
    let loaded = load_level(level);
    let hazards = crate::session::fence_hazards(&loaded.world).expect("fence hazards");
    let runtime = loaded.world.presentation.dynamics.vehicle_runtime();
    let spawn = igix_gameplay::player::WorldVector::new(1.0, 0.0, 2.0);
    let mut session = level_session(&loaded, spawn, 45.0);

    session.set_fence_hazards(hazards);

    CollisionLevel {
        world: loaded.world,
        session,
        runtime,
        collision: loaded.collision,
    }
}

/// Advances gameplay and the world vehicle runtime against stage collision.
fn step_collision_runtime(
    session: &mut igix_gameplay::GameplaySession,
    runtime: &mut igix_world::VehicleRuntime,
    collision: &igix_gameplay::player::CollisionWorld,
    ticks: usize,
) {
    for _ in 0..ticks {
        session
            .step(
                &igix_gameplay::player::PlayerInput::default(),
                &[],
                collision,
            )
            .expect("gameplay step");

        let controls: Vec<igix_world::VehicleControlInput> = session
            .anim_task_drives()
            .iter()
            .filter_map(igix_world::VehicleControlInput::from_anim_task_drive)
            .collect();

        runtime.sync_car_ai_gates(session);
        runtime.step(1.0 / 30.0, &controls, collision);
    }
}

/// Returns one runtime-sampled placement translation.
fn sampled_translation(
    runtime: &igix_world::VehicleRuntime,
    index: usize,
) -> igix_core::RenderPosition {
    runtime
        .sample_updates()
        .into_iter()
        .find(|update| update.placement_index == index)
        .expect("runtime placement")
        .transform
        .translation
}

/// Returns the linked cutscene camera offset from the current helicopter task pose.
fn camera_heli_offset(level: &CollisionLevel) -> Option<(f64, f64, f64)> {
    let camera = level.session.cutscene_camera_pose()?;
    let heli = level
        .runtime
        .sampled_task_poses(level.runtime.interpolation_alpha())
        .into_iter()
        .find(|pose| pose.raw_task_index == 829)?
        .transform
        .translation;

    Some((
        camera.position.x - f64::from(heli.x),
        camera.position.y - f64::from(heli.y),
        camera.position.z - f64::from(heli.z),
    ))
}

/// Advances one gameplay frame and publishes same-frame vehicle link poses.
fn advance_level_frame(level: &mut CollisionLevel, delta: f64) {
    level
        .session
        .advance(
            delta,
            &igix_gameplay::player::PlayerInput::default(),
            &[],
            &level.collision,
        )
        .expect("gameplay frame");

    let controls: Vec<igix_world::VehicleControlInput> = level
        .session
        .anim_task_drives()
        .iter()
        .filter_map(igix_world::VehicleControlInput::from_anim_task_drive)
        .collect();

    level.runtime.sync_car_ai_gates(&level.session);
    level.runtime.step(delta, &controls, &level.collision);
    crate::gameplay::sync_vehicle_task_poses(&mut level.session, &level.runtime);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_link_matches_current_vehicle_pose() {
    let mut level = collision_level("level1");
    let mut previous: Option<(f64, f64, f64)> = None;
    let mut max_offset_step = 0.0_f64;

    for frame in 0..90 {
        let delta = if frame == 45 { 1.0 / 60.0 } else { 1.0 / 240.0 };

        advance_level_frame(&mut level, delta);

        let Some(offset) = camera_heli_offset(&level) else {
            continue;
        };

        if let Some(previous) = previous {
            let step = ((offset.0 - previous.0).powi(2)
                + (offset.1 - previous.1).powi(2)
                + (offset.2 - previous.2).powi(2))
            .sqrt();

            if frame > 10 {
                max_offset_step = max_offset_step.max(step);
            }
        }

        previous = Some(offset);
    }

    assert!(
        max_offset_step < 0.15,
        "camera/heli offset jumped by {max_offset_step}"
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level6_apc_waits_for_alarm_container_gate() {
    use igix_world::PlacementKind;

    let mut level = collision_level("level6");
    let car_index = level
        .world
        .geometry
        .placements
        .iter()
        .position(|placement| {
            placement.kind == PlacementKind::Car
                && placement.raw_task_index == 1288
                && placement.attachment_path.is_empty()
        })
        .expect("car placement");
    let start = sampled_translation(&level.runtime, car_index);

    step_collision_runtime(
        &mut level.session,
        &mut level.runtime,
        &level.collision,
        120,
    );

    let end = sampled_translation(&level.runtime, car_index);
    let horizontal = (end.x - start.x).hypot(end.z - start.z);

    assert!(
        horizontal < 0.01,
        "container-gated APC moved early: {horizontal}"
    );
    assert!(
        (end.y - start.y).abs() < 0.01,
        "container-gated APC drifted"
    );
}

/// Finds one root vehicle placement matching a raw mission task index.
fn root_vehicle_index(level: &CollisionLevel, raw_task_index: usize) -> usize {
    use igix_world::PlacementKind;

    let placements = &level.world.geometry.placements;

    placements
        .iter()
        .enumerate()
        .find_map(|(index, placement)| {
            let matches_vehicle = matches!(
                placement.kind,
                PlacementKind::Car | PlacementKind::Heli | PlacementKind::Plane
            );

            (placement.raw_task_index == raw_task_index
                && placement.attachment_path.is_empty()
                && matches_vehicle)
                .then_some(index)
        })
        .expect("vehicle placement")
}

/// Asserts authored movement and container gating for one level7 vehicle.
fn assert_level7_vehicle_motion(
    runtime: &igix_world::VehicleRuntime,
    slot: usize,
    index: usize,
    start: igix_core::RenderPosition,
) {
    let end = sampled_translation(runtime, index);
    let horizontal = (end.x - start.x).hypot(end.z - start.z);

    if slot == 2 {
        assert!(
            horizontal < 0.01,
            "container-gated plane {index} moved early {horizontal}"
        );
    } else {
        assert!(horizontal > 2.0, "vehicle {index} moved {horizontal}");
    }

    if slot == 0 {
        assert!(
            (end.y - start.y).abs() < 1.5,
            "car left terrain: {}",
            end.y - start.y
        );
    }
}

/// Loads level7, records starting poses and advances the known moving vehicles.
fn level7_motion_fixture() -> (CollisionLevel, Vec<usize>, Vec<igix_core::RenderPosition>) {
    let mut level = collision_level("level7");
    let indices: Vec<usize> = [1036_usize, 1701, 1704]
        .into_iter()
        .map(|raw| root_vehicle_index(&level, raw))
        .collect();
    let starts: Vec<igix_core::RenderPosition> = indices
        .iter()
        .map(|&index| sampled_translation(&level.runtime, index))
        .collect();

    step_collision_runtime(
        &mut level.session,
        &mut level.runtime,
        &level.collision,
        120,
    );

    (level, indices, starts)
}

/// Asserts known level7 vehicles moved as authored or rest at starting poses.
fn assert_level7_motion(
    level: &CollisionLevel,
    indices: &[usize],
    starts: &[igix_core::RenderPosition],
    at_rest: bool,
) {
    for (slot, &index) in indices.iter().enumerate() {
        if at_rest {
            let reset = sampled_translation(&level.runtime, index);

            assert!((reset.x - starts[slot].x).abs() < 1.0e-4);
            assert!((reset.y - starts[slot].y).abs() < 1.0e-4);
            assert!((reset.z - starts[slot].z).abs() < 1.0e-4);
        } else {
            assert_level7_vehicle_motion(&level.runtime, slot, index, starts[slot]);
        }
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level7_car_heli_and_planes_move_with_stage_collision() {
    let (level, indices, starts) = level7_motion_fixture();

    assert_level7_motion(&level, &indices, &starts, false);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level7_vehicles_move_again_after_retry() {
    let (mut level, indices, starts) = level7_motion_fixture();

    level.session.retry();
    level.runtime.restart();
    assert_level7_motion(&level, &indices, &starts, true);

    step_collision_runtime(
        &mut level.session,
        &mut level.runtime,
        &level.collision,
        120,
    );

    assert_level7_motion(&level, &indices, &starts, false);
}

/// Asserts loaded magic destruction emitted one scaled explosion descriptor.
fn assert_magic_destruction_effect(
    level: &CollisionLevel,
    target: &igix_world::ExplodeMagicObjectState,
) {
    assert!(level.session.effect_descriptors().iter().any(|descriptor| {
        matches!(
            descriptor,
            igix_gameplay::systems::EffectDescriptor::Explosion {
                horizontal_scale,
                vertical_scale,
                fireballs,
                ..
            } if (*horizontal_scale - target.effect.horizontal_scale).abs() < 1.0e-6
                && (*vertical_scale - target.effect.vertical_scale).abs() < 1.0e-6
                && *fireballs == target.effect.fireball_count.max(0) as u32
        )
    }));
}

/// Asserts loaded destroyed model variants exist for one magic attachment.
fn assert_magic_destruction_variant(
    level: &CollisionLevel,
    target: &igix_world::ExplodeMagicObjectState,
) {
    assert!(
        level
            .world
            .presentation
            .presentation_objects
            .iter()
            .any(|object| {
                object.raw_task_index == target.raw_task_index
                    && object.attachment_path == target.attachment_path
                    && object.variants.iter().any(|variant| {
                        variant
                            .model_name
                            .eq_ignore_ascii_case(&target.destroyed_model)
                    })
            })
    );
}

/// Steps one default-input gameplay tick against a collision world.
fn step_default(
    session: &mut igix_gameplay::GameplaySession,
    collision: &igix_gameplay::player::CollisionWorld,
) -> igix_gameplay::GameplayFrame {
    session
        .step(
            &igix_gameplay::player::PlayerInput::default(),
            &[],
            collision,
        )
        .expect("gameplay step")
}

/// Reports whether one frame emitted a landing movement event.
fn frame_has_landing(frame: &igix_gameplay::GameplayFrame) -> bool {
    frame.player.motion_events.iter().any(|event| {
        matches!(
            event.kind,
            igix_gameplay::player::PlayerMotionEventKind::Landing { .. }
        )
    })
}

/// Steps one session until a landing motion event occurs.
fn step_until_landing(
    session: &mut igix_gameplay::GameplaySession,
    collision: &igix_gameplay::player::CollisionWorld,
) -> bool {
    for _ in 0..180 {
        let frame = step_default(session, collision);

        if frame_has_landing(&frame) {
            return true;
        }
    }

    false
}

/// Returns one loaded level's authored render-local spawn position.
fn authored_spawn(level: &LoadedLevel) -> igix_gameplay::player::WorldVector {
    let feet = level.world.geometry.spawn.feet_position();

    igix_gameplay::player::WorldVector::new(f64::from(feet.x), f64::from(feet.y), f64::from(feet.z))
}

/// Loads level1 at its authored spawn body origin and returns starting camera y.
fn level1_intro_session() -> (LoadedLevel, igix_gameplay::GameplaySession, f64) {
    let level = load_level("level1");
    let session = level_session(&level, authored_spawn(&level), 0.0);
    let start_y = session
        .camera_pose_with_world(&igix_gameplay::player::CollisionWorld::default())
        .position
        .y;

    (level, session, start_y)
}

/// Skips the level1 intro cutscene for one step and releases the break key.
fn skip_intro_cutscene(level: &LoadedLevel, session: &mut igix_gameplay::GameplaySession) {
    session.set_break_cutscene_key(true);
    step_default(session, &level.collision);
    session.set_break_cutscene_key(false);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_intro_cutscene_holds_spawn_then_skip_falls_to_terrain() {
    use igix_gameplay::player::{CollisionWorld, PlayerStance};

    let (level, mut session, start_y) = level1_intro_session();

    assert_eq!(session.hud().stance, PlayerStance::Falling);

    let empty_world = CollisionWorld::default();

    for _ in 0..30 {
        let frame = step_default(&mut session, &level.collision);

        assert!(
            !frame_has_landing(&frame),
            "player must not land while the intro cutscene owns the camera"
        );
    }

    assert!(session.cutscene_active(), "intro cutscene should still run");
    assert_eq!(session.hud().stance, PlayerStance::Falling);

    let frozen_y = session.camera_pose_with_world(&empty_world).position.y;

    assert!(
        (frozen_y - start_y).abs() < 0.1,
        "player should hold the authored spawn height during cutscene: start {start_y} frozen {frozen_y}"
    );

    skip_intro_cutscene(&level, &mut session);

    assert!(!session.cutscene_active(), "skip should end intro cutscene");
    assert_eq!(session.hud().stance, PlayerStance::Falling);
    assert!(
        step_until_landing(&mut session, &level.collision),
        "level1 player should land after the intro cutscene releases the spawn fall"
    );
    assert_eq!(session.hud().stance, PlayerStance::Standing);

    let end_y = session.camera_pose_with_world(&empty_world).position.y;

    assert!(end_y < start_y - 1.0, "start {start_y} end {end_y}");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_landing_dips_camera_and_view_model() {
    use igix_gameplay::player::CollisionWorld;

    let (level, mut session, _) = level1_intro_session();

    skip_intro_cutscene(&level, &mut session);
    assert!(
        step_until_landing(&mut session, &level.collision),
        "level1 player should land after the intro cutscene releases the spawn fall"
    );

    let empty_world = CollisionWorld::default();
    let resting_y = session.camera_pose_with_world(&empty_world).position.y;
    let mut deepest_dip = 0.0_f64;

    for _ in 0..16 {
        step_default(&mut session, &level.collision);

        let pose = session.camera_pose_with_world(&empty_world);
        let dip = pose.position.y - resting_y;

        assert!(dip <= 1.0e-6, "landing dip rose above rest: {dip}");
        assert!(
            (pose.view_model_offset_metres - dip * 0.075).abs() < 1.0e-6,
            "view-model dip {} camera dip {dip}",
            pose.view_model_offset_metres
        );
        deepest_dip = deepest_dip.min(dip);
    }

    assert!(
        deepest_dip < -0.1,
        "level1 landing should noticeably dip the view: {deepest_dip}"
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_magic_explosion_event_destroys_model_emits_effect_and_sound() {
    let mut level = collision_level("level1");
    let target = level
        .runtime
        .explode_magic_object_states()
        .into_iter()
        .find(|state| {
            state.destroyed_model == "300_02_1"
                && state.sound_name == "explo_02_m"
                && !state.attachment_path.is_empty()
        })
        .expect("level1 magic explode object");
    let position = igix_gameplay::player::WorldVector::new(
        f64::from(target.position.x),
        f64::from(target.position.y),
        f64::from(target.position.z),
    );

    level
        .session
        .record_explosion_event(position, 10.0, 0.0, target.threshold);
    crate::gameplay::sync_world_explosions(&mut level.session, &mut level.runtime);

    let destroyed = level
        .runtime
        .explode_magic_object_states()
        .into_iter()
        .find(|state| state.placement_index == target.placement_index)
        .expect("destroyed magic object");

    assert!(destroyed.destroyed);
    assert!(crate::object_presentation::magic_object_model_active(
        &destroyed,
        &destroyed.destroyed_model
    ));
    assert_magic_destruction_effect(&level, &target);
    assert_magic_destruction_variant(&level, &target);
    assert!(!level.session.drain_transient_sound_requests().is_empty());
}

#[test]
fn actor_collision_bounds_map_loaded_world_spheres_by_raw_task() {
    use igix_core::{RawPosition, RenderPosition};
    use igix_world::{AxisAlignedBounds, ModelMesh, ModelPlacement, PlacementKind, SceneTransform};

    let (mut world, _render) = fixture::world_and_render();
    let local_bounds = AxisAlignedBounds {
        min: RenderPosition::new(-1.0, -2.0, -1.0),
        max: RenderPosition::new(3.0, 6.0, 7.0),
    };

    world.geometry.models.push(ModelMesh {
        model_name: "host_actor".to_owned(),
        sections: Vec::new(),
        bounds: Some(local_bounds),
        bounding_radius: 4.2,
        attachments: Vec::new(),
        magic_vertices: Vec::new(),
        collision_parts: Vec::new(),
    });
    world.geometry.placements.push(ModelPlacement {
        kind: PlacementKind::HumanSoldierRpg,
        model_name: "host_actor".to_owned(),
        mesh_index: 0,
        raw_task_index: 19,
        model_instance_index: 0,
        local_radius: 4.2,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: Vec::new(),
        transform: SceneTransform::from_translation(RenderPosition::new(4.0, 5.0, -2.0)),
        source_position: RawPosition {
            x: 4.0 * 4096.0,
            y: 2.0 * 4096.0,
            z: 0.0,
        },
        render_bounds: local_bounds,
    });

    let bounds = crate::session::actor_collision_bounds(&world).expect("actor bounds");
    let authored = bounds.get(&19).expect("soldier bounds");

    assert_eq!(bounds.len(), 1);
    assert!((authored.center_offset.x - 1.0).abs() < 1.0e-6);
    assert!((authored.center_offset.y - 7.0).abs() < 1.0e-6);
    assert!((authored.center_offset.z - 3.0).abs() < 1.0e-6);
    assert!((authored.radius - 6.0).abs() < 1.0e-6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level9_world_magic_vertices_supply_grenade_contact_points() {
    let level = collision_level("level9");
    let magic = crate::session::world_model_magic_vertices(&level.world);

    for model in ["135_01_1", "137_01_1"] {
        let vertices = magic
            .get(model)
            .unwrap_or_else(|| panic!("missing magic vertices for {model}"));

        assert!(
            vertices.len() >= 5,
            "{model} contact points: {}",
            vertices.len()
        );
    }
}

/// Builds a live level session with the same model anchors as app startup.
fn live_level_session(level: &LoadedLevel) -> igix_gameplay::GameplaySession {
    let yaw = f64::from(level.world.geometry.spawn.camera_yaw).to_degrees();
    let mut session = level_session(level, authored_spawn(level), yaw);
    let variants = &level.world.presentation.view_model.variants;
    let points: std::collections::BTreeMap<i32, igix_gameplay::player::WorldVector> = variants
        .iter()
        .filter_map(|variant| {
            let point = variant.weapon.magic_vertices.get(3)?;

            Some((
                variant.weapon_id,
                igix_gameplay::player::WorldVector::new(
                    f64::from(point.x),
                    f64::from(point.y),
                    f64::from(point.z),
                ),
            ))
        })
        .collect();

    session.set_weapon_model_points(points.clone());
    session.set_weapon_launch_points(points);
    session.set_actor_collision_bounds(
        crate::session::actor_collision_bounds(&level.world).expect("actor bounds"),
    );
    session.set_break_cutscene_key(true);

    for _ in 0..4 {
        step_default(&mut session, &level.collision);
    }

    session.set_break_cutscene_key(false);

    session
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level4_guard_template_agents_do_not_block_player_fire_effects() {
    let loaded = load_level("level4");
    let mut session = live_level_session(&loaded);

    session.look(0.0, -80.0);
    step_default(&mut session, &loaded.collision);

    let effects = session
        .step(
            &igix_gameplay::player::PlayerInput {
                fire: true,
                ..Default::default()
            },
            &[],
            &loaded.collision,
        )
        .expect("fire step")
        .effects;

    let decal_normal = effects
        .iter()
        .find_map(|descriptor| match descriptor {
            igix_gameplay::systems::EffectDescriptor::Decal { normal, .. } => Some(*normal),
            _ => None,
        })
        .expect("terrain shot decal");

    assert!(decal_normal.y > 0.5, "{effects:?}");
}
