//! Opt-in retail corpus counts for gameplay definitions and mission tasks.

use std::collections::BTreeSet;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::{
    AnimTriggerDefinition, GameplayDefinitions, MovieSubtitleCatalog, PhysicsObjectDefinition,
    load_mission_sound_definitions, load_player_profiles,
};
use igix_gameplay::flow::MissionFlowRuntime;
use igix_gameplay::mission::{GameplayTaskFamily, MissionGameplayData};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::{
    AiScriptEventType, verify_ai_script_file, verify_ai_scripts_with_globals,
    verify_common_ai_scripts,
};
use igix_mission::{MagicObjectDefinition, MissionData, ScriptTaskCatalog};
use igix_test_support::{CorpusFiles, corpus_root};

mod support;

use support::{script_flag, script_integer};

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
    assert_grenade_physics(&definitions);

    let glock = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock");
    let seed = definitions
        .weapon_seeds
        .iter()
        .find(|weapon| weapon.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock seed");

    assert_eq!(seed.damage_factor, 0.25);
    assert_eq!(glock.damage_factor, 0.2);
    assert!(glock.config_script.is_some());
    assert_eq!(
        definitions
            .weapons
            .iter()
            .map(|weapon| weapon.extras.len())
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
        .find(|object| object.model == "135_01_1")
        .expect("grenade physics definition");

    assert_eq!(
        (
            grenade.primary_tuning,
            grenade.secondary_tuning,
            grenade.tertiary_tuning,
            grenade.quaternary_tuning,
            grenade.penultimate_tuning,
            grenade.final_tuning,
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
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission = MissionPath::parse("location0/level1").expect("mission path");
    let data = MissionData::load(&root, &mission).expect("load mission");
    let projected = MissionGameplayData::project(&data).expect("project gameplay");

    assert_eq!(projected.tasks.len(), data.raw_tasks.len());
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
    let data_root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let spawn_point = WorldVector::horizontal(1.0, 2.0);
    let mut gameplay =
        igix_gameplay::GameplaySession::load(&data_root, &mission_path, spawn_point, 45.0)
            .expect("load gameplay session");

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
    assert!(gameplay.cutscene_camera_pose().is_some());
    assert_eq!(gameplay.ai_mission_script_count(), 37);
    assert_eq!(gameplay.ai_common_script_count(), 9);
    assert_eq!(gameplay.ai_script_count(), 29);
    assert!(
        gameplay
            .ai_script_settings(0)
            .expect("first agent settings")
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
    let data_root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let spawn = WorldVector::horizontal(1.0, 2.0);
    let mut gameplay = GameplaySession::load(&data_root, &mission_path, spawn, 45.0)
        .expect("load gameplay session");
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
        let mut gameplay = GameplaySession::load(
            &data_root,
            &mission_path,
            WorldVector::horizontal(1.0, 2.0),
            45.0,
        )
        .unwrap_or_else(|error| panic!("level{level}: {error}"));

        gameplay
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("step mission");

        total_actions += dispatch_all_agent_events(&mut gameplay, &events);
    }

    assert!(total_actions > 0, "all missions must queue AI actions");
}

fn definition_script_path(path: &str) -> bool {
    path == "humanplayer/humanplayer.qvm"
        || path == "material/material.qvm"
        || path == "common/sounds/sounds.qvm"
        || path == "weapons/weaponconfig.qvm"
        || (path.starts_with("weapons/") && path.ends_with("/weapon.qvm"))
        || (path.starts_with("ammo/") && path.ends_with("/ammo.qvm"))
}

fn verify_definition_scripts(root: &DataRoot, paths: &[String], handled: &mut BTreeSet<String>) {
    let definitions = GameplayDefinitions::load(root).expect("load gameplay definitions");

    assert_eq!(definitions.weapons.len(), 24);
    PhysicsObjectDefinition::load_all(root).expect("load physics object definitions");
    AnimTriggerDefinition::load_all(root).expect("load animation triggers");
    verify_common_ai_scripts(root).expect("verify common AI profiles");

    for path in paths {
        if definition_script_path(path)
            || path.starts_with("physicsobj/")
            || path == "animtrigger/animtrigger.qvm"
        {
            handled.insert(path.clone());
        }
    }
}

fn verify_config_and_task_scripts(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
) {
    for path in paths {
        if path == "config.qvm" || path.starts_with("language/") {
            let catalog = load_player_profiles(root, path).expect("load config profile");
            assert_eq!(catalog.profiles.len(), 1, "{path}");
            handled.insert(path.clone());
        } else if path.starts_with("magicobj/") {
            MagicObjectDefinition::load_script(root, path).expect("load magic object script");
            handled.insert(path.clone());
        } else if path.starts_with("menusystem/") || path == "lod.qvm" {
            ScriptTaskCatalog::load(root, path).expect("load task script");
            handled.insert(path.clone());
        } else if path.starts_with("screens/") {
            let catalog = MovieSubtitleCatalog::load(root, path).expect("load movie subtitles");
            assert!(!catalog.texts.is_empty(), "{path}");
            handled.insert(path.clone());
        }
    }
}

fn verify_common_ai_files(root: &DataRoot, paths: &[String], handled: &mut BTreeSet<String>) {
    for path in paths {
        if !path.starts_with("common/ai/") {
            continue;
        }

        if path == "common/ai/settings.qvm" {
            ScriptTaskCatalog::load(root, path).expect("load AI settings task script");
        } else {
            verify_ai_script_file(root, path).expect("verify common AI script");
        }

        handled.insert(path.clone());
    }
}

fn verify_mission_scripts(root: &DataRoot, paths: &[String], handled: &mut BTreeSet<String>) {
    for level in 1..=14 {
        let mission_rel = format!("location0/level{level}");
        let mission_path = MissionPath::parse(&mission_rel).expect("mission path");
        let mission = MissionData::load(root, &mission_path).unwrap_or_else(|error| {
            panic!("{mission_rel}: {error}");
        });
        let prefix = format!("missions/{mission_rel}/");
        let sound_path = format!("{}/sounds/sounds.qvm", mission.manifest.level_resource_path);
        let sounds = load_mission_sound_definitions(root, &mission.manifest.level_resource_path)
            .unwrap_or_else(|error| panic!("{mission_rel} sounds: {error}"));

        if paths.contains(&sound_path) {
            assert!(sounds.is_some(), "{sound_path}");
            handled.insert(sound_path);
        }

        for required in ["mission.qvm", "objects.qvm", "terrain/terrain.qvm"] {
            let path = format!("{prefix}{required}");

            assert!(paths.contains(&path), "missing mission script {path}");
            handled.insert(path);
        }

        let flow = MissionFlowRuntime::load(&mission).unwrap_or_else(|error| {
            panic!("{mission_rel} flow: {error}");
        });
        verify_ai_scripts_with_globals(root, &mission_rel, &mission, flow.globals_handle())
            .unwrap_or_else(|error| {
                panic!("{mission_rel} AI: {error}");
            });

        let ai_prefix = format!("{prefix}ai/");

        for path in paths {
            if !path.starts_with(&ai_prefix) {
                continue;
            }

            let stem = path
                .strip_prefix(&ai_prefix)
                .and_then(|rest| rest.strip_suffix(".qvm"))
                .unwrap_or(path);

            assert!(
                stem.parse::<i32>().is_ok(),
                "unexpected mission AI script path {path}"
            );
            handled.insert(path.clone());
        }
    }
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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_missions_update_object_task_state() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let level1 = MissionData::load(
        &root,
        &MissionPath::parse("location0/level1").expect("mission path"),
    )
    .expect("load level1");
    let mut runtime = MissionFlowRuntime::load(&level1).expect("level1 flow");

    assert!(!script_flag(&runtime, "Switch_94.isOn"));
    runtime.step().expect("level1 step");
    assert!(script_flag(&runtime, "Switch_94.isOn"));
    assert!(script_flag(&runtime, "Terminal_501.isOn"));
    assert!(script_flag(&runtime, "SCameraControl_90.isOn"));

    runtime
        .apply_interaction(501, "use")
        .expect("hack terminal 501");
    assert!(script_flag(&runtime, "Terminal_501.isHacked"));
    runtime.step().expect("level1 timer step");
    assert!(script_flag(&runtime, "LevelTimer_95.isRun"));

    for _ in 0..3 {
        runtime.step().expect("level1 timer run");
    }

    assert!(script_flag(&runtime, "Terminal_501.isHacked"));
    assert!(!script_flag(&runtime, "Terminal_501.isHackedThisTick"));
    assert_eq!(script_integer(&runtime, "LevelTimer_95.nTick"), 2);

    let level11 = MissionData::load(
        &root,
        &MissionPath::parse("location0/level11").expect("mission path"),
    )
    .expect("load level11");
    let mut runtime = MissionFlowRuntime::load(&level11).expect("level11 flow");

    runtime.step().expect("level11 step");
    assert!(script_flag(&runtime, "Generator_100.isOn"));
}
