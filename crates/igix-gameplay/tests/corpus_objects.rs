//! Opt-in retail corpus checks for native elevator, camera and guard behavior.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::{MissionFlowRuntime, MissionObjectEvent};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_mission::load_mission;
use igix_test_support::corpus_root;

mod support;

use support::{script_flag, script_integer};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_elevator_moves_along_authored_spline() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission = load_mission(
        &root,
        &MissionPath::parse("location0/level12").expect("mission path"),
    )
    .expect("load level12");
    let mut elevator = MissionFlowRuntime::load(&mission).expect("level12 flow");
    let initial = elevator.elevator_pose(1667).expect("elevator 1667");

    elevator.step().expect("elevator start");

    let moving = elevator.elevator_pose(1667).expect("moving pose");

    assert!(moving.moving);
    assert_eq!(moving.target_floor, 1);
    assert!(moving.track_position > initial.track_position);
    assert_ne!(moving.position, initial.position);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_scamera_detects_observer_inside_cone() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission = load_mission(
        &root,
        &MissionPath::parse("location0/level1").expect("mission path"),
    )
    .expect("load level1");
    let mut cameras = MissionFlowRuntime::load(&mission).expect("level1 flow");

    cameras.step().expect("camera enable step");

    for _ in 0..90 {
        let pose = cameras
            .scamera_poses()
            .into_iter()
            .find(|pose| pose.task_id == 1301)
            .expect("camera 1301");
        let forward = WorldVector::new(
            f64::from(pose.yaw_radians.cos()),
            0.0,
            f64::from(-pose.yaw_radians.sin()),
        );

        cameras.set_scamera_observer(Some(pose.position.offset_by(forward.scale(5.0))));
        cameras
            .set_scamera_line_of_sight(1301, true)
            .expect("clear camera los");
        cameras.step().expect("camera step");
    }

    assert!(script_flag(&cameras, "SCamera_1301.isDetection"));
    assert_eq!(script_integer(&cameras, "SCamera_1301.nDetectionTime"), 0);
}

fn assert_object_models(session: &GameplaySession, mission: &igix_mission::MissionData) {
    let models = session.object_models();
    let expected = mission.switches.len() + mission.terminals.len() + mission.explode_objects.len();

    assert_eq!(models.len(), expected);
    assert!(
        models
            .iter()
            .any(|selection| selection.model.as_deref() == Some("202_01_1"))
    );
    assert!(models.iter().any(|selection| {
        selection.task_id == 1402 && selection.type_name == "Terminal" && selection.model.is_none()
    }));
}

fn assert_patrol_agents_move(session: &mut GameplaySession, mission: &igix_mission::MissionData) {
    let before: Vec<_> = (0..mission.human_ai.len())
        .filter_map(|index| session.ai_agent(index).map(|agent| agent.position))
        .collect();

    for _ in 0..30 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("level1 step");
    }

    let moved = (0..mission.human_ai.len()).any(|index| {
        session.ai_agent(index).is_some_and(|agent| {
            before.get(index).is_some_and(|position| {
                (agent.position.x - position.x).abs() > 0.01
                    || (agent.position.z - position.z).abs() > 0.01
            })
        })
    });

    assert!(moved, "authored patrol agents should move on graph routes");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_navigation_graphs_and_object_models_are_wired_in_session() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let mission = load_mission(&root, &mission_path).expect("load level1");
    let mut session =
        GameplaySession::load(&root, &mission_path, WorldVector::new(0.0, 0.0, 0.0), 0.0)
            .expect("level1 session");
    let navigation = session.navigation();

    assert_eq!(navigation.graph_count(), mission.ai_graph_tasks.len());
    assert!(navigation.node_count() > 0);

    let start = navigation
        .node_position(7, 1)
        .expect("graph 7 node 1 position");
    let route = navigation
        .route_to_node(7, start, 8)
        .expect("graph 7 route to node 8");

    assert_eq!(route.last().map(|waypoint| waypoint.node_id), Some(8));
    assert!(
        session
            .ai_agent(0)
            .is_some_and(|agent| agent.graph_id == mission.human_ai[0].graph_id)
    );
    assert_object_models(&session, &mission);
    assert_patrol_agents_move(&mut session, &mission);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_guard_generators_spawn_and_reset_agents() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level4").expect("mission path");
    let mission = load_mission(&root, &mission_path).expect("load level4");
    let mut generators = MissionFlowRuntime::load(&mission).expect("level4 flow");

    generators.step().expect("generator step");

    let spawned = generators
        .drain_object_events()
        .into_iter()
        .filter(|event| matches!(event, MissionObjectEvent::GuardSpawned { .. }))
        .count();

    assert_eq!(spawned, 4);
    assert_eq!(script_integer(&generators, "GuardGenerator_600.nSpawns"), 1);

    let mut session =
        GameplaySession::load(&root, &mission_path, WorldVector::new(1.0, 0.0, 2.0), 45.0)
            .expect("level4 session");
    let initially_living = session.living_ai();

    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("level4 step");
    assert_eq!(session.living_ai(), initially_living + 4);
    session.retry();
    assert_eq!(session.living_ai(), initially_living);
}

/// Loads one fresh retail level1 gameplay session at the mission spawn.
fn level1_session() -> GameplaySession {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");

    GameplaySession::load(&root, &mission_path, WorldVector::new(0.0, 0.0, 0.0), 0.0)
        .expect("level1 session")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_ai_profiles_and_soldier_guns_wire_into_session() {
    let session = level1_session();
    let profiles = &session.definitions().ai_configs.profiles;

    assert_eq!(profiles.len(), 87);

    let patrol = session
        .definitions()
        .ai_configs
        .profile("AITYPE_PATROL_AK", "GD_2")
        .expect("patrol AK GD_2 profile");

    assert!((patrol.damage_scale - 0.5).abs() < 1.0e-6);
    assert_eq!(patrol.firing_max_rounds_per_sequence, 30);
    assert_eq!(session.mission().guns.len(), 45);

    let agents = session.mission().human_ai.len();
    let configured = (0..agents)
        .filter(|index| {
            session
                .ai_agent(*index)
                .is_some_and(|agent| agent.combat.config.is_some())
        })
        .count();
    let weaponized = (0..agents)
        .filter(|index| {
            session
                .ai_agent(*index)
                .is_some_and(|agent| agent.combat.weapon_id.is_some())
        })
        .count();

    assert_eq!(configured, agents);
    assert_eq!(weaponized, 26);

    let grenade = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == "WEAPON_ID_GRENADE")
        .expect("grenade weapon definition");

    let extra_names: Vec<&str> = grenade.extras.iter().map(|extra| extra.name()).collect();

    assert!(extra_names.contains(&"Grenade - Explosion radius (meters)"));
    assert!(extra_names.contains(&"Grenade - Explosion damage factor"));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_ai_gunfire_applies_config_scaled_player_damage() {
    let mut session = level1_session();
    let initial = session.health();

    for _ in 0..5 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("level1 step");
    }

    assert!(session.health() < initial);
    assert!(session.health() > 0.0);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_fires_from_loaded_definition_cycle() {
    let mut session = level1_session();
    let runtime = session.player_weapon().expect("player weapon runtime");
    let weapon_id = runtime.weapon_id;
    let magazine = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
        .expect("cycle weapon definition")
        .rounds_per_clip;

    assert!(
        session
            .definitions()
            .player
            .weapon_cycle
            .contains(&weapon_id)
    );
    assert_eq!(runtime.clip, magazine);
    assert!(!session.player_inventory().limits.is_empty());

    let input = PlayerInput {
        fire: true,
        ..PlayerInput::default()
    };

    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("level1 fire step");

    let runtime = session.player_weapon().expect("player weapon runtime");

    assert_eq!(runtime.clip, magazine - 1);
    assert_eq!(runtime.shots_fired, 1);
    assert!(session.effect_descriptors().iter().any(|descriptor| {
        matches!(
            descriptor,
            igix_gameplay::systems::EffectDescriptor::Tracer { .. }
        )
    }));
}

/// Reads capacity, reload ticks, ammo id and reserve count for one weapon.
fn reload_metadata(session: &GameplaySession, weapon_id: i32) -> (i32, usize, i32, i32) {
    let definitions = session.definitions();
    let weapon = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
        .expect("active weapon definition");
    let ammo = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.calibre_id)
        .expect("active weapon ammo");
    let ticks = (f64::from(weapon.reload_time.max(0.0)) * 30.0)
        .ceil()
        .max(1.0) as usize;
    let reserve = session
        .player_inventory()
        .ammo
        .get(&ammo.ammo_id)
        .copied()
        .unwrap_or(0);

    (weapon.rounds_per_clip.max(0), ticks, ammo.ammo_id, reserve)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_reloads_from_authored_time_and_reserve() {
    let mut session = level1_session();
    let weapon_id = session
        .player_weapon()
        .expect("player weapon runtime")
        .weapon_id;
    let (capacity, reload_ticks, ammo_id, reserve_before) = reload_metadata(&session, weapon_id);

    assert!(capacity > 1);
    assert!(reserve_before > 0);

    session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("fire before reload");
    session
        .step(
            &PlayerInput {
                reload: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("start reload");

    assert!(session.player_weapon().expect("weapon").reloading);

    for _ in 0..reload_ticks {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("reload step");
    }

    let runtime = session.player_weapon().expect("weapon");

    assert!(!runtime.reloading);
    assert_eq!(runtime.clip, capacity);
    assert_eq!(
        session
            .player_inventory()
            .ammo
            .get(&ammo_id)
            .copied()
            .unwrap_or(0),
        reserve_before - 1
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_switch_cycles_loaded_definitions() {
    let mut session = level1_session();
    let weapon_id = session.player_weapon().expect("weapon").weapon_id;
    let expected = {
        let definitions = session.definitions();
        let cycle = &definitions.player.weapon_cycle;
        let start = cycle
            .iter()
            .position(|id| *id == weapon_id)
            .expect("active weapon in cycle");
        let next_id = cycle[(start + 1) % cycle.len()];
        let weapon = definitions
            .weapons
            .iter()
            .find(|weapon| weapon.weapon_id == next_id)
            .expect("next cycle weapon definition");

        (next_id, weapon.rounds_per_clip.max(0))
    };

    assert_ne!(expected.0, weapon_id);

    session
        .step(
            &PlayerInput {
                next_weapon: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("switch step");

    let runtime = session.player_weapon().expect("weapon");

    assert_eq!(runtime.weapon_id, expected.0);
    assert_eq!(runtime.clip, expected.1);
}
