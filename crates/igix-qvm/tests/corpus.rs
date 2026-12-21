//! Opt-in all-14-mission bootstrap smoke across mission, object and terrain scripts.

use igix_formats_qvm::QvmFile;
use igix_qvm::ScriptRuntime;
use igix_test_support::corpus_read;

fn recording_runtime() -> ScriptRuntime<()> {
    ScriptRuntime::builder()
        .state(())
        .names(&[
            "DefineMission",
            "Task_DeclareParameters",
            "Task_New",
            "CreateTerrainTileMap",
            "CreateTerrainMaterial",
            "DefineMagicObj",
        ])
        .build()
        .expect("recording runtime")
}

fn run_into(host: &mut ScriptRuntime<()>, logical: &str) {
    let bytes = corpus_read(logical);
    let script = QvmFile::parse(&bytes).unwrap_or_else(|error| panic!("{logical}: {error}"));
    let before = host.recorded_calls().len();

    host.run(logical, &script)
        .unwrap_or_else(|error| panic!("{logical}: {error}"));
    assert!(host.recorded_calls().len() > before, "{logical}");
}

fn callback_count(host: &ScriptRuntime<()>, name: &str) -> usize {
    host.recorded_calls()
        .iter()
        .filter(|call| call.name == name)
        .count()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_14_bootstrap_scripts_run_with_aggregate_callback_counts() {
    let mut host = recording_runtime();
    let mut counts = [0_usize; 6];

    for level in 1..=14 {
        let base = format!("missions/location0/level{level}");

        for relative in ["mission.qvm", "objects.qvm", "terrain/terrain.qvm"] {
            let logical = format!("{base}/{relative}");

            run_into(&mut host, &logical);
        }
    }

    for call in host.recorded_calls() {
        let slot = match call.name.as_str() {
            "DefineMission" => 0,
            "Task_DeclareParameters" => 1,
            "Task_New" => 2,
            "CreateTerrainTileMap" => 3,
            "CreateTerrainMaterial" => 4,
            "DefineMagicObj" => 5,
            _ => continue,
        };

        counts[slot] += 1;
    }

    assert_eq!(counts, [14, 791, 22_719, 108, 89, 0]);
    assert_eq!(host.recorded_calls().len(), 23_721);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_bootstrap_scripts_match_measured_callback_counts() {
    let mut mission = recording_runtime();
    let mut objects = recording_runtime();
    let mut terrain = recording_runtime();

    run_into(&mut mission, "missions/location0/level1/mission.qvm");
    run_into(&mut objects, "missions/location0/level1/objects.qvm");
    run_into(
        &mut terrain,
        "missions/location0/level1/terrain/terrain.qvm",
    );

    assert_eq!(callback_count(&mission, "DefineMission"), 1);
    assert_eq!(mission.recorded_calls().len(), 1);
    assert_eq!(callback_count(&objects, "Task_DeclareParameters"), 56);
    assert_eq!(callback_count(&objects, "Task_New"), 1_360);
    assert_eq!(objects.recorded_calls().len(), 1_416);
    assert_eq!(callback_count(&terrain, "CreateTerrainTileMap"), 8);
    assert_eq!(callback_count(&terrain, "CreateTerrainMaterial"), 6);
    assert_eq!(terrain.recorded_calls().len(), 14);
}
