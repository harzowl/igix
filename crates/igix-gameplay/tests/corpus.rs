//! Opt-in retail corpus counts for gameplay definitions and mission tasks.

use std::collections::BTreeSet;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::definitions::GameplayDefinitions;
use igix_gameplay::flow::MissionFlowRuntime;
use igix_gameplay::mission::{GameplayFieldValue, GameplayTaskFamily, MissionGameplayData};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::AiScriptEventType;
use igix_gameplay::{ActivePlayerProfile, GameplaySession};
use igix_test_support::{CorpusFiles, corpus_root};

mod support;

use support::scripts::{
    verify_common_ai_files, verify_config_and_task_scripts, verify_definition_scripts,
    verify_mission_scripts,
};
use support::{script_flag, script_integer};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_active_profile_loads_selected_locale_and_remaps() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let active = ActivePlayerProfile::load(&root).expect("active profile");

    assert_eq!(active.name(), "Joe");
    assert_eq!(active.profile.player_core.language, "ENGLISH");
    assert_eq!(
        active.source_path.as_deref(),
        Some("language/english/config.qvm")
    );
    assert_eq!(active.profile.player_core.remaps.len(), 27);
    assert!(active.country_usa());
    assert!(!active.content_control_locked());
}

/// Asserts the engine-named jump cue resolves the authored QVM sound leaf.
fn assert_jump_sound_definition(definitions: &GameplayDefinitions) {
    assert!(definitions.sounds.find("jump_1").is_some());

    let specs = definitions.sounds.playback_specs("jump_1");

    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0].base.sample_key, "JUMP_1");
    assert_eq!(specs[0].base.volume, 1.0);
    assert!(!specs[0].looping);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn common_gameplay_definitions_match_measured_counts_and_overrides() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = GameplayDefinitions::load(&root).expect("load definitions");

    assert_eq!(definitions.weapon_seeds.len(), 24);
    assert_eq!(definitions.weapons.len(), 24);
    assert_eq!(definitions.ammo.len(), 14);
    assert_eq!(definitions.player.weapon_cycle.len(), 18);
    assert_eq!(
        definitions
            .player
            .categories
            .iter()
            .map(|group| group.weapon_ids.len())
            .collect::<Vec<_>>(),
        vec![1, 3, 3, 3, 2, 1, 3, 1, 1]
    );
    assert_eq!(definitions.player.ammo_limits.len(), 5);
    assert_eq!(definitions.materials.len(), 24);
    assert_eq!(definitions.sounds.count_kind("sound"), 361);
    assert_eq!(definitions.sounds.count_kind("graph"), 10);
    assert_eq!(definitions.sounds.count_kind("trigger_once"), 7);
    assert_jump_sound_definition(&definitions);
    assert_grenade_physics(&definitions);

    let glock = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock");
    let seed = definitions
        .weapon_seeds
        .iter()
        .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock seed");

    assert_eq!(seed.identity.damage_factor, 0.25);
    assert_eq!(glock.identity.damage_factor, 0.2);
    assert!(glock.scripting.config_script.is_some());
    assert_eq!(
        definitions
            .weapons
            .iter()
            .map(|weapon| weapon.presentation.extras.len())
            .sum::<usize>(),
        23
    );
}

/// Checks loaded physics-object count and authored grenade tuning values.
fn assert_grenade_physics(definitions: &igix_gameplay::definitions::GameplayDefinitions) {
    assert_eq!(definitions.physics_objects.len(), 37);

    let grenade = definitions
        .physics_objects
        .iter()
        .find(|object| object.spec.model == "135_01_1")
        .expect("grenade physics definition");

    assert_eq!(
        (
            grenade.spec.primary_tuning,
            grenade.spec.secondary_tuning,
            grenade.spec.tertiary_tuning,
            grenade.spec.quaternary_tuning,
            grenade.spec.penultimate_tuning,
            grenade.spec.final_tuning,
        ),
        (0.3, 0.1, 0.1, 0.15, 3.0, 0.016)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn player_locomotion_uses_retail_root_motion_in_all_directions() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = GameplayDefinitions::load(&root).expect("load definitions");
    let scale = f64::from(definitions.player.general.movement_scale);
    let run = &definitions.locomotion.run;
    let walk = &definitions.locomotion.walk;
    let crouch = &definitions.locomotion.crouch;

    assert!((run.forward.forward * scale - 5.875_3).abs() < 0.01);
    assert!(run.forward.right.abs() < 0.001);
    assert!((run.backward.forward * scale + 4.799_8).abs() < 0.01);
    assert!((run.right.right * scale - 4.805_5).abs() < 0.01);
    assert!((run.left.right * scale + 4.805_5).abs() < 0.01);
    assert!((run.forward_right.forward * scale - 3.394).abs() < 0.01);
    assert!((run.forward_right.right * scale - 3.394).abs() < 0.01);
    assert!((run.forward_left.right * scale + 3.394).abs() < 0.01);
    assert!((run.backward_right.forward * scale + 3.394).abs() < 0.01);
    assert!((run.backward_left.right * scale + 3.394).abs() < 0.01);
    assert!((walk.forward.forward * scale - 2.177_1).abs() < 0.01);
    assert!((walk.right.right * scale - 1.756_1).abs() < 0.01);
    assert!((crouch.forward.forward * scale - 2.788).abs() < 0.01);
    assert!((crouch.forward_right.forward * scale - 1.971_4).abs() < 0.01);
    assert!((crouch.right.right * scale - 2.788).abs() < 0.01);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_mission_gameplay_projection_preserves_all_tasks() {
    let data = support::corpus_mission("location0/level1");
    let projected = MissionGameplayData::project(&data).expect("project gameplay");

    assert_eq!(projected.tasks.len(), data.world_state.raw_tasks.len());
    assert!(projected.tasks_in(GameplayTaskFamily::Trigger).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Pickup).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Effect).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Ai).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Patrol).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Vehicle).count() > 0);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_gameplay_session_builds_and_steps() {
    let mut gameplay =
        support::corpus_session("location0/level1", WorldVector::horizontal(1.0, 2.0), 45.0);

    assert_eq!(gameplay.tick(), 0);

    let _ = gameplay
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("first session step");
    let result = gameplay
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("step session");

    assert_eq!(gameplay.tick(), 2);
    assert_eq!(result.flow.tick, 2);
    assert!(gameplay.cutscene_active());

    let pose = gameplay
        .cutscene_camera_pose()
        .expect("active retail cutscene pose");
    assert!(pose.time_of_day.is_finite());
    assert!((0.0..=24.0).contains(&pose.time_of_day));
    assert_eq!(gameplay.ai_mission_script_count(), 37);
    assert_eq!(gameplay.ai_common_script_count(), 11);
    assert_eq!(gameplay.ai_script_count(), 29);
    assert!(
        gameplay
            .ai_script_settings(0)
            .expect("first agent settings")
            .view
            .view_length
            > 0.0
    );
    gameplay.retry();
    assert_eq!(gameplay.tick(), 0);
}

/// Dispatches every AI event type to every scripted agent, returning action count.
fn dispatch_all_agent_events(
    gameplay: &mut GameplaySession,
    events: &[AiScriptEventType],
) -> usize {
    let mut total_actions = 0_usize;

    for agent_index in 0..gameplay.ai_script_count() {
        for event_type in events {
            let actions = gameplay
                .dispatch_ai_event(agent_index, *event_type, WorldVector::horizontal(3.0, 4.0))
                .expect("dispatch AI script event");

            total_actions += actions.len();
        }
    }

    total_actions
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_ai_scripts_dispatch_every_event_type() {
    let mut gameplay =
        support::corpus_session("location0/level1", WorldVector::horizontal(1.0, 2.0), 45.0);
    let total_actions = dispatch_all_agent_events(&mut gameplay, &all_ai_events());

    assert!(total_actions > 0, "retail AI scripts must queue actions");
}

fn all_ai_events() -> [AiScriptEventType; 24] {
    [
        AiScriptEventType::Create,
        AiScriptEventType::Delete,
        AiScriptEventType::Dead,
        AiScriptEventType::Animation,
        AiScriptEventType::Idle,
        AiScriptEventType::Alert,
        AiScriptEventType::AlertResponse,
        AiScriptEventType::Combat,
        AiScriptEventType::AlarmOn,
        AiScriptEventType::AlarmOff,
        AiScriptEventType::Walk,
        AiScriptEventType::GroundImpact,
        AiScriptEventType::Door,
        AiScriptEventType::Fence,
        AiScriptEventType::Ladder,
        AiScriptEventType::TakingDamage,
        AiScriptEventType::Gunshot,
        AiScriptEventType::GrenadeThrown,
        AiScriptEventType::GrenadeLand,
        AiScriptEventType::Flashbang,
        AiScriptEventType::GunshotMiss,
        AiScriptEventType::Explosion,
        AiScriptEventType::EnemyDetection,
        AiScriptEventType::FriendlyDetection,
    ]
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_location_missions_load_and_dispatch_ai_events() {
    let data_root = DataRoot::open(corpus_root()).expect("open corpus root");
    let events = all_ai_events();
    let mut total_actions = 0_usize;

    for level in 1..=14 {
        let mission_path = MissionPath::parse(&format!("location0/level{level}")).expect("path");
        let mut gameplay = support::session_at(
            &data_root,
            &mission_path,
            WorldVector::horizontal(1.0, 2.0),
            45.0,
        );

        gameplay
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("step mission");

        total_actions += dispatch_all_agent_events(&mut gameplay, &events);
    }

    assert!(total_actions > 0, "all missions must queue AI actions");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn every_shipped_qvm_script_resolves_native_calls() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let inventory = CorpusFiles::with_extension("qvm");
    let mut paths: Vec<String> = inventory
        .files()
        .iter()
        .map(|path| inventory.relative(path))
        .collect();

    paths.sort();

    let mut handled = BTreeSet::new();

    verify_definition_scripts(&root, &paths, &mut handled);
    verify_config_and_task_scripts(&root, &paths, &mut handled);
    verify_common_ai_files(&root, &paths, &mut handled);
    verify_mission_scripts(&root, &paths, &mut handled);

    let unhandled: Vec<&String> = paths
        .iter()
        .filter(|path| !handled.contains(*path))
        .collect();

    assert!(unhandled.is_empty(), "unhandled scripts: {unhandled:?}");
    assert_eq!(handled.len(), paths.len());
    assert!(paths.len() > 900);
}

/// Reads the authored hack duration of `Terminal_501` as 30 Hz ticks.
fn level1_terminal_hack_steps(level1: &igix_mission::MissionData) -> usize {
    let projected = MissionGameplayData::project(level1).expect("level1 projection");
    let hack_seconds = projected
        .tasks
        .iter()
        .find(|task| task.type_name == "Terminal" && task.header.task_id == 501)
        .and_then(|task| task.field("Hack Time (s)"))
        .and_then(|field| match field.value {
            GameplayFieldValue::Float { value } => Some(value),
            _ => None,
        })
        .expect("Terminal_501 Hack Time (s)");

    (hack_seconds * 30.0).round() as usize
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_missions_update_object_task_state() {
    let level1 = support::corpus_mission("location0/level1");
    let expected_steps = level1_terminal_hack_steps(&level1);
    let mut runtime = MissionFlowRuntime::load(&level1).expect("level1 flow");

    assert!(!script_flag(&runtime, "Switch_94.isOn"));
    runtime.step().expect("level1 step");
    assert!(script_flag(&runtime, "Switch_94.isOn"));
    assert!(script_flag(&runtime, "Terminal_501.isOn"));
    assert!(script_flag(&runtime, "SCameraControl_90.isOn"));
    runtime
        .apply_interaction(501, "use")
        .expect("hack terminal 501");
    assert!(!script_flag(&runtime, "Terminal_501.isHacked"));

    let mut steps = 0usize;

    while !script_flag(&runtime, "Terminal_501.isHacked") {
        runtime.step().expect("hack duration step");
        steps += 1;
        assert!(steps < 1000, "terminal hack never completed");
    }

    assert_eq!(steps, expected_steps);
    assert!(script_flag(&runtime, "Terminal_501.isHackedThisTick"));
    runtime.step().expect("level1 timer step");
    assert!(script_flag(&runtime, "LevelTimer_95.isRun"));

    for _ in 0..3 {
        runtime.step().expect("level1 timer run");
    }

    assert!(script_flag(&runtime, "Terminal_501.isHacked"));
    assert!(!script_flag(&runtime, "Terminal_501.isHackedThisTick"));
    assert_eq!(script_integer(&runtime, "LevelTimer_95.nTick"), 2);

    let level11 = support::corpus_mission("location0/level11");
    let mut runtime = MissionFlowRuntime::load(&level11).expect("level11 flow");

    runtime.step().expect("level11 step");
    assert!(script_flag(&runtime, "Generator_100.isOn"));
}

/// Reads projected `Real32` field values for one task type and field name.
fn projected_float_fields(
    data: &igix_mission::MissionData,
    task_type: &str,
    field_name: &str,
) -> Vec<f32> {
    MissionGameplayData::project(data)
        .expect("project gameplay")
        .tasks
        .into_iter()
        .filter(|task| task.type_name == task_type)
        .filter_map(|task| task.field(field_name).map(|field| field.value.clone()))
        .filter_map(|value| match value {
            GameplayFieldValue::Float { value } => Some(value),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_cutscene_loads_time_of_day_defaults_and_negative_camera_overrides() {
    let data = support::corpus_mission("location0/level1");
    let defaults = projected_float_fields(&data, "CutScene", "Time of day");
    let cameras = projected_float_fields(&data, "EditCamera", "Time of day (-1 means use default)");

    assert!(!defaults.is_empty());
    assert!(defaults.iter().all(|value| *value == 0.0));
    assert!(!cameras.is_empty());
    assert!(cameras.iter().all(|value| *value == -1.0));
}
