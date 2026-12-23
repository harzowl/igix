//! Opt-in level 1 cutscene vehicle/audio trace checks.

use std::collections::{HashMap, HashSet};

use igix_assets::DataRoot;
use igix_core::{MissionPath, RenderPosition};
use igix_gameplay::GameplaySession;
use igix_gameplay::SoundPlaybackParameters;
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_test_support::corpus_root;
use igix_world::{VehicleControlInput, VehicleRuntime, WorldScene, WorldSoundState};

/// Verifies one playback request's sample decodes to audible PCM.
fn sample_request_audible(
    session: &GameplaySession,
    sample_key: &str,
    volume: f32,
    active_sounds: &mut HashSet<String>,
) -> bool {
    if volume <= 0.0 {
        return false;
    }

    let bytes = session
        .load_sound_sample(sample_key)
        .expect("sample load")
        .expect("sample present");
    let sample = igix_formats_ilsf::IlsfSample::parse(&bytes).expect("ILSF");
    let pcm = sample.decode_pcm().expect("PCM");

    if pcm.iter().any(|value| *value != 0) {
        active_sounds.insert(sample_key.to_owned());

        true
    } else {
        false
    }
}

/// Collects active sounds and audible sample keys for current playback requests.
fn sample_audio(session: &GameplaySession, active_sounds: &mut HashSet<String>) -> usize {
    let mut audible = 0_usize;

    for request in session.sound_playback_requests() {
        if sample_request_audible(
            session,
            &request.sample_key,
            request.mix.volume,
            active_sounds,
        ) {
            audible += 1;
        }
    }

    audible
}

/// Builds runtime sound parameters and world position for one vehicle sound source.
fn sound_inputs(state: &WorldSoundState) -> (SoundPlaybackParameters, WorldVector) {
    let position = state.position;
    let world = WorldVector::new(
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
    );

    (
        SoundPlaybackParameters::from_floats(&state.parameters),
        world,
    )
}

/// Collects audible samples from loaded vehicle/train sound definitions and runtime parameters.
fn sample_vehicle_audio(
    session: &GameplaySession,
    runtime: &VehicleRuntime,
    active_sounds: &mut HashSet<String>,
) -> usize {
    let mut audible = 0_usize;

    for state in runtime.sound_states() {
        if !state.active {
            continue;
        }

        let (parameters, position) = sound_inputs(&state);
        let requests = session.named_sound_requests_with_parameters(
            -(1 + state.placement_index as i32),
            &state.sound_name,
            position,
            false,
            false,
            &parameters,
        );

        for request in requests {
            if sample_request_audible(
                session,
                &request.sample_key,
                request.mix.volume,
                active_sounds,
            ) {
                audible += 1;
            }
        }
    }

    audible
}

/// Returns AnimTask controls projected into vehicle runtime inputs.
fn vehicle_controls(session: &GameplaySession) -> Vec<VehicleControlInput> {
    let mut controls = Vec::new();

    for drive in session.anim_task_drives() {
        if let Some(input) = VehicleControlInput::from_anim_task_drive(&drive) {
            controls.push(input);
        }
    }

    controls
}

/// Records placement indices whose transforms moved from their initial positions.
fn record_moved(
    runtime: &VehicleRuntime,
    initial: &HashMap<usize, RenderPosition>,
    moved: &mut HashSet<usize>,
) {
    for update in runtime.sample_updates() {
        if let Some(start) = initial.get(&update.placement_index)
            && ((update.transform.translation.x - start.x).abs() > 0.05
                || (update.transform.translation.z - start.z).abs() > 0.05)
        {
            moved.insert(update.placement_index);
        }
    }
}

/// Builds one level gameplay session at the canonical synthetic spawn.
fn gameplay_session(root: &DataRoot, path: &MissionPath) -> GameplaySession {
    GameplaySession::builder()
        .root(root)
        .mission_path(path)
        .spawn_position(WorldVector::new(1.0, 0.0, 2.0))
        .spawn_yaw(45.0)
        .build()
        .expect("gameplay session")
}

/// Builds one level session with loaded model magic vertices from its world.
fn level_session_with_world(root: &DataRoot, path: &MissionPath) -> (WorldScene, GameplaySession) {
    let world = WorldScene::builder()
        .root(root)
        .mission(path)
        .build()
        .expect("world scene");
    let mut session = gameplay_session(root, path);

    session.set_model_magic_vertices(igix_host::world_model_magic_vertices(&world));

    (world, session)
}

/// Runs a fixed-step cutscene trace and returns movement and audio evidence.
fn trace_level1_cutscene(
    root: &DataRoot,
    path: &MissionPath,
) -> (HashSet<usize>, HashSet<String>, usize) {
    let (world, mut session) = level_session_with_world(root, path);
    let mut runtime = world.presentation.dynamics.vehicle_runtime();
    let collision = CollisionWorld::default();
    let initial: HashMap<usize, RenderPosition> = runtime
        .sample_updates()
        .into_iter()
        .map(|update| (update.placement_index, update.transform.translation))
        .collect();
    let mut moved = HashSet::new();
    let mut active_sounds = HashSet::new();
    let mut audible_samples = 0_usize;

    for tick in 0..450 {
        session
            .step(&PlayerInput::default(), &[], &collision)
            .expect("step");

        let controls = vehicle_controls(&session);
        runtime.sync_car_ai_gates(&session);
        runtime.step(1.0 / 30.0, &controls, &collision);

        if tick % 15 == 0 || tick == 449 {
            record_moved(&runtime, &initial, &mut moved);
            audible_samples += sample_audio(&session, &mut active_sounds);
            audible_samples += sample_vehicle_audio(&session, &runtime, &mut active_sounds);
        }
    }

    (moved, active_sounds, audible_samples)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_skip_stops_conditional_sound_requests() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let path = MissionPath::parse("location0/level1").expect("mission path");
    let (_world, mut session) = level_session_with_world(&root, &path);
    let collision = CollisionWorld::default();

    for _ in 0..120 {
        session
            .advance(1.0 / 60.0, &PlayerInput::default(), &[], &collision)
            .expect("pre-skip gameplay step");
    }

    assert!(session.cutscene_active(), "intro cutscene should be active");
    assert!(
        !session.sound_playback_requests().is_empty(),
        "cutscene should have active conditional sounds"
    );

    for _ in 0..12 {
        session.set_break_cutscene_key(true);
        session
            .advance(1.0 / 60.0, &PlayerInput::default(), &[], &collision)
            .expect("skip key gameplay step");
    }

    session.set_break_cutscene_key(false);
    session
        .advance(1.0 / 60.0, &PlayerInput::default(), &[], &collision)
        .expect("post-skip gameplay step");

    assert!(!session.cutscene_active(), "cutscene should stop on skip");
    assert!(
        session
            .sound_playback_requests()
            .iter()
            .all(|request| request.source_task_id < -1_000_000_000),
        "skip must stop every conditional cutscene sound request"
    );

    for drive in session.conditional_sound_drives() {
        assert!(!drive.running, "{}", drive.playback.sound_name);
        assert!(!drive.playback.playing, "{}", drive.playback.sound_name);
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_intro_cutscene_vehicles_move_and_request_audible_audio() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let path = MissionPath::parse("location0/level1").expect("mission path");
    let (moved, active_sounds, audible_samples) = trace_level1_cutscene(&root, &path);

    assert!(!moved.is_empty(), "expected cutscene vehicles to move");
    assert!(
        active_sounds.contains("M1_HELIGEN01")
            || active_sounds.contains("_CUT01_01")
            || active_sounds.contains("M1_HELIBLAD02")
            || active_sounds.contains("HELICOPTER_1")
            || active_sounds.contains("TRUCK_ENGINE"),
        "expected active level1 cutscene sounds, got {active_sounds:?}"
    );
    assert!(
        active_sounds.contains("HELICOPTER_1")
            || active_sounds.contains("TRUCK_ENGINE")
            || active_sounds.contains("TRUCK_IDLE"),
        "expected loaded vehicle graph sounds, got {active_sounds:?}"
    );
    assert!(audible_samples > 0);
}
