//! Bitmap-grid and height-grid synthetic fixtures and tests.

use igix_test_support::write_u32_le;

use crate::{BitmapGrid, HeightGrid, TerrainErrorKind};

fn build_grid(records: &[(u32, u32, u32, &[u8])], trailing: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 0xc00];

    for (index, (data_offset, flags, count, _)) in records.iter().enumerate() {
        let base = index * 12;

        write_u32_le(&mut bytes, base, *data_offset);
        write_u32_le(&mut bytes, base + 4, *flags);
        write_u32_le(&mut bytes, base + 8, *count);
    }

    for (_, _, _, payload) in records {
        bytes.extend_from_slice(payload);
    }

    bytes.extend_from_slice(trailing);

    bytes
}

fn build_single_grid(data_offset: u32, flags: u32, count: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 0xc00];

    write_u32_le(&mut bytes, 0, data_offset);
    write_u32_le(&mut bytes, 4, flags);
    write_u32_le(&mut bytes, 8, count);
    bytes.extend_from_slice(payload);

    bytes
}

#[test]
fn bitmap_grid_assigns_masks_and_samples_row_major_bits() {
    let mut mask = vec![0_u8; 32 * 32 / 8];

    mask[0] = 0x05;
    mask[4] = 0x01;

    let mut bytes = build_single_grid(0x1234, 7, 32, &mask);

    bytes.extend_from_slice(&[9, 8]);

    let grid = BitmapGrid::parse(&bytes).expect("valid bitmap grid");

    assert_eq!(grid.entries().len(), 256);
    assert_eq!(grid.bytes(), bytes.as_slice());
    assert_eq!(grid.trailing(), &[9, 8]);

    let entry = grid.entry(0).expect("first entry");

    assert_eq!(entry.record_index(), 0);
    assert_eq!(entry.data_offset(), 0x1234);
    assert_eq!(entry.flags(), 7);
    assert_eq!(entry.count(), 32);
    assert_eq!(entry.payload().len(), 128);
    assert_eq!(grid.bit(0, 0, 0), Some(true));
    assert_eq!(grid.bit(0, 1, 0), Some(false));
    assert_eq!(grid.bit(0, 2, 0), Some(true));
    assert_eq!(grid.bit(0, 0, 1), Some(true));
    assert_eq!(grid.bit(0, 32, 0), None);
    assert_eq!(grid.bit(1, 0, 0), None);
    assert_eq!(grid.entry(1).expect("empty slot").payload().len(), 0);
}

#[test]
fn height_grid_samples_signed_bordered_values() {
    let mut samples = vec![0_u8; 33 * 33];

    samples[0] = 64;
    samples[67] = 200;

    let bytes = build_single_grid(0x55, 0, 32, &samples);

    let grid = HeightGrid::parse(&bytes).expect("valid height grid");

    assert_eq!(grid.entries().len(), 256);
    assert_eq!(grid.trailing(), &[] as &[u8]);
    assert_eq!(grid.entry(0).expect("first entry").count(), 32);
    assert_eq!(grid.sample(0, 0, 0), Some(64));
    assert_eq!(grid.sample(0, 1, 2), Some(-56));
    assert_eq!(grid.sample(0, 33, 0), None);
    assert_eq!(grid.sample(1, 0, 0), None);
}

#[test]
fn grid_tables_reject_short_headers_bad_counts_and_truncated_payloads() {
    for error in [
        BitmapGrid::parse(&[0; 100])
            .expect_err("short bitmap")
            .kind(),
        HeightGrid::parse(&[0; 100])
            .expect_err("short height")
            .kind(),
    ] {
        assert_eq!(error, TerrainErrorKind::InvalidGridHeader);
    }

    let bad_count = build_single_grid(0, 0, 48, &[]);

    assert_eq!(
        BitmapGrid::parse(&bad_count).expect_err("count").kind(),
        TerrainErrorKind::InvalidGridCount
    );
    assert_eq!(
        HeightGrid::parse(&bad_count).expect_err("count").kind(),
        TerrainErrorKind::InvalidGridCount
    );

    let truncated_mask = build_single_grid(0, 0, 32, &[0; 10]);

    assert_eq!(
        BitmapGrid::parse(&truncated_mask)
            .expect_err("mask bounds")
            .kind(),
        TerrainErrorKind::InvalidGridPayload
    );

    let truncated_height = build_single_grid(0, 0, 32, &[0; 10]);

    assert_eq!(
        HeightGrid::parse(&truncated_height)
            .expect_err("height bounds")
            .kind(),
        TerrainErrorKind::InvalidGridPayload
    );
}

#[test]
fn multi_record_grid_assigns_payloads_in_table_order() {
    let mask_a = vec![0_u8; 32 * 32 / 8];
    let mask_b = vec![0xff_u8; 64 * 64 / 8];
    let bytes = build_grid(
        &[(11, 1, 32, &mask_a), (22, 2, 64, &mask_b), (33, 3, 0, &[])],
        &[],
    );
    let grid = BitmapGrid::parse(&bytes).expect("two masks");

    assert_eq!(grid.entry(0).expect("a").payload().len(), 128);
    assert_eq!(grid.entry(1).expect("b").payload().len(), 512);
    assert_eq!(grid.entry(1).expect("b").data_offset(), 22);
    assert_eq!(grid.entry(2).expect("empty").payload().len(), 0);
    assert_eq!(grid.bit(1, 0, 0), Some(true));
}
