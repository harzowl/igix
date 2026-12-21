//! Synthetic loader failure tests over a temporary data root.

use std::fs;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::build_qvm_file;
use tempfile::tempdir;

use crate::{MagicObjectDefinition, MissionData, MissionErrorKind};

fn mission_root() -> (tempfile::TempDir, DataRoot, MissionPath) {
    let temp = tempdir().expect("temp dir");
    let root_path = temp.path().join("root");

    fs::create_dir_all(root_path.join("missions/location0/level1")).expect("create dirs");

    let root = DataRoot::open(&root_path).expect("valid root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");

    (temp, root, mission)
}

#[test]
fn missing_magic_object_config_is_optional() {
    let (_temp, root, _mission) = mission_root();

    assert!(
        MagicObjectDefinition::load_config(&root)
            .expect("missing config is empty")
            .is_empty()
    );
}

#[test]
fn loader_rejects_missing_malformed_and_manifestless_mission_scripts() {
    let (_temp, root, mission) = mission_root();

    let missing = MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect_err("missing mission script");

    assert_eq!(missing.kind(), MissionErrorKind::Asset);
    assert_eq!(missing.input(), "missions/location0/level1/mission.qvm");

    fs::write(
        root.path().join("missions/location0/level1/mission.qvm"),
        b"not a QVM",
    )
    .expect("write invalid script");

    let malformed = MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect_err("malformed QVM");

    assert_eq!(malformed.kind(), MissionErrorKind::QvmFormat);

    fs::write(
        root.path().join("missions/location0/level1/mission.qvm"),
        build_qvm_file(&[0x00], &[], &[]),
    )
    .expect("write empty script");

    let manifestless = MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect_err("missing manifest");

    assert_eq!(
        manifestless.kind(),
        MissionErrorKind::MissingMissionDefinition
    );
}
