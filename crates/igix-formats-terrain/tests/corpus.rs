//! Opt-in retail-corpus tests for terrain control, geometry, grids and lightmaps.

use std::collections::BTreeSet;

use igix_formats_terrain::{
    BitmapGrid, HeightGrid, TerrainControlTree, TerrainGeometry, TerrainGeometryBlock,
    TerrainLightmaps,
};
use igix_test_support::{CorpusFiles, corpus_root};

fn level_terrain(level: &str, extension: &str) -> Vec<u8> {
    let root = corpus_root();

    std::fs::read(root.join(format!(
        "missions/location0/{level}/terrain/terrain.{extension}"
    )))
    .expect("read terrain corpus file")
}

/// Sums one per-block geometry measure across all geometry blocks.
fn geometry_block_total(
    geometry: &TerrainGeometry<'_>,
    measure: impl Fn(&TerrainGeometryBlock<'_>) -> usize,
) -> usize {
    geometry.blocks().iter().map(measure).sum()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_control_tree_and_geometry_match_measured_invariants() {
    let ctr_bytes = level_terrain("level1", "ctr");
    let cmd_bytes = level_terrain("level1", "cmd");
    let tree = TerrainControlTree::parse(&ctr_bytes).expect("valid level1 control tree");
    let geometry = TerrainGeometry::parse(&cmd_bytes).expect("valid level1 geometry");

    assert_eq!(tree.cells().len(), 11_022);
    assert_eq!(
        tree.cells()
            .iter()
            .filter(|cell| cell.active_mask() != 0)
            .count(),
        8_861
    );
    tree.validate_geometry(&geometry)
        .expect("every cell offset points to a block");
    assert_eq!(geometry.blocks().len(), 5_005);
    assert_eq!(
        geometry_block_total(&geometry, |block| block.triangles().len()),
        55_224
    );
    assert_eq!(
        geometry_block_total(&geometry, |block| block.vertices().len()),
        61_940
    );
    assert_eq!(
        geometry_block_total(&geometry, |block| block.group_b_count()),
        38_399
    );

    let offsets: BTreeSet<usize> = tree
        .cells()
        .iter()
        .map(|cell| cell.geometry_offset() as usize)
        .collect();

    assert_eq!(offsets.len(), 5_005);
    assert!(tree.root().is_active(4));
    assert!(!tree.root().is_active(0));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_bitmap_and_height_grids_match_measured_framing() {
    let bit_bytes = level_terrain("level1", "bit");
    let hmp_bytes = level_terrain("level1", "hmp");
    let bitmaps = BitmapGrid::parse(&bit_bytes).expect("valid bitmap grid");
    let heights = HeightGrid::parse(&hmp_bytes).expect("valid height grid");

    assert_eq!(bitmaps.trailing(), &[] as &[u8]);
    assert_eq!(
        bitmaps
            .entries()
            .iter()
            .filter(|entry| entry.count() != 0)
            .count(),
        52
    );
    assert_eq!(heights.trailing(), &[] as &[u8]);
    assert_eq!(
        heights
            .entries()
            .iter()
            .filter(|entry| entry.count() != 0)
            .count(),
        3
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_lightmap_chunks_match_measured_dimensions() {
    let lmp_bytes = level_terrain("level1", "lmp");
    let lightmaps = TerrainLightmaps::parse(&lmp_bytes).expect("valid lightmaps");

    assert_eq!(lightmaps.chunks().len(), 268);

    let mut dimensions = [0_usize; 4];

    for chunk in lightmaps.chunks() {
        let slot = match chunk.dimension() {
            16 => 0,
            32 => 1,
            64 => 2,
            128 => 3,
            other => panic!("unexpected lightmap dimension {other}"),
        };

        dimensions[slot] += 1;
    }

    assert_eq!(dimensions, [138, 79, 40, 11]);
}

/// Validates one location0 terrain family set and returns its level name.
fn verify_level_terrain(cmd_path: &std::path::Path) -> String {
    let parent = cmd_path.parent().expect("terrain directory");
    let level = parent
        .parent()
        .expect("level directory")
        .file_name()
        .expect("level name")
        .to_string_lossy()
        .into_owned();

    let cmd_bytes = std::fs::read(cmd_path).expect("read level geometry");
    let bit_bytes = std::fs::read(parent.join("terrain.bit")).expect("read bitmap grid");
    let lmp_bytes = std::fs::read(parent.join("terrain.lmp")).expect("read lightmaps");
    let geometry =
        TerrainGeometry::parse(&cmd_bytes).unwrap_or_else(|error| panic!("{level}.cmd: {error}"));
    let bitmaps =
        BitmapGrid::parse(&bit_bytes).unwrap_or_else(|error| panic!("{level}.bit: {error}"));
    let lightmaps =
        TerrainLightmaps::parse(&lmp_bytes).unwrap_or_else(|error| panic!("{level}.lmp: {error}"));

    assert!(!geometry.blocks().is_empty(), "{level}.cmd");
    assert_eq!(bitmaps.entries().len(), 256, "{level}.bit");
    assert!(!lightmaps.chunks().is_empty(), "{level}.lmp");

    let hmp_path = parent.join("terrain.hmp");

    if hmp_path.exists() {
        let hmp_bytes = std::fs::read(hmp_path).expect("read height grid");
        let heights =
            HeightGrid::parse(&hmp_bytes).unwrap_or_else(|error| panic!("{level}.hmp: {error}"));

        assert_eq!(heights.entries().len(), 256, "{level}.hmp");
    }

    if level != "level14" {
        let ctr_bytes = std::fs::read(parent.join("terrain.ctr")).expect("read control tree");
        let tree = TerrainControlTree::parse(&ctr_bytes)
            .unwrap_or_else(|error| panic!("{level}.ctr: {error}"));

        tree.validate_geometry(&geometry)
            .unwrap_or_else(|error| panic!("{level}.ctr: {error}"));
    }

    level
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn location0_levels_parse_all_supported_terrain_families() {
    let files = CorpusFiles::with_extension("cmd");
    let mut levels_seen = BTreeSet::new();

    for path in files.files() {
        if !path.ends_with("terrain/terrain.cmd") {
            continue;
        }

        levels_seen.insert(verify_level_terrain(path));
    }

    assert_eq!(levels_seen.len(), 14);
}
