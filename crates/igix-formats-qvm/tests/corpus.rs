//! Opt-in retail-corpus tests for all QVM v8 scripts.

use igix_formats_qvm::QvmFile;
use igix_test_support::{CorpusFiles, corpus_root};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn parses_and_disassembles_all_corpus_qvm_files() {
    let files = CorpusFiles::with_extension("qvm");
    let mut parsed = 0_usize;
    let mut instructions = 0_usize;

    for path in files.files() {
        let label = files.relative(path);
        let bytes = std::fs::read(path).expect("read corpus QVM");
        let file = QvmFile::parse(&bytes).unwrap_or_else(|error| panic!("{label}: {error}"));

        assert_eq!(file.header().version(), 8, "{label}");
        assert!(!file.instructions().is_empty(), "{label}");
        assert_eq!(file.trailing(), &[] as &[u8], "{label}");

        for line in file.disassembly() {
            assert!(!line.is_empty(), "{label}");
        }

        parsed += 1;
        instructions += file.instructions().len();
    }

    assert_eq!(parsed, 997);
    assert!(instructions > 100_000);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_mission_qvm_matches_measured_header_shape() {
    let root = corpus_root();
    let bytes = std::fs::read(root.join("missions/location0/level1/mission.qvm"))
        .expect("read level1 mission QVM");
    let script = QvmFile::parse(&bytes).expect("valid mission QVM");

    assert_eq!(&script.header_bytes()[..4], b"LOOP");
    assert_eq!(script.header().identifier_data_offset(), 64);
    assert_eq!(script.header().code_offset(), 223);
    assert_eq!(script.header().code_size(), 90);
    assert_eq!(script.identifiers().len(), 1);
    assert_eq!(script.strings().len(), 8);
    assert!(!script.instructions().is_empty());
}
