//! Opt-in all-14-mission bootstrap smoke across mission, object and terrain scripts.

use igix_formats_qvm::QvmFile;
use igix_qvm::{CallbackKind, Interpreter, RecordingHost};
use igix_test_support::corpus_root;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_14_bootstrap_scripts_run_with_aggregate_callback_counts() {
    let root = corpus_root();
    let mut host = RecordingHost::new();
    let mut counts = [0_usize; 5];

    for level in 1..=14 {
        let base = format!("missions/location0/level{level}");

        for relative in ["mission.qvm", "objects.qvm", "terrain/terrain.qvm"] {
            let logical = format!("{base}/{relative}");
            let bytes = std::fs::read(root.join(&logical))
                .unwrap_or_else(|error| panic!("{logical}: {error}"));
            let script =
                QvmFile::parse(&bytes).unwrap_or_else(|error| panic!("{logical}: {error}"));
            let before = host.calls().len();

            Interpreter::new()
                .run(&logical, &script, &mut host)
                .unwrap_or_else(|error| panic!("{logical}: {error}"));
            assert!(host.calls().len() > before, "{logical}");
        }
    }

    for call in host.calls() {
        let slot = match call.callback {
            CallbackKind::DefineMission => 0,
            CallbackKind::TaskDeclareParameters => 1,
            CallbackKind::TaskNew => 2,
            CallbackKind::CreateTerrainTileMap => 3,
            CallbackKind::CreateTerrainMaterial => 4,
        };

        counts[slot] += 1;
    }

    assert_eq!(counts, [14, 791, 22_719, 108, 89]);
    assert_eq!(host.calls().len(), 23_721);
}
