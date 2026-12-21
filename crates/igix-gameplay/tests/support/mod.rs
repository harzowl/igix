//! Shared helpers for opt-in gameplay corpus test binaries.

#![allow(dead_code)]

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::MissionFlowRuntime;
use igix_gameplay::player::WorldVector;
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
    GameplaySession::builder()
        .spawn_yaw(spawn_yaw)
        .spawn_position(spawn_position)
        .mission_path(mission_path)
        .root(root)
        .build()
        .expect("level session")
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
