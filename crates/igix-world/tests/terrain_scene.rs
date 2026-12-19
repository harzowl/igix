//! Synthetic sky, lighting and terrain scene tests over a temporary data root.

mod support;

use igix_core::RawPosition;
use igix_world::{
    MaterialDrawState, Rgba8, SceneColor, TerrainLightmapBinding, TerrainPass, WorldScene,
    build_world,
};

use support::{approx, approx_position};

#[test]
fn synthetic_world_carries_sky_lighting_and_terrain_inputs() {
    let (_temp, root, mission) = support::write_default_case();
    let scene = build_world(&root, &mission).expect("synthetic world assembles");

    assert_sky(&scene);
    assert_lighting(&scene);
    assert_terrain_cells(&scene);
    assert_terrain_mesh(&scene);
    assert_terrain_tables(&scene);
}

#[test]
fn synthetic_world_accepts_missing_optional_height_grid() {
    let mut files = support::data::default_files();

    support::data::remove_file(&mut files, "missions/location0/level1/terrain/terrain.hmp");

    let mut mission = support::default_mission();

    mission.height_maps.clear();

    let (temp, root) = support::data::write_case(&files);
    let scene = build_world(&root, &mission).expect("world without height grid");

    assert!(scene.terrain.height_maps.is_empty());
    assert_eq!(scene.stats.terrain_height_map_count, 0);

    drop(temp);
}

fn assert_sky(scene: &WorldScene) {
    let sky = &scene.sky;

    assert_eq!(sky.clear_colour, SceneColor::new(0.2, 0.3, 0.4));
    assert!(approx(sky.fog_amount, 0.75));
    assert!(approx(sky.z_position, 4.0));
    assert!(approx(sky.distance, 100.0));
    assert!(approx(sky.dome_angle_radians, 15.0_f32.to_radians()));
    assert!(sky.snap_colours);
    assert_eq!(sky.middle_colour_second, sky.middle_colour_first);
    assert_eq!(sky.bottom_colour_second, sky.bottom_colour_first);
    assert_eq!(sky.dome_stops.len(), 6);
    assert_eq!(sky.dome_stops[0], sky.top_colour);
    assert_eq!(sky.dome_stops[1], sky.top_colour);
    assert_eq!(sky.dome_stops[2], sky.middle_colour_first);
    assert_eq!(sky.dome_stops[3], sky.middle_colour_first);
    assert_eq!(sky.dome_stops[4], sky.bottom_colour_first);
    assert_eq!(sky.dome_stops[5], sky.bottom_colour_first);
    assert_eq!(sky.cloud_layers.len(), 1);
    assert_eq!(
        sky.cloud_layers[0].texture_file_name,
        support::data::SKY_TEXTURE_PATH
    );
    assert_eq!(sky.cloud_layers[0].texture_index, 0);
    assert!(approx(sky.cloud_layers[0].alpha, 1.0));
    assert_eq!(sky.cloud_layers[0].tint, SceneColor::new(0.75, 0.96, 0.98));
    assert_eq!(sky.textures.len(), 1);
    assert_eq!(
        sky.textures[0].pixels[0],
        Rgba8 {
            red: 30,
            green: 20,
            blue: 10,
            alpha: 128,
        }
    );
    assert!(sky.textures[0].has_alpha);
    assert_eq!(sky.dome_state, MaterialDrawState::sky_dome());
    assert_eq!(sky.cloud_state, MaterialDrawState::sky_cloud());
}

fn assert_lighting(scene: &WorldScene) {
    let lighting = &scene.lighting;

    assert!(approx(lighting.global_keyframe_time, 0.5));
    assert_eq!(
        lighting.terrain.ambient_colour,
        SceneColor::new(0.25, 0.25, 0.25)
    );
    assert_eq!(lighting.terrain.fog_colour, SceneColor::new(0.5, 0.5, 0.5));
    assert!(approx(lighting.terrain.fog_density, 0.05));
    assert_eq!(
        lighting.object_category_one.ambient_colour,
        SceneColor::new(0.3, 0.3, 0.3)
    );
    assert!(approx(lighting.object_category_one.fog_density, 0.1));
    assert!(approx(lighting.object_category_four.fog_density, 0.25));
    assert_eq!(
        lighting
            .global_light
            .expect("global light")
            .radiosity_intensity,
        2.5
    );
    assert_eq!(lighting.sky_colour, SceneColor::new(0.5, 0.6, 0.8));
    assert_eq!(lighting.water_ambient, SceneColor::new(0.2, 0.3, 0.4));
    assert_eq!(lighting.water_colour, SceneColor::new(0.1, 0.2, 0.3));
    assert!(approx(lighting.dirlight.time, 0.0));
    assert!(approx(lighting.dirlight.direction.x, 1.0));
    assert!(approx(lighting.dirlight.direction.y, 0.0));
    assert!(approx(lighting.dirlight.direction.z, 0.0));
    assert_eq!(
        lighting.dirlight.front_colour,
        SceneColor::new(1.0, 0.5, 0.25)
    );
    assert!(lighting.dirlight.affects_terrain && lighting.dirlight.affects_objects);
    assert!(lighting.dirlight.has_task);
    assert_eq!(lighting.terrain_palette.len(), 256);
    assert_eq!(
        lighting.terrain_palette[0],
        Rgba8 {
            red: 64,
            green: 64,
            blue: 64,
            alpha: 255,
        }
    );
    assert_eq!(
        lighting.terrain_palette[255],
        Rgba8 {
            red: 255,
            green: 191,
            blue: 128,
            alpha: 255,
        }
    );
}

fn assert_terrain_cells(scene: &WorldScene) {
    let terrain = &scene.terrain;
    let cell = &terrain.cells[8];

    assert_eq!(terrain.cells.len(), 9);
    assert_eq!(terrain.cells[0].index, 0);
    assert!(!terrain.cells[0].leaf);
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
    assert_eq!(scene.stats.terrain_cell_count, 9);
    assert_eq!(scene.stats.terrain_leaf_count, 1);
    assert_eq!(scene.stats.terrain_geometry_block_count, 1);
    assert_eq!(scene.stats.terrain_triangle_count, 1);
    assert_eq!(scene.stats.terrain_vertex_count, 3);
    assert_eq!(scene.stats.terrain_group_b_vertex_count, 0);
    assert_eq!(terrain.mesh_groups.len(), 2);
    assert_eq!(scene.stats.terrain_mesh_group_count, 2);
}

fn assert_terrain_mesh(scene: &WorldScene) {
    let group = &scene.terrain.mesh_groups[0];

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

fn assert_terrain_tables(scene: &WorldScene) {
    let terrain = &scene.terrain;

    assert_eq!(terrain.modifiers.len(), 1);
    assert_eq!(terrain.modifiers[0].level, 5);
    assert_eq!(terrain.modifiers[0].bitmap_id, 2);
    assert_eq!(terrain.modifiers[0].grid_count, 32);
    assert_eq!(
        terrain.modifiers[0].origin_raw,
        RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    );
    assert!(approx(
        terrain.modifiers[0].grid_scale as f32,
        31.0 / 67_108_864.0
    ));
    assert_eq!(terrain.height_maps.len(), 1);
    assert_eq!(terrain.height_maps[0].normal_smooth, 8);
    assert_eq!(terrain.height_maps[0].blur_smooth, 7);
    assert!(terrain.discards.is_empty());
    assert_eq!(terrain.lightmaps.len(), 1);
    assert_eq!(terrain.lightmaps[0].density, 16);
    assert!(approx(terrain.lightmaps[0].texel_offset, 0.5 / 16.0));
    assert_eq!(scene.terrain_textures.len(), 1);
    assert_eq!(scene.lightmap_textures.len(), 1);
    assert_eq!(
        scene.lightmap_textures[0].pixels[0],
        scene.lighting.terrain_palette[1]
    );
    assert_eq!(scene.stats.terrain_material_count, 2);
    assert_eq!(scene.stats.terrain_tile_map_count, 1);
    assert_eq!(scene.stats.terrain_texture_count, 1);
    assert_eq!(scene.stats.terrain_modifier_count, 1);
    assert_eq!(scene.stats.terrain_height_map_count, 1);
    assert_eq!(scene.stats.terrain_lightmap_count, 1);
    assert_eq!(scene.stats.lightmap_texture_count, 1);
    assert_eq!(scene.stats.sky_layer_count, 1);
    assert_eq!(scene.stats.sky_texture_count, 1);
    assert_eq!(scene.stats.terrain_mesh_triangle_count, 2);
}

#[test]
fn synthetic_world_skips_terminal_cells_at_or_before_depth_six() {
    let mut files = support::data::default_files();
    let index = files
        .iter()
        .position(|(path, _)| path == "missions/location0/level1/terrain/terrain.ctr")
        .expect("control fixture");
    let mut control = files[index].1[..8 * 32].to_vec();

    control[7 * 32 + 24] = 0;
    files[index].1 = control;

    let (temp, root) = support::data::write_case(&files);
    let scene = build_world(&root, &support::default_mission()).expect("shallow world");

    assert!(scene.terrain.mesh_groups.is_empty());
    assert_eq!(scene.stats.terrain_mesh_group_count, 0);
    assert_eq!(scene.stats.terrain_mesh_triangle_count, 0);

    drop(temp);
}

#[test]
fn synthetic_world_samples_modifier_floor_cell() {
    let mut files = support::data::default_files();
    let mut bitmap = igix_test_support::fixtures::build_bitmap_grid();

    bitmap[0xc00..0xc80].fill(0);
    bitmap[0xc00 + 12] = 8;
    support::data::replace_file(
        &mut files,
        "missions/location0/level1/terrain/terrain.bit",
        bitmap,
    );

    let (temp, root) = support::data::write_case(&files);
    let scene = build_world(&root, &support::default_mission()).expect("floor world");

    assert_eq!(scene.terrain.mesh_groups.len(), 4);

    let material_one: Vec<_> = scene
        .terrain
        .mesh_groups
        .iter()
        .filter(|group| group.material_index == 1)
        .collect();

    assert_eq!(material_one.len(), 2);

    for group in material_one {
        assert_ne!(group.vertices[0].mask_mode, 0);
        assert_eq!(group.vertices[1].mask_mode, 0);
    }

    drop(temp);
}

#[test]
fn synthetic_world_skips_empty_primary_models_and_resolves_legacy_s_prefix() {
    let (_temp, root, mut mission) = support::write_default_case();

    mission.buildings[0].model = "sprop".to_owned();
    mission.rigid_objects[0].model = String::new();

    let scene = build_world(&root, &mission).expect("legacy alias and empty placeholder");

    assert!(
        !scene
            .placements
            .iter()
            .any(|placement| placement.model_name.trim().is_empty())
    );

    let placement = scene
        .placements
        .iter()
        .find(|placement| placement.model_name == "sprop")
        .expect("legacy alias placement");
    assert_eq!(scene.models[placement.mesh_index].model_name, "prop");
}

#[test]
fn synthetic_world_treats_legacy_44_byte_control_table_as_empty_terrain() {
    let mut files = support::data::default_files();
    let mut control = vec![0_u8; 6 * 44];
    let root = 44_usize;
    let children = [1_u16, 1, 1, 1, 2, 3, 4, 5];

    for (slot, child) in children.iter().enumerate() {
        control[root + slot * 2..root + slot * 2 + 2].copy_from_slice(&child.to_le_bytes());
    }

    control[root + 24] = 0xf0;
    support::data::replace_file(
        &mut files,
        "missions/location0/level1/terrain/terrain.ctr",
        control,
    );

    let (temp, root) = support::data::write_case(&files);
    let mission = support::default_mission();
    let scene = build_world(&root, &mission).expect("legacy control table loads as empty terrain");

    assert!(scene.terrain.cells.is_empty());
    assert!(scene.terrain.mesh_groups.is_empty());
    assert_eq!(scene.stats.terrain_cell_count, 0);
    assert!(!scene.terrain_source.has_terrain());
    drop(temp);
}
