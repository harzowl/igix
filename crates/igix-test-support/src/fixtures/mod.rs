//! Shared synthetic fixture builders for data roots and format parsers.
//!
//! Fixtures are deterministic, contain no game assets and use logical mission
//! paths relative to a temporary data root. Callers write returned file maps
//! into their own temporary directories.

mod model;
mod mtp;
mod terrain;
mod texture;

pub use model::{build_rigid_model, build_skinned_empty_model, build_skinned_model};
pub use mtp::build_mtp_package;
pub use terrain::{
    build_bitmap_grid, build_height_grid, build_lightmap_file, build_terrain_control,
    build_terrain_geometry,
};
pub use texture::{build_loop_v11_argb, build_loop_v11_rgb555, build_terrain_atlas};

use crate::build_ilff_archive;

/// Logical path of the synthetic level model archive.
pub const MODEL_PATH: &str = "missions/location0/level1/models/level1.res";

/// Logical path of the synthetic level texture archive.
pub const TEXTURE_PATH: &str = "missions/location0/level1/textures/level1.res";

/// Logical path of the synthetic common model archive.
pub const COMMON_MODEL_PATH: &str = "missions/location0/common/models/location0.res";

/// Logical path of the synthetic common texture archive.
pub const COMMON_TEXTURE_PATH: &str = "missions/location0/common/textures/location0.res";

/// Logical path of the synthetic sky texture in the data root.
pub const SKY_TEXTURE_PATH: &str = "missions/location0/common/textures/sky_layer1.tex";

/// Writes a little-endian `u16` into a synthetic fixture buffer.
pub(super) fn put16(target: &mut [u8], offset: usize, value: u16) {
    target[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

/// Writes a little-endian `u32` into a synthetic fixture buffer.
pub(super) fn put32(target: &mut [u8], offset: usize, value: u32) {
    target[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Writes a little-endian `f32` bit pattern into a synthetic fixture buffer.
pub(super) fn put_f32(target: &mut [u8], offset: usize, value: f32) {
    put32(target, offset, value.to_bits());
}

/// Appends a big-endian `u32` to a synthetic fixture buffer.
pub(super) fn put_be32(target: &mut Vec<u8>, value: u32) {
    target.extend_from_slice(&value.to_be_bytes());
}

/// Builds the complete synthetic data-root file map for world tests.
///
/// The archive, mapping, texture and terrain fixtures together form a valid
/// static level1-shaped data root with one shared model and one terrain cell.
#[must_use]
pub fn synthetic_world_files() -> Vec<(String, Vec<u8>)> {
    let model = build_rigid_model();
    let texture = build_loop_v11_rgb555(2, 2);
    let model_archive = build_ilff_archive(&[("LOCAL:models/prop.mef", b"BODY", &model)]);
    let texture_archive = build_ilff_archive(&[("LOCAL:textures/tex_a.tex", b"BODY", &texture)]);
    let level_mtp = build_mtp_package("prop", &["tex_a"]);
    let common_mtp = build_mtp_package("prop", &["tex_missing"]);
    let sky_texture = build_loop_v11_argb(1, 1, [10, 20, 30, 128]);
    let mut files = Vec::new();

    for (path, bytes) in [
        (MODEL_PATH, model_archive),
        (TEXTURE_PATH, texture_archive),
        (COMMON_MODEL_PATH, build_ilff_archive(&[])),
        (COMMON_TEXTURE_PATH, build_ilff_archive(&[])),
        ("missions/location0/level1/level1.mtp", level_mtp),
        ("missions/location0/common/location0.mtp", common_mtp),
        (SKY_TEXTURE_PATH, sky_texture),
        (
            "missions/location0/level1/terrain/terrain.ctr",
            build_terrain_control(),
        ),
        (
            "missions/location0/level1/terrain/terrain.cmd",
            build_terrain_geometry(),
        ),
        (
            "missions/location0/level1/terrain/terrain.bit",
            build_bitmap_grid(),
        ),
        (
            "missions/location0/level1/terrain/terrain.hmp",
            build_height_grid(),
        ),
        (
            "missions/location0/level1/terrain/terrain.lmp",
            build_lightmap_file(),
        ),
        (
            "missions/location0/level1/terrain/terrain.tex",
            build_terrain_atlas(),
        ),
    ] {
        files.push((path.to_owned(), bytes));
    }

    files
}

/// Replaces one fixture file by logical path or appends it when absent.
pub fn replace_file(files: &mut Vec<(String, Vec<u8>)>, path: &str, bytes: Vec<u8>) {
    if let Some((_, existing)) = files.iter_mut().find(|(name, _)| name == path) {
        *existing = bytes;
    } else {
        files.push((path.to_owned(), bytes));
    }
}

/// Removes one fixture file by logical path when present.
pub fn remove_file(files: &mut Vec<(String, Vec<u8>)>, path: &str) {
    files.retain(|(name, _)| name != path);
}
