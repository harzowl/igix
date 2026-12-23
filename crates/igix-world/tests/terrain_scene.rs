//! Synthetic sky, lighting and terrain scene tests over a temporary data root.

mod support;
mod terrain_cases;

use terrain_cases::sky::{assert_lighting, assert_sky};
use terrain_cases::terrain::{assert_terrain_cells, assert_terrain_mesh, assert_terrain_tables};

use igix_core::RawPosition;
use igix_world::{
    MaterialDrawState, Rgba8, SceneColor, TerrainLightmapBinding, TerrainPass, WorldScene,
};

use support::{approx, approx_position};

#[test]
fn synthetic_world_carries_sky_lighting_and_terrain_inputs() {
    let (_temp, root, mission) = support::write_default_case();
    let scene = support::scene(&root, &mission).expect("synthetic world assembles");

    assert_sky(&scene);
    assert_lighting(&scene);
    assert_terrain_cells(&scene);
    assert_terrain_mesh(&scene);
    assert_terrain_tables(&scene);
}

#[test]
fn synthetic_world_propagates_authored_object_lighting_effects() {
    let (_temp, root, mission) = support::write_default_case();
    let scene = support::scene(&root, &mission).expect("synthetic world assembles");
    let rigid = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.kind == igix_world::PlacementKind::RigidObject)
        .expect("rigid object placement");
    let building = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.kind == igix_world::PlacementKind::Building)
        .expect("building placement");

    assert_eq!(
        rigid.shading.lighting_effect.ambient,
        SceneColor::new(0.5, 0.5, 0.5)
    );
    assert_eq!(
        rigid.shading.lighting_effect.angular,
        SceneColor::new(1.0, 1.0, 1.0)
    );
    assert_eq!(
        building.shading.lighting_effect,
        igix_world::PlacementLightingEffect::default()
    );
}

#[test]
fn synthetic_world_accepts_missing_optional_height_grid() {
    let mut files = support::data::default_files();

    support::data::remove_file(&mut files, "missions/location0/level1/terrain/terrain.hmp");

    let mut mission = support::default_mission();

    mission.environment_state.height_maps.clear();

    let (temp, root) = support::data::write_case(&files);
    let scene = support::scene(&root, &mission).expect("world without height grid");

    assert!(scene.geometry.terrain.geometry.height_maps.is_empty());
    assert_eq!(
        scene
            .presentation
            .stats
            .terrain_summary
            .terrain_height_map_count,
        0
    );

    drop(temp);
}

#[test]
fn synthetic_world_skips_terminal_cells_at_or_before_depth_six() {
    let mut files = support::data::default_files();
    let index = files
        .iter()
        .position(|file| file.path == "missions/location0/level1/terrain/terrain.ctr")
        .expect("control fixture");
    let mut control = files[index].bytes[..8 * 32].to_vec();

    control[7 * 32 + 24] = 0;
    files[index].bytes = control;

    let (temp, root) = support::data::write_case(&files);
    let scene = support::scene(&root, &support::default_mission()).expect("shallow world");

    assert!(scene.geometry.terrain.geometry.mesh_groups.is_empty());
    assert_eq!(
        scene
            .presentation
            .stats
            .world_terrain
            .terrain_mesh_group_count,
        0
    );
    assert_eq!(
        scene
            .presentation
            .stats
            .world_terrain
            .terrain_mesh_triangle_count,
        0
    );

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

    let (temp, data_root) = support::data::write_case(&files);
    let scene = support::scene(&data_root, &support::default_mission()).expect("floor world");

    assert_eq!(scene.geometry.terrain.geometry.mesh_groups.len(), 4);

    let material_one: Vec<_> = scene
        .geometry
        .terrain
        .geometry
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

    mission.world_state.buildings[0].placement.model_name.model = "sprop".to_owned();
    mission.world_state.rigid_objects[0].model = String::new();

    let scene = support::scene(&root, &mission).expect("legacy alias and empty placeholder");

    assert!(
        !scene
            .geometry
            .placements
            .iter()
            .any(|placement| { placement.model_name.trim().is_empty() })
    );

    let placement = scene
        .geometry
        .placements
        .iter()
        .find(|placement| placement.model_name == "sprop")
        .expect("legacy alias placement");
    assert_eq!(
        scene.geometry.models[placement.mesh_index].model_name,
        "prop"
    );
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
    let scene =
        support::scene(&root, &mission).expect("legacy control table loads as empty terrain");

    assert!(scene.geometry.terrain.geometry.cells.is_empty());
    assert!(scene.geometry.terrain.geometry.mesh_groups.is_empty());
    assert_eq!(scene.presentation.stats.world_terrain.terrain_cell_count, 0);
    assert!(!scene.geometry.terrain_source.has_terrain());
    drop(temp);
}

#[test]
fn synthetic_terrain_collision_uses_loaded_material_stored_field() {
    let (_temp, root, mut mission) = support::write_default_case();

    mission.world_state.terrain.materials[0].stored_field = 23;
    mission.world_state.terrain.materials[1].stored_field = 41;

    let scene = support::scene(&root, &mission).expect("synthetic collision world");
    let collider = scene
        .geometry
        .terrain_source
        .collision_collider()
        .expect("terrain collider");
    let start = igix_core::RenderPosition {
        x: 2047.0,
        y: 4096.0,
        z: -2050.0,
    };
    let end = igix_core::RenderPosition {
        x: 2047.0,
        y: -4096.0,
        z: -2050.0,
    };
    let hit = collider
        .segment_hit(start, end, false)
        .expect("synthetic terrain hit");

    assert_eq!(hit.material, 41);
}
