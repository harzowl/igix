//! Deterministic hostile-input coverage for terrain format parsers.

use igix_formats_terrain::{
    BitmapGrid, HeightGrid, TerrainControlTree, TerrainGeometry, TerrainLightmaps,
};
use igix_test_support::fixtures::{
    build_bitmap_grid, build_height_grid, build_lightmap_file, build_terrain_control,
    build_terrain_geometry,
};
use igix_test_support::hostile::hostile_samples;

type ParserCheck = fn(&[u8]) -> bool;

fn assert_hostile_behavior(seed: &[u8], parse: impl Fn(&[u8]) -> bool) {
    for sample in hostile_samples(seed) {
        let accepted = parse(&sample.bytes);

        if sample.truncated && !sample.bytes.is_empty() {
            assert!(!accepted);
        }
    }
}

#[test]
fn hostile_terrain_inputs_never_panic() {
    let cases: [(Vec<u8>, ParserCheck); 5] = [
        (build_terrain_control(), |bytes| {
            TerrainControlTree::parse(bytes).is_ok()
        }),
        (build_terrain_geometry(), |bytes| {
            TerrainGeometry::parse(bytes).is_ok()
        }),
        (build_bitmap_grid(), |bytes| {
            BitmapGrid::parse(bytes).is_ok()
        }),
        (build_height_grid(), |bytes| {
            HeightGrid::parse(bytes).is_ok()
        }),
        (build_lightmap_file(), |bytes| {
            TerrainLightmaps::parse(bytes).is_ok()
        }),
    ];

    for (seed, parse) in cases {
        assert_hostile_behavior(&seed, parse);
    }
}
