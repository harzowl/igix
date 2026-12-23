//! Shared helpers for opt-in gameplay corpus test binaries.

#![allow(dead_code)]

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::MissionFlowRuntime;
use igix_gameplay::player::{FenceHazard, WorldVector};
use igix_gameplay::systems::ActorCollisionBounds;
use igix_mission::MissionData;
use igix_task::Scalar;

/// Reads one required boolean runtime symbol.
pub(crate) fn script_flag(runtime: &MissionFlowRuntime, name: &str) -> bool {
    let Some(Scalar::Bool { value }) = runtime.symbol(name) else {
        panic!("{name}: bool expected");
    };

    value
}

/// Reads one required integer runtime symbol.
pub(crate) fn script_integer(runtime: &MissionFlowRuntime, name: &str) -> i64 {
    let Some(Scalar::Int { value }) = runtime.symbol(name) else {
        panic!("{name}: integer expected");
    };

    value
}

pub mod player;
pub mod scripts;

/// Loads one mission from a retail data root with the builder API.
pub(crate) fn load_mission(
    root: &DataRoot,
    mission_path: &MissionPath,
) -> Result<MissionData, igix_mission::MissionError> {
    MissionData::builder()
        .mission(mission_path)
        .root(root)
        .build()
}

/// Loads one retail corpus mission by level directory.
pub(crate) fn corpus_mission(level: &str) -> MissionData {
    let root = DataRoot::open(igix_test_support::corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse(level).expect("mission path");

    load_mission(&root, &mission_path).expect("load mission")
}

/// Opens one retail corpus gameplay session at a custom spawn point.
pub(crate) fn session_at(
    root: &DataRoot,
    mission_path: &MissionPath,
    spawn_position: WorldVector,
    spawn_yaw: f64,
) -> GameplaySession {
    let mut session = GameplaySession::builder()
        .spawn_yaw(spawn_yaw)
        .spawn_position(spawn_position)
        .mission_path(mission_path)
        .root(root)
        .build()
        .expect("level session");

    install_remote_fence_hazards(&mut session);
    install_test_weapon_model_points(&mut session);
    install_test_actor_collision_bounds(&mut session);

    session
}

/// Installs synthetic loaded character bounds for every corpus rigged model.
fn install_test_actor_collision_bounds(session: &mut GameplaySession) {
    let task_indices: Vec<usize> = session
        .mission()
        .model_state
        .static_models
        .iter()
        .filter(|record| record.rig.is_some())
        .map(|record| record.header.raw_task_index)
        .collect();

    let bounds = task_indices
        .into_iter()
        .map(|task_index| {
            (
                task_index,
                ActorCollisionBounds {
                    center_offset: WorldVector::vertical(1.0),
                    radius: 0.6,
                },
            )
        })
        .collect();

    session.set_actor_collision_bounds(bounds);
}

/// Installs a synthetic loaded gun-model point 3 for every corpus weapon.
fn install_test_weapon_model_points(session: &mut GameplaySession) {
    let mut points = std::collections::BTreeMap::new();

    for weapon in &session.definitions().weapons {
        points.insert(weapon.identity.weapon_id, WorldVector::new(0.2, -0.15, 0.5));
    }

    session.set_weapon_launch_points(points.clone());
    session.set_weapon_model_points(points);

    let mut magic = std::collections::BTreeMap::new();
    let contact_points = vec![
        WorldVector::new(-0.05, 0.0, 0.0),
        WorldVector::new(0.05, 0.0, 0.0),
        WorldVector::new(0.0, 0.0, -0.05),
        WorldVector::new(0.0, 0.0, 0.05),
        WorldVector::new(0.0, -0.08, 0.0),
        WorldVector::new(0.0, 0.08, 0.0),
    ];
    magic.insert("135_01_1".to_owned(), contact_points.clone());
    magic.insert("137_01_1".to_owned(), contact_points);
    session.set_model_magic_vertices(magic);
}

/// Installs far-away fence shock geometry for corpus sessions without world models.
fn install_remote_fence_hazards(session: &mut GameplaySession) {
    let hazards = session
        .mission()
        .static_state
        .fences
        .iter()
        .map(|fence| FenceHazard {
            origin: WorldVector::new(1_000_000.0, 0.0, 0.0),
            up_axis: WorldVector::new(0.0, 1.0, 0.0),
            lateral_axis: WorldVector::new(0.0, 0.0, 1.0),
            length_axis: WorldVector::new(1.0, 0.0, 0.0),
            length_max_metres: 1.0,
            length_min_metres: -1.0,
            raw_task_index: fence.header.raw_task_index,
        })
        .collect();

    session.set_fence_hazards(hazards);
}

/// Opens one retail corpus level gameplay session at a custom spawn point.
pub(crate) fn corpus_session(
    level: &str,
    spawn_position: WorldVector,
    spawn_yaw: f64,
) -> GameplaySession {
    let root = DataRoot::open(igix_test_support::corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse(level).expect("mission path");

    session_at(&root, &mission_path, spawn_position, spawn_yaw)
}
