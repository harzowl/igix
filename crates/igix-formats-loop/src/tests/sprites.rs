//! Unit tests for LOOP version 1, 7 and 9 sprite container parsing.

use igix_test_support::{write_u16_le, write_u32_le};

use crate::{LoopError, LoopErrorKind, Rgba8, SpriteContainer, SpriteUvRect, TextureFormat};

fn build_v1(width: u16, height: u16, pitch: u16, pixels: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 0x1c];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 1);
    write_u16_le(&mut bytes, 0x16, pitch);
    write_u16_le(&mut bytes, 0x18, width);
    write_u16_le(&mut bytes, 0x1a, height);
    bytes.extend_from_slice(pixels);

    bytes
}

fn build_modern(
    version: u32,
    count: u32,
    format: u32,
    record_size: usize,
    records: &[Vec<u8>],
    pixels: &[u8],
) -> Vec<u8> {
    let table_end = 0x34 + records.len() * record_size;
    let mut bytes = vec![0_u8; table_end + pixels.len()];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, version);
    write_u16_le(&mut bytes, 0x12, 0x40);
    write_u32_le(&mut bytes, 0x20, count);
    write_u32_le(&mut bytes, 0x28, 24);
    write_u32_le(&mut bytes, 0x2c, 16);
    write_u32_le(&mut bytes, 0x30, format);

    for (index, record) in records.iter().enumerate() {
        let offset = 0x34 + index * record_size;

        bytes[offset..offset + record.len()].copy_from_slice(record);
    }

    bytes[table_end..].copy_from_slice(pixels);

    bytes
}

fn expect_error(result: Result<SpriteContainer<'_>, LoopError>, expected: LoopErrorKind) {
    match result {
        Ok(_) => panic!("expected sprite error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

fn expect_pixels(container: &SpriteContainer<'_>, index: usize, expected: Rgba8) {
    let decoded = container.frames()[index].data().decode_pixels();

    assert_eq!(decoded, vec![expected]);
}

#[test]
fn version_one_sprite_exposes_single_surface_frame() {
    let pixels = [0x00, 0xfc, 0xe0, 0x83];
    let bytes = build_v1(2, 1, 4, &pixels);
    let container = SpriteContainer::parse(&bytes).expect("v1 sprite");

    assert_eq!(container.version(), 1);
    assert_eq!(container.options(), 0);
    assert_eq!(container.palette_offset(), 0);
    assert_eq!(container.layout_offset(), 0);
    assert_eq!(container.default_cell_width(), 2);
    assert_eq!(container.default_cell_height(), 1);
    assert_eq!(container.frames().len(), 1);

    let frame = container.frame(0).expect("frame");

    assert_eq!(frame.index(), 0);
    assert_eq!(frame.texture_page(), 0);
    assert_eq!(frame.data().width(), 2);
    assert_eq!(frame.data().height(), 1);
    assert_eq!(frame.data().format(), TextureFormat::Rgb555);
    assert_eq!(frame.data().pixels(), pixels);
    assert_eq!(frame.pitch(), 4);
    assert_eq!(frame.advance(), 0);
    assert_eq!(frame.bearing_x(), 0);
    assert_eq!(frame.bearing_y(), 0);
    assert_eq!(frame.flags(), 0);
    assert_eq!(frame.uv_rect(), SpriteUvRect::FULL);

    let decoded = frame.data().decode_pixels();

    assert_eq!(decoded[0], Rgba8::opaque(255, 0, 0));
    assert_eq!(decoded[1], Rgba8::opaque(0, 255, 0));
}

#[test]
fn version_one_rgb555_clear_top_bit_decodes_transparent() {
    let bytes = build_v1(2, 1, 4, &[0x00, 0x7c, 0x1f, 0x00]);
    let container = SpriteContainer::parse(&bytes).expect("v1 sprite");
    let decoded = container.frame(0).expect("frame").data().decode_pixels();

    assert_eq!(
        decoded,
        vec![
            Rgba8 {
                red: 255,
                green: 0,
                blue: 0,
                alpha: 0,
            },
            Rgba8 {
                red: 0,
                green: 0,
                blue: 255,
                alpha: 0,
            },
        ]
    );
}

/// Asserts version 7 container metadata, frame metrics, format and BGRA pixels.
fn assert_version_seven_frames(container: &SpriteContainer<'_>) {
    assert_eq!(container.version(), 7);
    assert_eq!(container.options(), 0x40);
    assert_eq!(container.default_cell_width(), 24);
    assert_eq!(container.default_cell_height(), 16);
    assert_eq!(container.frames().len(), 2);

    let frame = container.frame(0).expect("frame");

    assert_eq!(frame.advance(), 12);
    assert_eq!(frame.bearing_x(), -2);
    assert_eq!(frame.bearing_y(), 3);
    assert_eq!(frame.data().format(), TextureFormat::ArgbOpaque);
    assert_eq!(
        frame.data().decode_pixels()[0],
        Rgba8 {
            red: 30,
            green: 20,
            blue: 10,
            alpha: 40,
        }
    );
    expect_pixels(
        container,
        1,
        Rgba8 {
            red: 3,
            green: 2,
            blue: 1,
            alpha: 4,
        },
    );
    assert_eq!(container.frame(1).expect("second").texture_page(), 1);
}

#[test]
fn version_seven_sprite_decodes_frames_metrics_and_bgra_alpha() {
    let first = vec![10, 20, 30, 40];
    let second = vec![1, 2, 3, 4];
    let mut pixels = first.clone();

    pixels.extend_from_slice(&second);

    let mut record0 = vec![0_u8; 0x28];
    let mut record1 = vec![0_u8; 0x28];
    let pixel_base = 0x34 + 2 * 0x28;

    write_u32_le(&mut record0, 0, pixel_base as u32);
    write_u32_le(&mut record0, 4, 4);
    write_u32_le(&mut record0, 8, 1);
    write_u32_le(&mut record0, 0x0c, 1);
    write_u32_le(&mut record0, 0x10, 12);
    write_u32_le(&mut record0, 0x20, (-2_i16) as u16 as u32);
    write_u32_le(&mut record0, 0x24, 3);
    write_u32_le(&mut record1, 0, (pixel_base + 4) as u32);
    write_u32_le(&mut record1, 4, 4);
    write_u32_le(&mut record1, 8, 1);
    write_u32_le(&mut record1, 0x0c, 1);

    let bytes = build_modern(7, 2, 3, 0x28, &[record0, record1], &pixels);
    let container = SpriteContainer::parse(&bytes).expect("v7 sprite");

    assert_version_seven_frames(&container);
}

#[test]
fn version_nine_sprite_reads_per_frame_formats_metrics_and_flags() {
    let pixels = [0x00, 0xfc, 5, 6, 7, 8];
    let mut record0 = vec![0_u8; 0x20];
    let mut record1 = vec![0_u8; 0x20];
    let pixel_base = 0x34 + 2 * 0x20;

    write_u32_le(&mut record0, 0, pixel_base as u32);
    write_u32_le(&mut record0, 4, 2);
    write_u16_le(&mut record0, 8, 2);
    write_u16_le(&mut record0, 0x0a, 1);
    write_u16_le(&mut record0, 0x0c, 1);
    write_u16_le(&mut record0, 0x0e, 7);
    write_u16_le(&mut record0, 0x16, (-3_i16) as u16);
    write_u16_le(&mut record0, 0x18, 4);
    write_u32_le(&mut record0, 0x1c, 0x1234);
    write_u32_le(&mut record1, 0, (pixel_base + 2) as u32);
    write_u32_le(&mut record1, 4, 3);
    write_u16_le(&mut record1, 8, 4);
    write_u16_le(&mut record1, 0x0a, 1);
    write_u16_le(&mut record1, 0x0c, 1);
    write_u32_le(&mut record1, 0x1c, 7);

    let bytes = build_modern(9, 2, 2, 0x20, &[record0, record1], &pixels);
    let container = SpriteContainer::parse(&bytes).expect("v9 sprite");
    let frame = container.frame(0).expect("frame");

    assert_eq!(container.version(), 9);
    assert_eq!(container.frames().len(), 2);
    assert_eq!(frame.data().format(), TextureFormat::Rgb555);
    assert_eq!(frame.advance(), 7);
    assert_eq!(frame.bearing_x(), -3);
    assert_eq!(frame.bearing_y(), 4);
    assert_eq!(frame.flags(), 0x1234);
    assert_eq!(frame.uv_rect(), SpriteUvRect::FULL);
    expect_pixels(&container, 0, Rgba8::opaque(255, 0, 0));
    assert_eq!(container.frame(1).expect("second").flags(), 7);
    expect_pixels(
        &container,
        1,
        Rgba8 {
            red: 7,
            green: 6,
            blue: 5,
            alpha: 8,
        },
    );
}

/// Asserts version 1 container rejection cases for magic, palette, dimensions and payload size.
fn assert_invalid_version_one_sprites() {
    expect_error(SpriteContainer::parse(b"LOOP"), LoopErrorKind::TooShort);
    expect_error(
        SpriteContainer::parse(b"NOPE\x01\x00\x00\x00"),
        LoopErrorKind::BadMagic,
    );
    expect_error(
        SpriteContainer::parse(b"LOOP\x02\x00\x00\x00"),
        LoopErrorKind::UnsupportedVersion,
    );

    let mut bad_palette = build_v1(1, 1, 2, &[0, 0]);

    write_u32_le(&mut bad_palette, 0x0c, 0x1c);
    expect_error(
        SpriteContainer::parse(&bad_palette),
        LoopErrorKind::UnsupportedPalette,
    );

    expect_error(
        SpriteContainer::parse(&build_v1(0, 1, 2, &[])),
        LoopErrorKind::InvalidDimensions,
    );
    expect_error(
        SpriteContainer::parse(&build_v1(2, 1, 2, &[0, 0, 0, 0])),
        LoopErrorKind::InvalidPayloadSize,
    );
}

#[test]
fn sprite_parser_rejects_malformed_and_unsupported_containers() {
    assert_invalid_version_one_sprites();

    let mut truncated = build_modern(9, 1, 2, 0x20, &[vec![0; 0x20]], &[]);

    write_u32_le(&mut truncated, 0x34 + 4, 2);
    write_u16_le(&mut truncated, 0x34 + 8, 2);
    write_u16_le(&mut truncated, 0x34 + 0x0a, 1);
    write_u16_le(&mut truncated, 0x34 + 0x0c, 1);
    write_u32_le(&mut truncated, 0x34, 0x74);
    expect_error(
        SpriteContainer::parse(&truncated),
        LoopErrorKind::InvalidPayloadSize,
    );

    let mut unsupported = build_modern(9, 1, 2, 0x20, &[vec![0; 0x20]], &[]);

    write_u32_le(&mut unsupported, 0x34 + 4, 67);
    write_u16_le(&mut unsupported, 0x34 + 0x0a, 1);
    write_u16_le(&mut unsupported, 0x34 + 0x0c, 1);
    expect_error(
        SpriteContainer::parse(&unsupported),
        LoopErrorKind::UnsupportedFormat,
    );
    expect_error(
        SpriteContainer::parse(&build_modern(7, 2, 3, 0x28, &[vec![0; 0x28]], &[])),
        LoopErrorKind::InvalidSpriteTable,
    );
}
