//! Opt-in retail corpus checks for native elevator, camera and guard behavior.

use igix_gameplay::GameplaySession;
use igix_gameplay::flow::{MissionFlowRuntime, MissionObjectEvent};
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};

mod support;

use support::{script_flag, script_integer};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_elevator_moves_along_authored_spline() {
    let mission = support::corpus_mission("location0/level12");
    let mut elevator = MissionFlowRuntime::load(&mission).expect("level12 flow");
    let initial = elevator.elevator_pose(1667).expect("elevator 1667");

    elevator.step().expect("elevator start");

    let moving = elevator.elevator_pose(1667).expect("moving pose");

    assert!(moving.moving);
    assert_eq!(moving.target_floor, 1);
    assert!(moving.track_position > initial.track_position);
    assert_ne!(moving.position, initial.position);
}

/// Loads one fresh level1 mission flow runtime.
fn level1_flow() -> MissionFlowRuntime {
    let mission = support::corpus_mission("location0/level1");

    MissionFlowRuntime::load(&mission).expect("level1 flow")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_scamera_detects_observer_inside_cone() {
    let mut cameras = level1_flow();

    cameras.step().expect("camera enable step");

    for _ in 0..90 {
        let pose = cameras
            .scamera_poses()
            .into_iter()
            .find(|pose| pose.task_id == 1301)
            .expect("camera 1301");
        let forward = WorldVector::horizontal(
            f64::from(pose.yaw_radians.cos()),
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
    let static_variants = mission
        .model_state
        .static_models
        .iter()
        .filter(|record| !record.variant_models.is_empty())
        .count();
    let expected = mission.static_state.switches.len()
        + mission.static_state.terminals.len()
        + mission.effect_state.explode_objects.len()
        + mission.effect_state.security_cameras.len()
        + static_variants;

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
    let before: Vec<_> = (0..mission.model_state.human_ai.len())
        .filter_map(|index| session.ai_agent(index).map(|agent| agent.position))
        .collect();

    for _ in 0..30 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("level1 step");
    }

    let moved = (0..mission.model_state.human_ai.len()).any(|index| {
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
    let mission = support::corpus_mission("location0/level1");
    let mut session = support::corpus_session("location0/level1", WorldVector::ZERO, 0.0);
    let navigation = session.navigation();

    assert_eq!(
        navigation.graph_count(),
        mission.summary_state.ai_graph_tasks.len()
    );
    assert!(navigation.node_count() > 0);

    let start = navigation
        .node_position(7, 1)
        .expect("graph 7 node 1 position");
    let route = navigation
        .route_to_node(7, start, 8)
        .expect("graph 7 route to node 8");

    assert_eq!(route.last().map(|waypoint| waypoint.node_id), Some(8));
    assert!(
        session.ai_agent(0).is_some_and(|agent| {
            agent.core.graph_id == mission.model_state.human_ai[0].graph_id
        })
    );
    assert_object_models(&session, &mission);
    assert_patrol_agents_move(&mut session, &mission);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_patrol_commands_decode_into_navigation_paths() {
    let mission = support::corpus_mission("location0/level1");
    let navigation = igix_gameplay::systems::NavigationGraph::from_mission(&mission);
    let mut commands = 0_usize;
    let mut moves = 0_usize;
    let mut animations = 0_usize;

    for path in &mission.model_state.patrol_paths {
        let Some(steps) = navigation.patrol_path(path.header.task_id) else {
            continue;
        };

        commands += steps.len();
        moves += steps
            .iter()
            .filter(|step| {
                matches!(
                    step.command,
                    igix_gameplay::systems::NavigationPatrolCommand::Move { .. }
                )
            })
            .count();
        animations += steps
            .iter()
            .filter(|step| {
                matches!(
                    step.command,
                    igix_gameplay::systems::NavigationPatrolCommand::Animation { .. }
                )
            })
            .count();
    }

    assert!(commands > 0);
    assert!(moves > 0);
    assert!(animations > 0);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_guard_generators_spawn_and_reset_agents() {
    let mission = support::corpus_mission("location0/level4");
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
        support::corpus_session("location0/level4", WorldVector::horizontal(1.0, 2.0), 45.0);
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
    support::corpus_session("location0/level1", WorldVector::ZERO, 0.0)
}

/// Asserts every human AI agent has a combat config and the expected armed count.
fn assert_ai_weapon_assignments(session: &GameplaySession) {
    let agents = session.mission().model_state.human_ai.len();
    let configured = (0..agents)
        .filter(|index| {
            session
                .ai_agent(*index)
                .is_some_and(|agent| agent.combat.weapon_state.config.is_some())
        })
        .count();
    let weaponized = (0..agents)
        .filter(|index| {
            session
                .ai_agent(*index)
                .is_some_and(|agent| agent.combat.weapon_state.weapon_id.is_some())
        })
        .count();

    assert_eq!(configured, agents);
    assert_eq!(weaponized, 26);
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

    assert!((patrol.combat.ai_combat_core.damage_scale - 0.5).abs() < 1.0e-6);
    assert_eq!(
        patrol
            .combat
            .ai_combat_firing
            .firing_max_rounds_per_sequence,
        30
    );
    assert_eq!(session.mission().model_state.guns.len(), 45);

    assert_ai_weapon_assignments(&session);

    let grenade = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_GRENADE")
        .expect("grenade weapon definition");

    let extra_names: Vec<&str> = grenade
        .presentation
        .extras
        .iter()
        .map(|extra| extra.name())
        .collect();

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
fn retail_level1_objectives_use_declared_resource_labels() {
    let flow = level1_flow();
    let objectives = flow.hud().objectives;

    assert_eq!(objectives.len(), 1);
    assert_eq!(objectives[0].label, "M1_OBJ1");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level9_conditional_containers_gate_alternate_cutscene_poses() {
    let mission = support::corpus_mission("location0/level9");
    let alternate_raw: Vec<usize> = mission
        .model_state
        .static_models
        .iter()
        .filter(|record| record.rig.is_some() && record.model.eq_ignore_ascii_case("015_01_1"))
        .map(|record| record.header.raw_task_index)
        .collect();
    assert_eq!(alternate_raw.len(), 2);

    let mut flow = MissionFlowRuntime::load(&mission).expect("level9 flow");

    flow.step().expect("intro start");

    let before = flow.container_hidden_raw_tasks();
    let hidden_before: Vec<usize> = before
        .iter()
        .copied()
        .filter(|raw| alternate_raw.contains(raw))
        .collect();
    assert_eq!(hidden_before.len(), 1);

    flow.advance(46.0).expect("advance intro");
    flow.step().expect("container flip");

    let after = flow.container_hidden_raw_tasks();
    let hidden_after: Vec<usize> = after
        .iter()
        .copied()
        .filter(|raw| alternate_raw.contains(raw))
        .collect();
    assert_eq!(hidden_after.len(), 1);
    assert_ne!(hidden_before, hidden_after);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_computer_highlights_and_input_state_load_from_level9() {
    let mission = support::corpus_mission("location0/level9");
    let mut flow = MissionFlowRuntime::load(&mission).expect("level9 flow");

    flow.step().expect("level9 step");

    let highlights = flow.computer_highlights();
    let terminal = highlights
        .iter()
        .find(|highlight| highlight.target_task_ids == vec![94])
        .expect("terminal computer highlight");

    assert!(terminal.active);
    assert_eq!(terminal.click_sprite, "COMPUTER:h_1.spr");
    assert_eq!(terminal.marker_mesh, "MARKER_NONE");
    assert_eq!(terminal.marker_color, "MARKER_COLOR_NONE");
    assert_eq!(flow.map_computer_task(), Some(1));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_ambient_areas_schedule_sounds_for_listener() {
    let mission = support::corpus_mission("location0/level9");
    let mut flow = MissionFlowRuntime::load(&mission).expect("level9 flow");

    flow.set_ambient_listener(Some(WorldVector::ZERO));
    flow.step().expect("initial task evaluation");
    flow.step().expect("intro start");
    assert!(flow.cutscene_active());
    assert!(
        flow.ambient_area_sounds().is_empty(),
        "cutscene-hidden ambient areas must stay silent"
    );

    for _ in 0..1000 {
        if !flow.cutscene_active() {
            break;
        }

        flow.advance(1.0).expect("advance intro cutscene");
    }

    assert!(
        !flow.cutscene_active(),
        "level9 intro cutscene should finish"
    );

    for _ in 0..21 {
        flow.step().expect("ambient step");
    }

    let sounds = flow.ambient_area_sounds();

    assert!(!sounds.is_empty());
    assert!(sounds.iter().all(|sound| sound.volume > 0.0));
}
