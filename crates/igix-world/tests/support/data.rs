//! Synthetic data-root writer for world tests.

use std::fs;

use igix_assets::DataRoot;
use igix_test_support::fixtures::FixtureFile;
use tempfile::TempDir;

pub const MODEL_PATH: &str = igix_test_support::fixtures::MODEL_PATH;
pub const TEXTURE_PATH: &str = igix_test_support::fixtures::TEXTURE_PATH;
pub const COMMON_MODEL_PATH: &str = igix_test_support::fixtures::COMMON_MODEL_PATH;
pub const COMMON_TEXTURE_PATH: &str = igix_test_support::fixtures::COMMON_TEXTURE_PATH;
pub const SKY_TEXTURE_PATH: &str = igix_test_support::fixtures::SKY_TEXTURE_PATH;

/// Replaces one synthetic fixture file by logical path.
pub fn replace_file(files: &mut Vec<FixtureFile>, path: &str, bytes: Vec<u8>) {
    igix_test_support::fixtures::replace_file(files, path, bytes);
}

/// Removes one synthetic fixture file by logical path.
pub fn remove_file(files: &mut Vec<FixtureFile>, path: &str) {
    igix_test_support::fixtures::remove_file(files, path);
}

/// Returns the shared synthetic fixture file map.
pub fn default_files() -> Vec<FixtureFile> {
    igix_test_support::fixtures::synthetic_world_files()
}

/// Returns the synthetic empty skinned model payload.
pub fn skinned_empty_model_bytes() -> Vec<u8> {
    igix_test_support::fixtures::build_skinned_empty_model()
}

/// Writes synthetic files below a temporary root and opens it as a data root.
pub fn write_case(files: &[FixtureFile]) -> (TempDir, DataRoot) {
    let temp = TempDir::new().expect("create temp directory");
    let base = temp.path().join("root");

    for file in files {
        let target = base.join(&file.path);

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }

        fs::write(target, &file.bytes).expect("write fixture file");
    }

    fs::create_dir_all(base.join("missions")).expect("ensure missions directory");

    let root = DataRoot::open(&base).expect("open fixture data root");

    (temp, root)
}
