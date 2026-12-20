//! Deterministic hostile-input coverage for LOOP parsers.

use igix_formats_loop::{LoopTexture, SpriteContainer};
use igix_test_support::fixtures::{build_loop_v11_rgb555, build_terrain_atlas};
use igix_test_support::hostile::hostile_samples;

#[test]
fn hostile_loop_inputs_never_panic() {
    for seed in [build_loop_v11_rgb555(2, 2), build_terrain_atlas()] {
        for sample in hostile_samples(&seed) {
            let result = LoopTexture::parse(&sample.bytes);

            if sample.truncated {
                assert!(result.is_err());
            }
        }
    }
}

#[test]
fn hostile_sprite_inputs_never_panic() {
    let mut seed = vec![0_u8; 0x1e];

    seed[0..4].copy_from_slice(b"LOOP");
    seed[4] = 1;
    seed[0x16..0x18].copy_from_slice(&2_u16.to_le_bytes());
    seed[0x18..0x1a].copy_from_slice(&1_u16.to_le_bytes());
    seed[0x1a..0x1c].copy_from_slice(&1_u16.to_le_bytes());

    for sample in hostile_samples(&seed) {
        let result = SpriteContainer::parse(&sample.bytes);

        if sample.truncated {
            assert!(result.is_err());
        }
    }
}
