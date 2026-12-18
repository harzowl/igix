//! Generated configuration reference freshness test.

use std::path::PathBuf;

use igix_settings::Settings;

#[test]
fn generated_reference_matches_committed_document() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/configuration.md");
    let committed = std::fs::read_to_string(&path).expect("docs/configuration.md exists");

    assert_eq!(committed, Settings::markdown());
}
