//! Deterministic hostile-input coverage for LOOP parsers.

use igix_formats_loop::LoopTexture;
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
