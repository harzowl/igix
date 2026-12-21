//! Synthetic terrain cell, mesh and table assertion helpers.

use super::super::*;

pub(crate) fn assert_terrain_cells(scene: &WorldScene) {
    let terrain = &scene.geometry.terrain;
    let cell = &terrain.geometry.cells[8];

    assert_cell_tree(terrain, cell);
    assert_terrain_cell_counters(scene, terrain);
}

/// Asserts the synthetic control-tree cell ownership and transform fields.
fn assert_cell_tree(terrain: &igix_world::TerrainScene, cell: &igix_world::TerrainCell) {
    assert_eq!(terrain.geometry.cells.len(), 9);
    assert_eq!(terrain.geometry.cells[0].index, 0);
    assert!(!terrain.geometry.cells[0].leaf);
    assert_eq!(cell.index, 8);
    assert_eq!(cell.parent, Some(7));
    assert_eq!(cell.level, 7);
    assert_eq!(cell.orientation, 0);
    assert!(cell.leaf);
    assert!(approx_position(
        cell.center_local,
        (2047.0, 2045.0, -2050.0)
    ));
    assert!(approx(cell.half_extent, 2048.0));
}

/// Asserts synthetic terrain cell and mesh group counters.
fn assert_terrain_cell_counters(scene: &WorldScene, terrain: &igix_world::TerrainScene) {
    let stats = scene.presentation.stats.world_terrain;

    assert_eq!(stats.terrain_cell_count, 9);
    assert_eq!(stats.terrain_leaf_count, 1);
    assert_eq!(stats.terrain_geometry_block_count, 1);
    assert_eq!(stats.terrain_triangle_count, 1);
    assert_eq!(stats.terrain_vertex_count, 3);
    assert_eq!(stats.terrain_group_b_vertex_count, 0);
    assert_eq!(terrain.geometry.mesh_groups.len(), 2);
    assert_eq!(stats.terrain_mesh_group_count, 2);
}

pub(crate) fn assert_terrain_mesh(scene: &WorldScene) {
    let group = &scene.geometry.terrain.geometry.mesh_groups[0];

    assert_eq!(group.cell_index, 8);
    assert_eq!(group.material_index, 1);
    assert_eq!(group.level, 7);
    assert_eq!(group.pass, TerrainPass::Base);
    assert_eq!(group.base_texture_index, 0);
    assert_eq!(group.secondary_texture_index, 0);
    assert_eq!(group.vertices.len(), 3);
    assert_eq!(group.indices, vec![0, 1, 2]);
    assert_eq!(
        group.lightmap,
        Some(TerrainLightmapBinding {
            texture_index: 0,
            task_index: 0,
        })
    );
    assert!(group.vertices.iter().all(|vertex| vertex.mask_mode == 1));
    assert!(
        group
            .vertices
            .iter()
            .all(|vertex| vertex.morph_unit > 0.0 && vertex.morph_displacement == 0.0)
    );
    assert!(approx(group.vertices[0].base_uv.u, 1.0 / 256.0));
    assert!(approx(
        group.vertices[0].lightmap_uv.u,
        0.003_906_25 + 0.5 / 16.0
    ));
    assert!(approx(
        group.vertices[1].lightmap_uv.u,
        0.003_906_25 + 0.000_162_76 + 0.5 / 16.0
    ));
    assert!(approx(group.vertices[2].normal.y, 1.0));
    assert!(approx_position(
        group.vertices[0].position,
        (2047.0, 2045.0, -2050.0)
    ));
    assert!(approx_position(
        group.vertices[2].position,
        (2047.0, 2045.0, -2050.0 - 2048.0 / 24.0)
    ));
}

pub(crate) fn assert_terrain_tables(scene: &WorldScene) {
    let terrain = &scene.geometry.terrain;

    assert_terrain_modifier_and_height_tables(terrain);
    assert_terrain_lightmap_tables(scene);
    assert_terrain_table_stats(scene);
}

/// Asserts modifier and heightmap placements decoded from terrain scripts.
fn assert_terrain_modifier_and_height_tables(terrain: &igix_world::TerrainScene) {
    assert_eq!(terrain.geometry.modifiers.len(), 1);
    assert_eq!(terrain.geometry.modifiers[0].level, 5);
    assert_eq!(terrain.geometry.modifiers[0].bitmap_id, 2);
    assert_eq!(terrain.geometry.modifiers[0].grid_count, 32);
    assert_eq!(terrain.geometry.modifiers[0].origin_raw, RawPosition::ZERO);
    assert!(approx(
        terrain.geometry.modifiers[0].grid_scale as f32,
        31.0 / 67_108_864.0
    ));
    assert_eq!(terrain.geometry.height_maps.len(), 1);
    assert_eq!(terrain.geometry.height_maps[0].normal_smooth, 8);
    assert_eq!(terrain.geometry.height_maps[0].blur_smooth, 7);
    assert!(terrain.geometry.discards.is_empty());
}

/// Asserts lightmap placement density and palette-linked texture pixels.
fn assert_terrain_lightmap_tables(scene: &WorldScene) {
    let terrain = &scene.geometry.terrain;

    assert_eq!(terrain.lighting.lightmaps.len(), 1);
    assert_eq!(terrain.lighting.lightmaps[0].density, 16);
    assert!(approx(
        terrain.lighting.lightmaps[0].texel_offset,
        0.5 / 16.0
    ));
    assert_eq!(scene.geometry.terrain_textures.len(), 1);
    assert_eq!(scene.geometry.lightmap_textures.len(), 1);
    assert_eq!(
        scene.geometry.lightmap_textures[0].pixels[0],
        scene.presentation.lighting.terrain_palette[1]
    );
}

/// Asserts terrain table, summary and sky counters.
fn assert_terrain_table_stats(scene: &WorldScene) {
    let stats = scene.presentation.stats;

    assert_eq!(stats.world_terrain.terrain_material_count, 2);
    assert_eq!(stats.world_terrain.terrain_tile_map_count, 1);
    assert_eq!(stats.world_terrain.terrain_texture_count, 1);
    assert_eq!(stats.world_terrain.terrain_modifier_count, 1);
    assert_eq!(stats.terrain_summary.terrain_height_map_count, 1);
    assert_eq!(stats.terrain_summary.terrain_lightmap_count, 1);
    assert_eq!(stats.world_core.lightmap_texture_count, 1);
    assert_eq!(stats.world_sky.sky_layer_count, 1);
    assert_eq!(stats.world_sky.sky_texture_count, 1);
    assert_eq!(stats.world_terrain.terrain_mesh_triangle_count, 2);
}
