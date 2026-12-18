//! Opt-in retail-corpus tests for ILFF `.res` and `.fnt` files.

use igix_formats_ilff::{IlffFile, IlffForm, ResourceArchive};
use igix_test_support::CorpusFiles;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn parses_all_retail_res_and_fnt_files() {
    let archives = CorpusFiles::with_extension("res");
    let fonts = CorpusFiles::with_extension("fnt");
    let mut archive_count = 0_usize;

    for path in archives.files() {
        let bytes = std::fs::read(path).expect("read corpus archive");
        let archive = ResourceArchive::parse(&bytes)
            .unwrap_or_else(|error| panic!("{}: {error}", archives.relative(path)));

        assert!(!archive.entries().is_empty(), "{}", archives.relative(path));
        archive_count += 1;
    }

    let mut font_count = 0_usize;

    for path in fonts.files() {
        let bytes = std::fs::read(path).expect("read corpus font");
        let file = IlffFile::parse(&bytes)
            .unwrap_or_else(|error| panic!("{}: {error}", fonts.relative(path)));

        assert_eq!(file.form(), IlffForm::Font, "{}", fonts.relative(path));
        font_count += 1;
    }

    assert_eq!(archive_count, 92);
    assert_eq!(font_count, 2);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn mission_archive_entry_counts_match_research() {
    let corpus = CorpusFiles::with_extension("res");
    let cases = [
        ("missions/location0/level1/models/level1.res", 415, 4),
        ("missions/location0/level1/textures/level1.res", 393, 4),
        ("missions/location0/common/models/location0.res", 189, 4),
        ("missions/location0/common/textures/location0.res", 274, 4),
        ("common/textures/common.res", 243, 32),
    ];

    for (relative_path, expected_entries, expected_alignment) in cases {
        let bytes = std::fs::read(corpus.root().join(relative_path)).expect("read corpus archive");
        let archive = ResourceArchive::parse(&bytes).expect("valid archive");

        assert_eq!(archive.entries().len(), expected_entries, "{relative_path}");
        assert_eq!(
            archive.file().root_alignment(),
            expected_alignment,
            "{relative_path}"
        );
    }
}
