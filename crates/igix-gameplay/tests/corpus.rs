//! Opt-in retail corpus counts for gameplay definitions and mission tasks.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::load_gameplay_definitions;
use igix_gameplay::mission::{GameplayTaskFamily, project_mission_gameplay};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::AiScriptEventType;
use igix_mission::load_mission;
use igix_test_support::corpus_root;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn common_gameplay_definitions_match_measured_counts_and_overrides() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = load_gameplay_definitions(&root).expect("load definitions");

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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn player_locomotion_uses_retail_root_motion_in_all_directions() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = load_gameplay_definitions(&root).expect("load definitions");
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
    let data = load_mission(&root, &mission).expect("load mission");
    let projected = project_mission_gameplay(&data).expect("project gameplay");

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
    let spawn_point = WorldVector::new(1.0, 0.0, 2.0);
    let mut gameplay =
        igix_gameplay::GameplaySession::load(&data_root, &mission_path, spawn_point, 45.0)
            .expect("load gameplay session");
    let result = gameplay
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("step session");

    assert_eq!(gameplay.tick(), 1);
    assert!(result.flow.tick >= 1);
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
                .dispatch_ai_event(agent_index, *event_type, WorldVector::new(3.0, 0.0, 4.0))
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
    let spawn = WorldVector::new(1.0, 0.0, 2.0);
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
            WorldVector::new(1.0, 0.0, 2.0),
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
