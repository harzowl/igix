//! Synthetic tests for authored effect sprite, decal and snow art loading.

use std::fs;

use igix_assets::DataRoot;
use igix_test_support::fixtures::{FixtureBgra8, build_loop_v11_argb};
use igix_test_support::{IlffArchiveEntry, build_ilff_archive, write_u16_le, write_u32_le};
use tempfile::TempDir;

use crate::effect_art::EffectArtScene;

/// Writes a minimal data root containing sprite and texture effect archives.
fn effect_root() -> (TempDir, DataRoot) {
    let temp = TempDir::new().expect("temp root");
    let base = temp.path().join("root");
    let (sprites, textures) = effect_archives();

    write_file(&base, "missions/.keep", &[]);
    write_file(&base, "common/sprites/sprites.res", &sprites);
    write_file(&base, "common/textures/textures.res", &textures);

    let root = DataRoot::open(&base).expect("data root");

    (temp, root)
}

/// Builds fixture sprite and texture archives for effect art tests.
fn effect_archives() -> (Vec<u8>, Vec<u8>) {
    let sprites = build_ilff_archive(&[
        IlffArchiveEntry::new(
            "LOCAL:common/sprites/blood1.spr",
            b"BODY",
            &build_animated_sprite(),
        ),
        IlffArchiveEntry::new(
            "LOCAL:common/sprites/smoke1.spr",
            b"BODY",
            &build_single_sprite(),
        ),
    ]);
    let textures = build_ilff_archive(&[
        IlffArchiveEntry::new(
            "LOCAL:common/textures/snow.tex",
            b"BODY",
            &build_loop_v11_argb(
                2,
                2,
                FixtureBgra8 {
                    blue: 20,
                    green: 40,
                    red: 60,
                    alpha: 255,
                },
            ),
        ),
        IlffArchiveEntry::new(
            "LOCAL:common/textures/bullethole_concrete.tex",
            b"BODY",
            &build_loop_v11_argb(
                1,
                1,
                FixtureBgra8 {
                    blue: 80,
                    green: 90,
                    red: 100,
                    alpha: 255,
                },
            ),
        ),
    ]);

    (sprites, textures)
}

/// Writes one relative fixture file below the temporary data root.
fn write_file(base: &std::path::Path, relative: &str, bytes: &[u8]) {
    let target = base.join(relative);

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).expect("fixture parent");
    }

    fs::write(target, bytes).expect("fixture write");
}

/// Builds one synthetic LOOP v1 sprite with a single RGB555 pixel.
fn build_single_sprite() -> Vec<u8> {
    let header_bytes = 28_usize;
    let mut sprite = vec![0_u8; header_bytes];

    sprite[0..4].copy_from_slice(b"LOOP");
    write_u16_le(&mut sprite, 0x1a, 1);
    write_u16_le(&mut sprite, 0x18, 1);
    write_u16_le(&mut sprite, 0x16, 2);
    write_u32_le(&mut sprite, 4, 1);
    sprite.extend_from_slice(&0x801f_u16.to_le_bytes());

    sprite
}

/// Builds one synthetic LOOP v7 sprite with two 1x1 BGRA frames.
fn build_animated_sprite() -> Vec<u8> {
    let table_end = 0x34 + 2 * 0x28;
    let mut bytes = vec![0_u8; table_end + 8];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 7);
    write_u16_le(&mut bytes, 0x12, 0x40);
    write_u32_le(&mut bytes, 0x20, 2);
    write_u32_le(&mut bytes, 0x28, 1);
    write_u32_le(&mut bytes, 0x2c, 1);
    write_u32_le(&mut bytes, 0x30, 3);

    for index in 0..2 {
        let offset = 0x34 + index * 0x28;

        write_u32_le(&mut bytes, offset, (table_end + index * 4) as u32);
        write_u32_le(&mut bytes, offset + 4, 4);
        write_u32_le(&mut bytes, offset + 8, 1);
        write_u32_le(&mut bytes, offset + 0x0c, 1);
        write_u32_le(&mut bytes, offset + 0x10, (index as u32) + 2);
    }

    bytes[table_end..].copy_from_slice(&[10, 20, 30, 40, 1, 2, 3, 4]);

    bytes
}

#[test]
fn loads_effect_sprite_frames_and_snow_texture_from_archives() {
    let (_temp, root) = effect_root();
    let scene = EffectArtScene::load(&root, None);

    assert_eq!(scene.sprites.len(), 2);
    assert!(scene.has_sprites());

    let blood = scene.sprite("blood1.spr").expect("blood sprite");

    assert_eq!(blood.frames.len(), 2);
    assert_eq!(blood.texture.width, 2);
    assert_eq!(blood.texture.height, 1);
    assert_eq!(blood.frames[0].width, 1);
    assert!((blood.frames[0].min_u - 0.0).abs() < 1.0e-6);
    assert!((blood.frames[1].max_u - 1.0).abs() < 1.0e-6);
    assert_eq!(
        blood.texture.pixel(0, 0).expect("first frame pixel").red,
        30
    );
    assert_eq!(
        blood.texture.pixel(1, 0).expect("second frame pixel").red,
        3
    );

    let smoke = scene.sprite("smoke1.spr").expect("smoke sprite");

    assert_eq!(smoke.frames.len(), 1);
    assert_eq!(smoke.texture.pixel(0, 0).expect("smoke pixel").blue, 255);

    let snow = scene.snow.as_ref().expect("snow texture");

    assert_eq!(snow.name, "snow.tex");
    assert_eq!(snow.width, 2);
    assert_eq!(snow.height, 2);

    let pixel = snow.pixel(1, 1).expect("snow pixel");

    assert_eq!(pixel.red, 60);
    assert_eq!(pixel.blue, 20);
}

#[test]
fn missing_effect_archives_return_empty_art_without_failing_world_assembly() {
    let temp = TempDir::new().expect("temp root");
    let base = temp.path().join("root");

    write_file(&base, "missions/.keep", &[]);

    let root = DataRoot::open(&base).expect("data root");
    let scene = EffectArtScene::load(&root, None);

    assert!(!scene.has_sprites());
    assert!(scene.sprites.is_empty());
    assert!(scene.decals.is_empty());
    assert!(scene.snow.is_none());
}
