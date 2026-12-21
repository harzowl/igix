//! Localized message resource loading tests.

use std::fs;

use igix_assets::DataRoot;
use igix_test_support::{IlffArchiveEntry, build_ilff_archive};
use tempfile::TempDir;

use crate::localization::MessageCatalog;

#[test]
fn message_catalog_loads_configured_locale_and_falls_back_to_english() {
    let temp = TempDir::new().expect("temp root");
    let root = temp.path();

    fs::create_dir_all(root.join("missions")).expect("missions dir");
    fs::create_dir_all(root.join("language/english")).expect("english dir");
    fs::create_dir_all(root.join("language/german")).expect("german dir");

    let english = build_ilff_archive(&[IlffArchiveEntry::new(
        "M1_CUT_01",
        b"CSTR",
        b"English line\0",
    )]);
    let german = build_ilff_archive(&[IlffArchiveEntry::new(
        "M1_CUT_01",
        b"CSTR",
        b"Deutsche Zeile\0",
    )]);

    fs::write(root.join("language/english/messages.res"), english).expect("english write");
    fs::write(root.join("language/german/messages.res"), german).expect("german write");

    let data_root = DataRoot::open(root).expect("data root");
    let german = MessageCatalog::builder()
        .root(&data_root)
        .language("GERMAN")
        .build()
        .expect("german catalog");

    assert_eq!(german.get("M1_CUT_01"), Some("Deutsche Zeile"));
    assert_eq!(german.len(), 1);
    assert!(!german.is_empty());

    let fallback = MessageCatalog::builder()
        .root(&data_root)
        .language("FRENCH")
        .build()
        .expect("fallback catalog");

    assert_eq!(fallback.get("M1_CUT_01"), Some("English line"));
}
