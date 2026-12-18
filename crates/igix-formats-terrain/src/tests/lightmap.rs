//! Indexed lightmap sequence synthetic fixtures and tests.

use crate::{TerrainErrorKind, TerrainLightmaps};

fn push_chunk(bytes: &mut Vec<u8>, dimension: u32, texels: &[u8]) {
    bytes.extend_from_slice(&dimension.to_le_bytes());
    bytes.extend_from_slice(texels);
}

fn expect_kind(bytes: &[u8], expected: TerrainErrorKind) {
    match TerrainLightmaps::parse(bytes) {
        Ok(_) => panic!("expected lightmap error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn lightmaps_parse_sequential_square_chunks_and_texels() {
    let mut bytes = Vec::new();

    push_chunk(&mut bytes, 2, &[1, 2, 3, 4]);
    push_chunk(&mut bytes, 3, &[9; 9]);

    let lightmaps = TerrainLightmaps::parse(&bytes).expect("valid lightmaps");

    assert_eq!(lightmaps.bytes(), bytes.as_slice());
    assert_eq!(lightmaps.chunks().len(), 2);
    assert_eq!(lightmaps.chunk(0).expect("first").offset(), 0);
    assert_eq!(lightmaps.chunk(0).expect("first").dimension(), 2);
    assert_eq!(lightmaps.chunk(0).expect("first").texels(), &[1, 2, 3, 4]);
    assert_eq!(lightmaps.chunk(0).expect("first").texel(1, 0), Some(2));
    assert_eq!(lightmaps.chunk(0).expect("first").texel(0, 1), Some(3));
    assert_eq!(lightmaps.chunk(0).expect("first").texel(2, 0), None);
    assert_eq!(lightmaps.chunk(1).expect("second").offset(), 8);
    assert_eq!(lightmaps.chunk(1).expect("second").dimension(), 3);
    assert!(lightmaps.chunk(2).is_none());
    assert_eq!(lightmaps.trailing(), &[] as &[u8]);
}

#[test]
fn lightmaps_preserve_trailing_zero_padding_after_chunks() {
    let mut bytes = Vec::new();

    push_chunk(&mut bytes, 1, &[7]);
    bytes.extend_from_slice(&[0; 8]);

    let lightmaps = TerrainLightmaps::parse(&bytes).expect("padded lightmaps");

    assert_eq!(lightmaps.chunks().len(), 1);
    assert_eq!(lightmaps.trailing(), &[0; 8]);
}

#[test]
fn lightmaps_reject_truncated_zero_and_overflowing_chunks() {
    expect_kind(&[0, 0], TerrainErrorKind::InvalidLightmapHeader);
    expect_kind(&[0, 0, 0, 0], TerrainErrorKind::InvalidLightmapDimension);

    let mut truncated = Vec::new();

    push_chunk(&mut truncated, 2, &[1, 2, 3]);
    expect_kind(&truncated, TerrainErrorKind::InvalidLightmapBounds);

    let mut huge = Vec::new();

    push_chunk(&mut huge, u32::MAX, &[]);
    expect_kind(&huge, TerrainErrorKind::InvalidLightmapBounds);

    let mut trailing = Vec::new();

    push_chunk(&mut trailing, 1, &[7]);
    trailing.extend_from_slice(&[1, 2]);
    expect_kind(&trailing, TerrainErrorKind::InvalidLightmapHeader);
}
