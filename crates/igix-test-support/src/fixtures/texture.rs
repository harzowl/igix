//! Synthetic LOOP v11 texture and terrain-atlas builders.

use super::{put16, put32};

/// Stored BGRA display pixel repeated across a synthetic LOOP texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureBgra8 {
    /// Blue channel value stored in texel byte 0.
    pub blue: u8,

    /// Green channel value stored in texel byte 1.
    pub green: u8,

    /// Red channel value stored in texel byte 2.
    pub red: u8,

    /// Alpha channel value stored in texel byte 3.
    pub alpha: u8,
}

/// Builds a LOOP v11 header for one texture format and dimensions.
fn texture_header(format: u32, width: u16, height: u16, texel_bytes: u16) -> Vec<u8> {
    let mut raw = vec![0_u8; 32];

    raw[0..4].copy_from_slice(b"LOOP");

    for (offset, value) in [(4, 11), (8, format)] {
        put32(&mut raw, offset, value);
    }

    for (offset, value) in [
        (20, 5),
        (22, width),
        (24, height),
        (26, width),
        (28, height),
        (30, texel_bytes),
    ] {
        put16(&mut raw, offset, value);
    }

    raw
}

/// Builds a LOOP v11 RGB555 texture filled with one opaque red value.
#[must_use]
pub fn build_loop_v11_rgb555(width: u16, height: u16) -> Vec<u8> {
    let mut raw = texture_header(2, width, height, 2);
    let texels = usize::from(width) * usize::from(height);

    for _ in 0..texels {
        raw.extend_from_slice(&0x7c00_u16.to_le_bytes());
    }

    raw
}

/// Builds a LOOP v11 ARGB texture filled with one repeated display pixel.
#[must_use]
pub fn build_loop_v11_argb(width: u16, height: u16, pixel: FixtureBgra8) -> Vec<u8> {
    let mut raw = texture_header(3, width, height, 4);
    let texels = usize::from(width) * usize::from(height);
    let stored = [pixel.blue, pixel.green, pixel.red, pixel.alpha];

    for _ in 0..texels {
        raw.extend_from_slice(&stored);
    }

    raw
}

/// Builds a one-block LOOP v9 terrain atlas with a 128x128 RGB555 block.
#[must_use]
pub fn build_terrain_atlas() -> Vec<u8> {
    let mut raw = vec![0_u8; 0x5c];

    raw[0..4].copy_from_slice(b"LOOP");

    for (offset, value) in [
        (4, 9_u32),
        (0x1c, 0x5c),
        (0x20, 1),
        (0x28, 2),
        (0x2c, 2),
        (0x30, 2),
        (0x34, 0x54),
        (0x38, 2),
    ] {
        put32(&mut raw, offset, value);
    }

    for (offset, value) in [(0x3c, 4_u16), (0x3e, 2), (0x40, 2)] {
        put16(&mut raw, offset, value);
    }

    for index in 0..4 {
        let offset = 0x54 + index * 2;

        raw[offset..offset + 2].copy_from_slice(&0x03e0_u16.to_le_bytes());
    }

    raw
}
