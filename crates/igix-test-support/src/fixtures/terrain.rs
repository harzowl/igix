//! Synthetic terrain control, geometry, grid and lightmap builders.

use super::put_word;

/// Builds a minimal camera-centred terrain control chain ending at depth seven.
#[must_use]
pub fn build_terrain_control() -> Vec<u8> {
    const CELL_SIZE: usize = 32;
    const ACTIVE_MASK_OFFSET: usize = 24;

    let mut raw = vec![0_u8; CELL_SIZE * 9];
    let slots = [7_usize, 0, 0, 0, 0, 0, 0];

    for (depth, slot) in slots.iter().enumerate() {
        let base = (depth + 1) * CELL_SIZE;
        let child = u16::try_from(depth + 2).expect("chain child index");

        raw[base + slot * 2..base + slot * 2 + 2].copy_from_slice(&child.to_le_bytes());
        raw[base + ACTIVE_MASK_OFFSET] = 1_u8 << slot;
    }

    raw
}

/// Packs one terrain vertex coordinate triple and selector pair.
fn pack_terrain_vertex(x: i8, y: i8, z: i8, selector_a: u8, selector_b: u8) -> u32 {
    let parts = [
        (i16::from(x) + 24) as u32,
        (i16::from(y) + 24) as u32,
        (i16::from(z) + 24) as u32,
    ];

    (parts[0] << 26)
        | (parts[1] << 20)
        | (parts[2] << 14)
        | (u32::from(selector_b) << 8)
        | (u32::from(selector_a) << 6)
}

/// Builds one triangle terrain geometry block with three vertices.
#[must_use]
pub fn build_terrain_geometry() -> Vec<u8> {
    let mut raw = Vec::new();

    for value in [1_i16, 4, 3, 0] {
        raw.extend_from_slice(&value.to_le_bytes());
    }

    raw.extend_from_slice(&u32::from_le_bytes([0, 1, 2, 0xe0]).to_le_bytes());

    for vertex in [
        pack_terrain_vertex(0, 0, 0, 0, 0),
        pack_terrain_vertex(1, 0, 0, 0, 0),
        pack_terrain_vertex(0, 1, 0, 1, 2),
    ] {
        raw.extend_from_slice(&vertex.to_le_bytes());
    }

    raw
}

/// Builds a synthetic .bit grid table with one 32-sample mask payload.
#[must_use]
pub fn build_bitmap_grid() -> Vec<u8> {
    let mut raw = vec![0_u8; 0xc00];

    put_word(&mut raw, 2 * 12 + 8, 32);
    raw.extend_from_slice(&[0xff; 128]);

    raw
}

/// Builds a synthetic .hmp height grid table with a 33x33 byte payload.
#[must_use]
pub fn build_height_grid() -> Vec<u8> {
    let mut raw = vec![0_u8; 0xc00];

    put_word(&mut raw, 8, 32);
    raw.extend_from_slice(&[0x40; 33 * 33]);

    raw
}

/// Builds a synthetic .lmp file containing one 16x16 indexed chunk.
#[must_use]
pub fn build_lightmap_file() -> Vec<u8> {
    let mut raw = 16_u32.to_le_bytes().to_vec();

    raw.extend_from_slice(&[1; 16 * 16]);

    raw
}
