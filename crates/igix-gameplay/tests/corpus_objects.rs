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
