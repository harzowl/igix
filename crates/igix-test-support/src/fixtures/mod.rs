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
pub use texture::{FixtureBgra8, build_loop_v11_argb, build_loop_v11_rgb555, build_terrain_atlas};

use crate::{IlffArchiveEntry, build_ilff_archive};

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

/// One logical fixture path paired with its synthetic file contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureFile {
    /// Logical path relative to the data root.
    pub path: String,

    /// Synthetic file bytes written at the logical path.
    pub bytes: Vec<u8>,
}

impl FixtureFile {
    /// Creates one fixture file from its logical path and contents.
    #[must_use]
    pub fn new(path: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            path: path.into(),
            bytes,
        }
    }
}

/// Builds the complete synthetic data-root file map for world tests.
///
/// The archive, mapping, texture and terrain fixtures together form a valid
/// static level1-shaped data root with one shared model and one terrain cell.
#[must_use]
pub fn synthetic_world_files() -> Vec<FixtureFile> {
    let model = build_rigid_model();
    let texture = build_loop_v11_rgb555(2, 2);
    let model_archive = build_ilff_archive(&[IlffArchiveEntry::new(
        "LOCAL:models/prop.mef",
        b"BODY",
        &model,
    )]);
    let texture_archive = build_ilff_archive(&[IlffArchiveEntry::new(
        "LOCAL:textures/tex_a.tex",
        b"BODY",
        &texture,
    )]);
    let level_mtp = build_mtp_package("prop", &["tex_a"]);
    let common_mtp = build_mtp_package("prop", &["tex_missing"]);
    let sky_texture = build_loop_v11_argb(
        1,
        1,
        FixtureBgra8 {
            blue: 10,
            green: 20,
            red: 30,
            alpha: 128,
        },
    );
    let mut files = vec![
        FixtureFile::new(MODEL_PATH, model_archive),
        FixtureFile::new(TEXTURE_PATH, texture_archive),
        FixtureFile::new(COMMON_MODEL_PATH, build_ilff_archive(&[])),
        FixtureFile::new(COMMON_TEXTURE_PATH, build_ilff_archive(&[])),
        FixtureFile::new("missions/location0/level1/level1.mtp", level_mtp),
        FixtureFile::new("missions/location0/common/location0.mtp", common_mtp),
        FixtureFile::new(SKY_TEXTURE_PATH, sky_texture),
    ];

    files.extend(terrain_fixture_files());

    files
}

/// Builds the synthetic terrain file fixtures referenced by the world tests.
fn terrain_fixture_files() -> Vec<FixtureFile> {
    vec![
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.ctr",
            build_terrain_control(),
        ),
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.cmd",
            build_terrain_geometry(),
        ),
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.bit",
            build_bitmap_grid(),
        ),
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.hmp",
            build_height_grid(),
        ),
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.lmp",
            build_lightmap_file(),
        ),
        FixtureFile::new(
            "missions/location0/level1/terrain/terrain.tex",
            build_terrain_atlas(),
        ),
    ]
}

/// Replaces one fixture file by logical path or appends it when absent.
pub fn replace_file(files: &mut Vec<FixtureFile>, path: &str, bytes: Vec<u8>) {
    if let Some(existing) = files.iter_mut().find(|file| file.path == path) {
        existing.bytes = bytes;
    } else {
        files.push(FixtureFile::new(path, bytes));
    }
}

/// Removes one fixture file by logical path when present.
pub fn remove_file(files: &mut Vec<FixtureFile>, path: &str) {
    files.retain(|file| file.path != path);
}
