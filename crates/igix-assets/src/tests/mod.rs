//! Synthetic tests for data-root validation, mounts and logical lookup.

use std::fs;

use igix_test_support::{IlffArchiveEntry, build_ilff_archive};
use tempfile::tempdir;

use crate::{AssetErrorKind, DataRoot, ResourceStore};

fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let tagged: Vec<IlffArchiveEntry<'_>> = entries
        .iter()
        .map(|(name, payload)| IlffArchiveEntry::new(name, b"BODY", payload))
        .collect();

    build_ilff_archive(&tagged)
}

/// Validates root directory rejection cases and creates a root with an empty missions directory.
fn prepare_validated_root(temp: &tempfile::TempDir) -> std::path::PathBuf {
    let missing = temp.path().join("missing-root");

    assert_eq!(
        DataRoot::open(&missing).expect_err("missing root").kind(),
        AssetErrorKind::RootUnreadable
    );

    let file_root = temp.path().join("not-dir");

    fs::write(&file_root, b"x").expect("write file");
    assert_eq!(
        DataRoot::open(&file_root).expect_err("file root").kind(),
        AssetErrorKind::RootNotDirectory
    );

    let root_path = temp.path().join("root");

    fs::create_dir(&root_path).expect("create root");
    assert_eq!(
        DataRoot::open(&root_path)
            .expect_err("missing missions")
            .kind(),
        AssetErrorKind::MissingMissionsDirectory
    );

    fs::create_dir(root_path.join("missions")).expect("create missions");

    root_path
}

#[test]
fn data_root_requires_directory_and_missions_and_validates_lookup_paths() {
    let temp = tempdir().expect("temp dir");
    let root_path = prepare_validated_root(&temp);
    let root = DataRoot::open(&root_path).expect("valid root");

    assert_eq!(root.path(), root_path.as_path());

    fs::write(root_path.join("missions/loose.txt"), b"loose").expect("write loose");
    assert_eq!(
        root.read_relative("missions/loose.txt")
            .expect("loose read")
            .as_ref(),
        b"loose"
    );
    assert_eq!(
        root.read_relative("missions/missing.txt")
            .expect_err("missing loose")
            .kind(),
        AssetErrorKind::MissingFile
    );

    for invalid in ["", "/absolute", "../escape", "a//b", "a\\b", "a:b", "a/./b"] {
        assert_eq!(
            root.read_relative(invalid)
                .expect_err("invalid path")
                .kind(),
            AssetErrorKind::InvalidLogicalPath
        );
    }

    root.write_relative("missions/nested/recording.bin", b"recorded")
        .expect("write nested file");
    assert_eq!(
        root.read_relative("missions/nested/recording.bin")
            .expect("read written file")
            .as_ref(),
        b"recorded"
    );
    assert_eq!(
        root.write_relative("../escape", b"x")
            .expect_err("invalid write path")
            .kind(),
        AssetErrorKind::InvalidLogicalPath
    );
}

fn store_with_two_archives() -> (tempfile::TempDir, ResourceStore) {
    let temp = tempdir().expect("temp dir");
    let root_path = temp.path().join("root");

    fs::create_dir_all(root_path.join("missions")).expect("create missions");
    fs::create_dir_all(root_path.join("data")).expect("create data");

    fs::write(
        root_path.join("data/first.res"),
        archive(&[
            ("LOCAL:models/A.mef", &[1, 2]),
            ("LOCAL:models/only_first.mef", &[7]),
        ]),
    )
    .expect("write first");
    fs::write(
        root_path.join("data/second.res"),
        archive(&[
            ("LOCAL:models/a.mef", &[9]),
            ("LOCAL:models/b.mef", &[3]),
            ("LOCAL:common/textures/water_igi.tex", &[4, 5]),
        ]),
    )
    .expect("write second");
    fs::write(root_path.join("missions/loose.bin"), b"loose").expect("write loose");

    let root = DataRoot::open(&root_path).expect("root");
    let mut store = ResourceStore::new(root);

    assert_eq!(store.mount_archive("data/first.res").expect("mount"), 2);
    assert_eq!(store.mount_archive("data/second.res").expect("mount"), 2);

    (temp, store)
}

#[test]
fn resource_store_mounts_first_wins_case_insensitive_with_basenames() {
    let (_temp, store) = store_with_two_archives();

    assert_eq!(store.resource_count(), 4);
    assert!(store.contains_archive("LOCAL:models/A.mef"));
    assert_eq!(
        store
            .read_archive("local:models/a.mef")
            .expect("override")
            .as_ref(),
        &[1, 2]
    );
    assert_eq!(
        store
            .read_archive("LOCAL:textures/water_igi.tex")
            .expect("basename")
            .as_ref(),
        &[4, 5]
    );
}

/// Checks optional loose reads and path validation for the mounted store.
fn assert_optional_loose_paths(store: &ResourceStore) {
    assert_eq!(
        store
            .read_loose_optional("missions/loose.bin")
            .expect("optional loose")
            .expect("loose present")
            .as_ref(),
        b"loose"
    );
    assert!(
        store
            .read_loose_optional("missions/missing.bin")
            .expect("optional missing")
            .is_none()
    );
    assert_eq!(
        store
            .read_loose_optional("../escape")
            .expect_err("optional invalid")
            .kind(),
        AssetErrorKind::InvalidLogicalPath
    );
}

#[test]
fn resource_store_reads_loose_files_and_reports_misses() {
    let (temp, mut store) = store_with_two_archives();

    assert_eq!(
        store.read("missions/loose.bin").expect("loose").as_ref(),
        b"loose"
    );
    assert_eq!(
        store
            .read("LOCAL:models/missing.mef")
            .expect_err("missing archive")
            .kind(),
        AssetErrorKind::MissingResource
    );
    assert_optional_loose_paths(&store);
    assert_eq!(
        store
            .read_archive("LOCAL:models/missing.mef")
            .expect_err("archive miss")
            .kind(),
        AssetErrorKind::MissingResource
    );
    assert_eq!(
        store
            .mount_archive("data/missing.res")
            .expect_err("missing")
            .kind(),
        AssetErrorKind::MissingFile
    );
    assert!(temp.path().exists());
}
