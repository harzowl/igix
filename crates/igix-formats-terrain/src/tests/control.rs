//! Control-tree synthetic fixtures and validation tests.

use igix_test_support::write_u32_le;

use crate::{TerrainControlTree, TerrainErrorKind, TerrainGeometry};

fn build_tree(cell_count: usize) -> Vec<u8> {
    let mut bytes = vec![0_u8; cell_count * 32];

    if cell_count > 1 {
        let root = 32;

        bytes[root..root + 2].copy_from_slice(&0_u16.to_le_bytes());
        bytes[root + 16] = 7;
        bytes[root + 24] = 1;
        write_u32_le(&mut bytes, root + 28, 0);
    }

    bytes
}

fn expect_kind(bytes: &[u8], expected: TerrainErrorKind) {
    match TerrainControlTree::parse(bytes) {
        Ok(_) => panic!("expected control error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn control_tree_decodes_cells_masks_and_validates_geometry_offsets() {
    let bytes = build_tree(2);
    let tree = TerrainControlTree::parse(&bytes).expect("valid control tree");

    assert_eq!(tree.cells().len(), 2);

    let root_slot = tree.root().slot(0).expect("root slot zero");

    assert_eq!(root_slot.child, 0);
    assert_eq!(root_slot.rotation, 7);
    assert!(tree.root().is_active(0));
    assert!(!tree.root().is_active(1));
    assert_eq!(tree.root().geometry_offset(), 0);
    assert_eq!(tree.cell(0).expect("cell zero").active_mask(), 0);
    assert_eq!(tree.bytes(), bytes.as_slice());

    let geometry = TerrainGeometry::parse(&[0_u8; 8]).expect("empty block");
    let empty = TerrainControlTree::parse(&[0_u8; 64]).expect("zero tree");

    tree.validate_geometry(&geometry)
        .expect("offset points at block");
    assert_eq!(tree.root().raw().len(), 32);
    assert_eq!(empty.cells().len(), 2);
}

#[test]
fn control_tree_rejects_short_unaligned_and_bad_active_slots() {
    expect_kind(&[0_u8; 63], TerrainErrorKind::TooShort);
    expect_kind(&[0_u8; 65], TerrainErrorKind::InvalidControlSize);

    let mut bad_child = build_tree(2);

    bad_child[32..34].copy_from_slice(&7_u16.to_le_bytes());
    expect_kind(&bad_child, TerrainErrorKind::InvalidCellIndex);

    let mut bad_rotation = build_tree(2);

    bad_rotation[32 + 16] = 8;
    expect_kind(&bad_rotation, TerrainErrorKind::InvalidRotation);

    let mut inactive_garbage = build_tree(2);

    inactive_garbage[32 + 16..32 + 24].fill(0xff);
    inactive_garbage[32 + 24] = 0;
    assert!(TerrainControlTree::parse(&inactive_garbage).is_ok());
}

#[test]
fn control_tree_reports_missing_geometry_block_offsets() {
    let mut bytes = build_tree(2);

    write_u32_le(&mut bytes, 32 + 28, 4);

    let tree = TerrainControlTree::parse(&bytes).expect("valid tree");
    let geometry = TerrainGeometry::parse(&[0_u8; 8]).expect("valid geometry");
    let error = tree
        .validate_geometry(&geometry)
        .expect_err("offset is inside block");

    assert_eq!(error.kind(), TerrainErrorKind::MissingGeometryBlock);
    assert_eq!(error.offset(), 32 + 28);
}
