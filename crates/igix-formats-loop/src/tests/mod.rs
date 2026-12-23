//! Unit tests for LOOP texture, terrain-atlas and sprite parsing.

mod sprites;

use igix_test_support::{write_u16_le, write_u32_le};

use super::{
    LoopError, LoopErrorKind, LoopTexture, Rgba8, TerrainAtlas, TextureDataView, TextureFormat,
    TextureModern,
};

fn build_texture11(
    format_code: u32,
    width: u16,
    height: u16,
    pixels: &[u8],
    remainder: &[u8],
) -> Vec<u8> {
    let bpp: u16 = if format_code == 2 || format_code == 5 {
        2
    } else {
        4
    };
    let mut bytes = vec![0_u8; 32];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 11);
    write_u32_le(&mut bytes, 8, format_code);
    write_u16_le(&mut bytes, 20, 5);
    write_u16_le(&mut bytes, 22, width);
    write_u16_le(&mut bytes, 24, height);
    write_u16_le(&mut bytes, 26, width);
    write_u16_le(&mut bytes, 28, height);
    write_u16_le(&mut bytes, 30, bpp);
    bytes.extend_from_slice(pixels);
    bytes.extend_from_slice(remainder);

    bytes
}

fn build_legacy(width: u16, height: u16, format_code: u16, pixels: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 24];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 2);
    write_u16_le(&mut bytes, 16, width * 2);
    write_u16_le(&mut bytes, 18, height);
    write_u16_le(&mut bytes, 20, width);
    write_u16_le(&mut bytes, 22, format_code);
    bytes.extend_from_slice(pixels);

    bytes
}

fn build_atlas(blocks: &[(&[u8], u16, u16)], trailer: &[u8]) -> Vec<u8> {
    let count = blocks.len();
    let table_end = 0x34 + count * 0x20;
    let pixel_bytes: usize = blocks.iter().map(|(pixels, _, _)| pixels.len()).sum();
    let trailer_offset = table_end + pixel_bytes;
    let mut bytes = vec![0_u8; trailer_offset];
    let mut pixel_offset = table_end;

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 9);
    write_u32_le(&mut bytes, 0x1c, trailer_offset as u32);
    write_u32_le(&mut bytes, 0x20, count as u32);

    for (index, (pixels, width, height)) in blocks.iter().enumerate() {
        let record = 0x34 + index * 0x20;

        write_u32_le(&mut bytes, record, pixel_offset as u32);
        write_u32_le(&mut bytes, record + 4, 2);
        write_u16_le(&mut bytes, record + 8, width * 2);
        write_u16_le(&mut bytes, record + 10, *width);
        write_u16_le(&mut bytes, record + 12, *height);
        bytes[pixel_offset..pixel_offset + pixels.len()].copy_from_slice(pixels);
        pixel_offset += pixels.len();
    }

    bytes.extend_from_slice(trailer);

    bytes
}

fn expect_error<T>(result: Result<T, LoopError>, expected: LoopErrorKind) {
    match result {
        Ok(_) => panic!("expected LOOP error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

fn mutate16(bytes: &[u8], offset: usize, value: u16) -> Vec<u8> {
    let mut copy = bytes.to_vec();

    write_u16_le(&mut copy, offset, value);

    copy
}

fn mutate32(bytes: &[u8], offset: usize, value: u32) -> Vec<u8> {
    let mut copy = bytes.to_vec();

    write_u32_le(&mut copy, offset, value);

    copy
}

fn rgb_test_pixels() -> Vec<Rgba8> {
    vec![
        Rgba8::opaque(255, 0, 0),
        Rgba8::opaque(0, 255, 0),
        Rgba8::opaque(0, 0, 255),
    ]
}

#[test]
fn version_eleven_decodes_rgb555_top_bit_as_alpha() {
    let pixels = [0x00, 0xfc, 0xe0, 0x83, 0x1f, 0x80, 0x00, 0x7c];
    let bytes = build_texture11(2, 4, 1, &pixels, &[]);
    let texture = TextureModern::parse(&bytes).expect("rgb555");

    assert_eq!(texture.data().format(), TextureFormat::Rgb555);
    assert_eq!(texture.data().width(), 4);

    let mut expected = rgb_test_pixels();

    expected.push(Rgba8 {
        red: 255,
        green: 0,
        blue: 0,
        alpha: 0,
    });

    assert_eq!(texture.data().decode_pixels(), expected);
}

#[test]
fn version_eleven_decodes_bgra_alpha_and_rgb565() {
    let argb_bytes = build_texture11(3, 1, 1, &[1, 2, 3, 4], &[]);
    let argb = TextureModern::parse(&argb_bytes).expect("argb");

    assert_eq!(
        argb.data().decode_pixels(),
        vec![Rgba8 {
            red: 3,
            green: 2,
            blue: 1,
            alpha: 4,
        }]
    );

    let rgb565_bytes = build_texture11(5, 3, 1, &[0x00, 0xf8, 0xe0, 0x07, 0x1f, 0x00], &[]);
    let rgb565 = TextureModern::parse(&rgb565_bytes).expect("rgb565");

    assert_eq!(rgb565.data().format(), TextureFormat::Rgb565);
    assert_eq!(rgb565.data().decode_pixels(), rgb_test_pixels());
}

#[test]
fn version_eleven_format_67_keeps_rectangular_mip_chain_and_trailing() {
    let pixels = vec![0_u8; 4 * 2 * 4];
    let mip_chain = vec![7_u8; 8];
    let trailing = [9_u8, 8, 7];

    let mut remainder = mip_chain.clone();

    remainder.extend_from_slice(&trailing);

    let bytes = build_texture11(67, 4, 2, &pixels, &remainder);
    let texture = TextureModern::parse(&bytes).expect("format 67");

    assert_eq!(texture.data().format(), TextureFormat::Argb8888WithMips);
    assert_eq!(texture.data().mip_chain(), mip_chain.as_slice());
    assert_eq!(texture.data().trailing(), &trailing);
    expect_error(
        TextureModern::parse(&build_texture11(67, 4, 2, &pixels, &[0; 7])),
        LoopErrorKind::InvalidMipChain,
    );
}

#[test]
fn version_eleven_rejects_bad_headers_and_payloads() {
    let valid = build_texture11(2, 1, 1, &[0; 2], &[]);

    expect_error(
        TextureModern::parse(&mutate32(&valid, 8, 99)),
        LoopErrorKind::UnsupportedFormat,
    );
    expect_error(
        TextureModern::parse(&mutate16(&valid, 22, 0)),
        LoopErrorKind::InvalidDimensions,
    );
    expect_error(
        TextureModern::parse(&mutate16(&valid, 26, 2)),
        LoopErrorKind::InvalidDimensions,
    );
    expect_error(
        TextureModern::parse(&mutate16(&valid, 30, 4)),
        LoopErrorKind::InvalidPayloadSize,
    );
    expect_error(
        TextureModern::parse(&build_texture11(2, 2, 2, &[0; 7], &[])),
        LoopErrorKind::InvalidPayloadSize,
    );
}

#[test]
fn legacy_version_two_decodes_rgb555() {
    let bytes = build_legacy(2, 1, 2, &[0x00, 0xfc, 0xe0, 0x03]);

    match LoopTexture::parse(&bytes).expect("legacy") {
        LoopTexture::Legacy { texture } => {
            assert_eq!(texture.data().width(), 2);
            assert_eq!(texture.data().height(), 1);
            assert_eq!(texture.data().format(), TextureFormat::Rgb555);
            assert_eq!(
                texture.data().decode_pixels(),
                vec![
                    Rgba8::opaque(255, 0, 0),
                    Rgba8 {
                        red: 0,
                        green: 255,
                        blue: 0,
                        alpha: 0,
                    }
                ]
            );
        }
        _ => panic!("expected legacy variant"),
    }

    expect_error(
        LoopTexture::parse(&build_legacy(1, 1, 99, &[0; 2])),
        LoopErrorKind::UnsupportedFormat,
    );
    expect_error(
        LoopTexture::parse(&build_legacy(2, 2, 2, &[0; 7])),
        LoopErrorKind::InvalidPayloadSize,
    );
}

#[test]
fn version_nine_parses_atlas_blocks_and_trailer() {
    let trailer = b"LOOP\x06\x00\x00\x00\xaa\xbb";
    let bytes = build_atlas(
        &[(&[0x00, 0xfc, 0xe0, 0x83], 2, 1), (&[0x1f, 0x80], 1, 1)],
        trailer,
    );
    let atlas = TerrainAtlas::parse(&bytes).expect("terrain atlas");

    assert_eq!(atlas.blocks().len(), 2);
    assert_eq!(atlas.blocks()[0].index(), 0);
    assert_eq!(atlas.blocks()[0].data().width(), 2);
    assert_eq!(atlas.blocks()[1].pixel_offset(), 0x34 + 0x40 + 4);
    assert_eq!(atlas.blocks()[0].data().decode_pixels().len(), 2);
    assert_eq!(atlas.trailer(), trailer);
}

#[test]
fn version_nine_rejects_bad_tables_trailers_and_blocks() {
    let pixels = [0_u8; 2];
    let trailer = b"LOOP\x06\x00\x00\x00";
    let valid = build_atlas(&[(&pixels, 1, 1)], trailer);

    expect_error(
        TerrainAtlas::parse(&mutate32(&valid, 0x1c, 0x40)),
        LoopErrorKind::InvalidBlockTable,
    );
    expect_error(
        TerrainAtlas::parse(&build_atlas(&[(&pixels, 1, 1)], b"LOOP\x05\x00\x00\x00")),
        LoopErrorKind::InvalidTrailer,
    );
    expect_error(
        TerrainAtlas::parse(&mutate16(&valid, 0x34 + 8, 1)),
        LoopErrorKind::InvalidBlockData,
    );
    expect_error(
        TerrainAtlas::parse(&mutate32(&valid, 0x34, 0x100)),
        LoopErrorKind::InvalidBlockData,
    );
    expect_error(
        TerrainAtlas::parse(&mutate32(&valid, 0x34 + 4, 67)),
        LoopErrorKind::UnsupportedFormat,
    );
}

#[test]
fn dispatcher_rejects_bad_magic_version_and_short_input() {
    expect_error(LoopTexture::parse(b"LO"), LoopErrorKind::TooShort);
    expect_error(
        LoopTexture::parse(b"NOPE\x00\x00\x00\x00"),
        LoopErrorKind::BadMagic,
    );
    expect_error(
        LoopTexture::parse(b"LOOP\x0b\x00\x00"),
        LoopErrorKind::TooShort,
    );
    expect_error(
        LoopTexture::parse(b"LOOP\x63\x00\x00\x00"),
        LoopErrorKind::UnsupportedVersion,
    );
}
