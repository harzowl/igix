//! Opt-in all-14-mission bootstrap smoke across mission, object and terrain scripts.

use igix_formats_qvm::QvmFile;
use igix_qvm::{CallbackKind, Interpreter, RecordingHost};
use igix_test_support::corpus_read;

fn run_into(host: &mut RecordingHost, logical: &str) {
    let bytes = corpus_read(logical);
    let script = QvmFile::parse(&bytes).unwrap_or_else(|error| panic!("{logical}: {error}"));
    let before = host.calls().len();

    Interpreter::new()
        .run(logical, &script, host)
        .unwrap_or_else(|error| panic!("{logical}: {error}"));
    assert!(host.calls().len() > before, "{logical}");
}

fn callback_count(host: &RecordingHost, kind: CallbackKind) -> usize {
    host.calls()
        .iter()
        .filter(|call| call.callback == kind)
        .count()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_14_bootstrap_scripts_run_with_aggregate_callback_counts() {
    let mut host = RecordingHost::new();
    let mut counts = [0_usize; 6];

    for level in 1..=14 {
        let base = format!("missions/location0/level{level}");

        for relative in ["mission.qvm", "objects.qvm", "terrain/terrain.qvm"] {
            let logical = format!("{base}/{relative}");

            run_into(&mut host, &logical);
        }
    }

    for call in host.calls() {
        let slot = match call.callback {
            CallbackKind::DefineMission => 0,
            CallbackKind::TaskDeclareParameters => 1,
            CallbackKind::TaskNew => 2,
            CallbackKind::CreateTerrainTileMap => 3,
            CallbackKind::CreateTerrainMaterial => 4,
            CallbackKind::DefineMagicObj => 5,
            _ => continue,
        };

        counts[slot] += 1;
    }

    assert_eq!(counts, [14, 791, 22_719, 108, 89, 0]);
    assert_eq!(host.calls().len(), 23_721);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_bootstrap_scripts_match_measured_callback_counts() {
    let mut mission = RecordingHost::new();
    let mut objects = RecordingHost::new();
    let mut terrain = RecordingHost::new();

    run_into(&mut mission, "missions/location0/level1/mission.qvm");
    run_into(&mut objects, "missions/location0/level1/objects.qvm");
    run_into(
        &mut terrain,
        "missions/location0/level1/terrain/terrain.qvm",
    );

    assert_eq!(callback_count(&mission, CallbackKind::DefineMission), 1);
    assert_eq!(mission.calls().len(), 1);
    assert_eq!(
        callback_count(&objects, CallbackKind::TaskDeclareParameters),
        56
    );
    assert_eq!(callback_count(&objects, CallbackKind::TaskNew), 1_360);
    assert_eq!(objects.calls().len(), 1_416);
    assert_eq!(
        callback_count(&terrain, CallbackKind::CreateTerrainTileMap),
        8
    );
    assert_eq!(
        callback_count(&terrain, CallbackKind::CreateTerrainMaterial),
        6
    );
    assert_eq!(terrain.calls().len(), 14);
}
