//! Opt-in retail-corpus tests for data-root layout and archive mounts.

use igix_assets::{AssetErrorKind, DataRoot, ResourceStore};
use igix_formats_ilff::ResourceArchive;
use igix_test_support::corpus_root;

const MOUNT_ARCHIVES: [&str; 4] = [
    "missions/location0/level1/models/level1.res",
    "missions/location0/level1/textures/level1.res",
    "missions/location0/common/models/location0.res",
    "missions/location0/common/textures/location0.res",
];

fn archive_body(relative_path: &str, resource_name: &str) -> Vec<u8> {
    let root = corpus_root();
    let bytes = std::fs::read(root.join(relative_path)).expect("read corpus archive");
    let archive = ResourceArchive::parse(&bytes).expect("parse archive");

    archive
        .get(resource_name)
        .expect("resource entry")
        .value()
        .as_body()
        .expect("body resource")
        .to_vec()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn mounts_level1_archives_with_level_first_overrides_and_loose_files() {
    let root = DataRoot::open(corpus_root()).expect("valid data root");
    let mut store = ResourceStore::new(root);

    store
        .mount_archives(MOUNT_ARCHIVES)
        .expect("mount archives");
    assert_eq!(store.resource_count(), 1_223);

    let model = store
        .read_archive("LOCAL:models/210_01_1.mef")
        .expect("level1 model");

    assert!(model.starts_with(b"ILFF"));

    let override_name = "LOCAL:models/300_03_1.mef";
    let level1 = archive_body(MOUNT_ARCHIVES[0], override_name);
    let common = archive_body(MOUNT_ARCHIVES[2], override_name);

    assert_ne!(level1, common);
    assert_eq!(
        store
            .read_archive(override_name)
            .expect("override")
            .as_ref(),
        level1.as_slice()
    );

    let water = store
        .read_archive("207_01_1.tex")
        .expect("basename fallback");

    assert!(water.starts_with(b"LOOP"));
    assert_eq!(
        store
            .read_loose("missions/location0/common/textures/sky_layer1.tex")
            .expect("loose sky")
            .len(),
        16_416
    );
    assert_eq!(
        store
            .read_loose("missions/../Igi.exe")
            .expect_err("traversal")
            .kind(),
        AssetErrorKind::InvalidLogicalPath
    );
}
