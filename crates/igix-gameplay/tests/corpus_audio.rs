//! Opt-in all-mission cutscene sound and AnimTask corpus checks.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::{
    GameplayDefinitions, SoundCatalog, load_mission_sound_definitions,
};
use igix_gameplay::flow::{ConditionalSoundDrive, MissionFlowRuntime};
use igix_gameplay::player::WorldVector;
use igix_gameplay::{SoundPlaybackParameters, SoundPlaybackRequest};
use igix_test_support::corpus_root;

mod support;

/// Decodes one resolved sound request's sample bytes through ILSF.
fn verify_sample(session: &GameplaySession, sample_key: &str, level: usize) {
    let bytes = session
        .load_sound_sample(sample_key)
        .unwrap_or_else(|error| panic!("level{level} sound load: {error}"))
        .unwrap_or_else(|| panic!("level{level} sample '{sample_key}' missing"));
    let sample = igix_formats_ilsf::IlsfSample::parse(&bytes)
        .unwrap_or_else(|error| panic!("level{level} ILSF parse: {error}"));

    sample
        .decode_pcm()
        .unwrap_or_else(|error| panic!("level{level} decode: {error}"));
}

/// Verifies one conditional sound task resolves to decodable samples.
fn verify_drive(
    root: &DataRoot,
    session: &GameplaySession,
    drive: &ConditionalSoundDrive,
    common: &SoundCatalog,
    level: usize,
) -> usize {
    let specs = session.resolved_sound_specs(drive);

    if specs.is_empty() {
        let mission_sounds = load_mission_sound_definitions(root, session.level_resource_path())
            .expect("mission sound definitions");
        let mission_has_name = mission_sounds
            .as_ref()
            .is_some_and(|catalog| catalog.find(&drive.playback.sound_name).is_some());

        assert!(
            !mission_has_name && common.find(&drive.playback.sound_name).is_none(),
            "level{level} ConditionalSound '{}' failed to resolve a loaded definition",
            drive.playback.sound_name
        );

        return 0;
    }

    for spec in &specs {
        verify_sample(session, &spec.base.sample_key, level);
    }

    specs.len()
}

/// Verifies the mission music sample exists and decodes.
fn verify_music(session: &GameplaySession, level: usize) {
    let bytes = session
        .load_mission_music_sample()
        .unwrap_or_else(|error| panic!("level{level} music: {error}"))
        .unwrap_or_else(|| panic!("level{level} game_music.wav missing"));
    let music = igix_formats_ilsf::IlsfSample::parse(&bytes)
        .unwrap_or_else(|error| panic!("level{level} music parse: {error}"));

    music
        .decode_pcm()
        .unwrap_or_else(|error| panic!("level{level} music decode: {error}"));
}

/// Verifies one mission level's sound drives, AnimTask targets and music.
fn verify_level(root: &DataRoot, common: &SoundCatalog, level: usize) -> (usize, usize) {
    let mission_path = MissionPath::parse(&format!("location0/level{level}")).expect("path");
    let session = GameplaySession::builder()
        .root(root)
        .mission_path(&mission_path)
        .spawn_position(WorldVector::new(1.0, 0.0, 2.0))
        .spawn_yaw(45.0)
        .build()
        .unwrap_or_else(|error| panic!("level{level}: {error}"));
    let drives = session.conditional_sound_drives();
    let sound_tasks = drives.len();

    for drive in &drives {
        if drive.playback.simple {
            let specs = session.resolved_sound_specs(drive);
            assert_eq!(specs.len(), 1, "level{level} simple stream spec");
            assert!(
                !specs[0].looping,
                "level{level} simple stream must not loop"
            );
            assert_eq!(specs[0].base.sample_key, drive.playback.sound_name);
        }
    }

    let samples = drives
        .iter()
        .map(|drive| verify_drive(root, &session, drive, common, level))
        .sum::<usize>();

    for drive in session.anim_task_drives() {
        if drive.target_task_id >= 0 {
            assert!(
                drive.target_raw_task_index.is_some(),
                "level{level} AnimTask target {} unresolved",
                drive.target_task_id
            );
        }
    }

    verify_music(&session, level);

    (sound_tasks, samples)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_location_missions_cutscene_audio_definitions_resolve_samples() {
    let data_root = DataRoot::open(corpus_root()).expect("open corpus root");
    let loaded = GameplayDefinitions::load(&data_root).expect("load definitions");
    assert_eq!(loaded.anim_triggers.len(), 50);
    assert!(
        loaded
            .anim_triggers
            .iter()
            .any(|trigger| trigger.sound_name() == Some("glock_reload_1"))
    );
    assert!(loaded.anim_triggers.iter().all(|trigger| {
        trigger.event_type == igix_gameplay::definitions::AnimTriggerEventType::AnimSound
            && !trigger.sound_name.trim().is_empty()
    }));

    let mut sound_tasks = 0_usize;
    let mut samples = 0_usize;

    for level in 1..=14 {
        let (mission_tasks, mission_samples) = verify_level(&data_root, &loaded.sounds, level);
        sound_tasks += mission_tasks;
        samples += mission_samples;
    }

    assert!(sound_tasks >= 300);
    assert!(samples >= 300);
}

/// Collects resolved sample keys from one request list.
fn request_keys(requests: &[SoundPlaybackRequest]) -> Vec<&str> {
    requests
        .iter()
        .map(|request| request.sample_key.as_str())
        .collect()
}

/// Loads one level 1 gameplay session at the shared test spawn point.
fn level1_session(root: &DataRoot) -> GameplaySession {
    let path = MissionPath::parse("location0/level1").expect("path");

    GameplaySession::builder()
        .root(root)
        .mission_path(&path)
        .spawn_position(WorldVector::new(1.0, 0.0, 2.0))
        .spawn_yaw(45.0)
        .build()
        .expect("session")
}

/// Loads one level4 session with synthetic corpus collision support.
fn level4_session(root: &DataRoot) -> GameplaySession {
    support::session_at(
        root,
        &MissionPath::parse("location0/level4").expect("path"),
        WorldVector::new(1.0, 0.0, 2.0),
        45.0,
    )
}

/// Finds one raw task whose container ancestry matches the requested state.
fn raw_task_with_container_state(session: &GameplaySession, enabled: bool) -> usize {
    session
        .mission()
        .world_state
        .raw_tasks
        .iter()
        .enumerate()
        .find_map(|(index, _)| {
            (session.raw_task_container_enabled(index) == enabled).then_some(index)
        })
        .expect("matching raw task")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level4_intro_cutscene_mutes_container_hidden_helicopter_sounds() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let session = level4_session(&root);
    let camera = session.camera_pose().position;
    let heli_800_raw = session
        .mission()
        .world_state
        .raw_tasks
        .iter()
        .enumerate()
        .find(|(_, task)| task.type_name == "Heli" && task.task_id == 800)
        .map(|(index, _)| index)
        .expect("level4 scripted heli task 800");
    let mut flow = MissionFlowRuntime::load(session.mission()).expect("level4 flow");
    let mut saw_cutscene = false;

    for _ in 0..4000 {
        flow.set_ambient_listener(Some(camera));
        flow.step().expect("level4 flow step");

        if flow.cutscene_active() {
            saw_cutscene = true;
            assert!(
                flow.ambient_area_sounds().is_empty(),
                "ambient helicopter flyby must not start while the main character container is hidden"
            );
            assert_eq!(
                flow.vehicle_play_sound(heli_800_raw),
                Some(false),
                "scripted heli loop must stay muted during the intro cutscene"
            );
        }
    }

    assert!(saw_cutscene, "level4 intro cutscene should run");
    assert_eq!(
        flow.vehicle_play_sound(heli_800_raw),
        Some(true),
        "scripted heli sound should resume once its containers enable"
    );
}

/// Queues one authored guard-roll animation trigger from a raw task.
fn queue_guard_roll(session: &mut GameplaySession, raw_task_index: usize) {
    session.queue_task_animation_trigger_sound(
        raw_task_index,
        1041,
        WorldVector::new(1.0, 0.0, 2.0),
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn cutscene_hidden_task_animation_triggers_queue_no_sound() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mut session = level4_session(&root);

    for _ in 0..8 {
        session
            .step(
                &igix_gameplay::player::PlayerInput::default(),
                &[],
                &igix_gameplay::player::CollisionWorld::default(),
            )
            .expect("level4 step");
    }

    assert!(session.cutscene_active(), "level4 intro cutscene");

    let hidden_raw = raw_task_with_container_state(&session, false);

    queue_guard_roll(&mut session, hidden_raw);
    assert!(
        session.drain_transient_sound_requests().is_empty(),
        "hidden task animation trigger must stay silent"
    );

    let enabled_raw = raw_task_with_container_state(&session, true);

    queue_guard_roll(&mut session, enabled_raw);

    let requests = session.drain_transient_sound_requests();

    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].sample_key.eq_ignore_ascii_case("guard_roll"),
        "{:?}",
        requests[0].sample_key
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn animation_trigger_sounds_resolve_from_qvm() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mut session = level1_session(&root);

    assert_eq!(
        session.animation_trigger_sound(1000),
        Some("glock_reload_1")
    );
    session.queue_animation_trigger_sound(1000, WorldVector::new(1.0, 2.0, 3.0));

    let transient = session.drain_transient_sound_requests();
    assert_eq!(transient.len(), 1);
    assert_eq!(transient[0].sample_key, "GLOCK_RELOAD_1");
    assert!(transient[0].mix.volume > 0.0);
    assert!(transient[0].spatial.relative_to_microphone);
    verify_sample(&session, &transient[0].sample_key, 1);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_sound_offsets_convert_raw_group_offsets_and_overwrite_root_leaves() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let session = level1_session(&root);
    let parameters = SoundPlaybackParameters::default();
    let world = WorldVector::new(5.0, 6.0, 7.0);
    let leaf_requests = session.named_sound_requests_with_parameters(
        1,
        "heli_by_01",
        world,
        false,
        false,
        &parameters,
    );

    assert_eq!(leaf_requests.len(), 1);
    assert_eq!(leaf_requests[0].spatial.position, world);
    assert_eq!(leaf_requests[0].spatial.min_distance, 0.0);
    assert_eq!(leaf_requests[0].spatial.max_distance, 1.0);

    let group_requests = session.named_sound_requests_with_parameters(
        2,
        "radardishsounds",
        WorldVector::ZERO,
        false,
        false,
        &parameters,
    );

    assert_eq!(group_requests.len(), 3);
    assert_eq!(group_requests[0].sample_key, "RADARWIND_1");
    assert_eq!(group_requests[0].spatial.max_distance, 10.0);
    assert!((group_requests[0].spatial.position.x - 29_519.0 / 4096.0).abs() < 1.0e-4);
    assert!((group_requests[0].spatial.position.y - 1_523.862_4 / 4096.0).abs() < 1.0e-4);
    assert!((group_requests[0].spatial.position.z - 479.049_68 / 4096.0).abs() < 1.0e-4);
    assert!((group_requests[1].spatial.position.x + 29_180.17 / 4096.0).abs() < 1.0e-4);
    assert!((group_requests[1].spatial.position.y - 739.286_44 / 4096.0).abs() < 1.0e-4);
    assert!((group_requests[1].spatial.position.z - 610.207_8 / 4096.0).abs() < 1.0e-4);
    assert_eq!(group_requests[2].sample_key, "RADARENGINE_1");
    assert_eq!(group_requests[2].spatial.max_distance, 20.0);
    assert!(group_requests[2].spatial.position.x.abs() < 1.0e-4);
    assert!((group_requests[2].spatial.position.y + 9_266.534 / 4096.0).abs() < 1.0e-4);
    assert!(group_requests[2].spatial.position.z.abs() < 1.0e-4);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn vehicle_sound_graphs_consume_qvm_parameter_tables() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let session = level1_session(&root);
    let mut active = SoundPlaybackParameters::from_floats(&[0.8, 1.0, 0.5]);
    active.set_float(2, 0.5);

    let requests = session.named_sound_requests_with_parameters(
        900,
        "truck_sounds",
        WorldVector::ZERO,
        false,
        false,
        &active,
    );
    let keys = request_keys(&requests);
    assert!(keys.contains(&"TRUCK_ENGINE"));
    assert!(keys.contains(&"TRUCK_IDLE"));
    assert!(keys.contains(&"TRUCK_START"));
    assert!(!keys.contains(&"TRUCK_STOP"));

    let engine = requests
        .iter()
        .find(|request| request.sample_key == "TRUCK_ENGINE")
        .expect("engine graph leaf");
    assert!(engine.mix.volume > 0.0 && engine.mix.volume < 0.7);
    assert!(engine.mix.pitch > 1.0);

    for request in &requests {
        verify_sample(&session, &request.sample_key, 1);
    }

    let inactive = SoundPlaybackParameters::from_floats(&[0.0, 0.0, 0.0]);
    let requests = session.named_sound_requests_with_parameters(
        901,
        "truck_sounds",
        WorldVector::ZERO,
        false,
        false,
        &inactive,
    );
    let keys = request_keys(&requests);
    assert!(keys.contains(&"TRUCK_STOP"));
    assert!(!keys.contains(&"TRUCK_START"));
}
