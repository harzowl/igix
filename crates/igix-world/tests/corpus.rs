//! Opt-in retail corpus tests for static world assembly.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::{MissionData, load_mission};
use igix_test_support::corpus_root;
use igix_world::{PlacementKind, TerrainPass, WorldScene, build_world, load_world};

fn level1_data() -> (DataRoot, MissionData) {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");
    let data = load_mission(&root, &mission).expect("level1 mission extraction");

    (root, data)
}

fn level1_world_scene() -> WorldScene {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");

    load_world(&root, &mission).expect("level1 static world assembly")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_static_world_assembles_expected_invariants() {
    let scene = level1_world_scene();
    let stats = scene.stats;

    assert_eq!(stats.raw_task_count, 1_360);
    assert_eq!(stats.building_count, 26);
    assert_eq!(stats.rigid_object_count, 380);
    assert_eq!(stats.door_count, 23);
    assert_eq!(stats.static_placement_count, 429);
    assert_eq!(stats.human_player_count, 1);
    assert_eq!(stats.terrain_cell_count, 11_022);
    assert_eq!(stats.terrain_leaf_count, 2_160);
    assert_eq!(stats.terrain_geometry_block_count, 5_005);
    assert_eq!(stats.terrain_triangle_count, 55_224);
    assert_eq!(stats.terrain_vertex_count, 61_940);
    assert_eq!(stats.terrain_group_b_vertex_count, 38_399);
    assert_eq!(stats.terrain_material_count, 6);
    assert_eq!(stats.terrain_tile_map_count, 8);
    assert_eq!(stats.terrain_texture_count, 18);
    assert_eq!(stats.terrain_modifier_count, 9);
    assert_eq!(stats.terrain_height_map_count, 3);
    assert_eq!(stats.terrain_lightmap_count, 268);
    assert_eq!(stats.lightmap_texture_count, 268);
    assert_eq!(stats.object_lightmap_texture_count, 212);
    assert_eq!(scene.object_lightmap_textures.len(), 212);
    assert_eq!(stats.sky_layer_count, 2);
    assert!(stats.loaded_model_count > 0);
    assert!(stats.loaded_texture_count > 0);
    assert!(stats.loaded_mesh_section_count > 0);
    assert!(stats.terrain_mesh_group_count > 0);
    assert!(stats.terrain_mesh_triangle_count > 0);
    assert_eq!(stats.warning_count + stats.error_count, 0);
    assert_eq!(scene.models.len(), stats.loaded_model_count);
    assert_eq!(scene.placements.len(), 429);
    assert!(
        scene
            .terrain
            .mesh_groups
            .iter()
            .any(|group| group.lightmap.is_some())
    );
    assert_eq!(scene.lighting.terrain_palette.len(), 256);
    assert_eq!(scene.sky.dome_stops.len(), 6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_terrain_lod_cut_covers_mission_region() {
    let scene = level1_world_scene();
    let groups = &scene.terrain.mesh_groups;

    assert!(groups.len() > scene.stats.terrain_leaf_count);
    assert!(groups.iter().all(|group| {
        group.bounds.min.x.is_finite()
            && group.bounds.max.x.is_finite()
            && group.bounds.min.z.is_finite()
            && group.bounds.max.z.is_finite()
    }));

    for placement in &scene.placements {
        let center = placement.transform.translation;

        assert!(
            groups.iter().any(|group| {
                group.bounds.min.x <= center.x
                    && group.bounds.max.x >= center.x
                    && group.bounds.min.z <= center.z
                    && group.bounds.max.z >= center.z
            }),
            "placement {} at ({}, {}, {}) lacks terrain coverage",
            placement.model_name,
            center.x,
            center.y,
            center.z
        );
    }

    let near_spawn = groups.iter().any(|group| {
        group.vertices.iter().any(|vertex| {
            let position = vertex.position;

            position.x * position.x + position.y * position.y + position.z * position.z < 100.0
        })
    });

    assert!(near_spawn, "terrain must contain vertices near spawn");
    assert!(groups.iter().any(|group| group.pass == TerrainPass::Base));
    assert!(
        groups
            .iter()
            .any(|group| group.pass == TerrainPass::Additive)
    );
    assert!(groups.iter().any(|group| group.lightmap.is_some()));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_scene_matches_typed_mission_records_and_is_deterministic() {
    let (root, data) = level1_data();
    let scene = build_world(&root, &data).expect("level1 scene from typed mission");
    let repeated = build_world(&root, &data).expect("repeated level1 scene");

    assert_eq!(scene, repeated);
    verify_spawn_and_sky(&scene, &data);
    verify_lighting(&scene, &data);
    verify_models(&scene, &data);
    verify_terrain(&scene);
}

fn verify_spawn_and_sky(scene: &WorldScene, data: &MissionData) {
    let player = &data.human_players[0];

    assert_eq!(scene.spawn.model, player.model);
    assert_eq!(scene.spawn.team, player.team);
    assert_eq!(scene.spawn.source_raw.x, f64::from(player.position.x));
    assert_eq!(scene.spawn.source_raw.y, f64::from(player.position.y));
    assert_eq!(scene.spawn.source_raw.z, f64::from(player.position.z));
    assert_eq!(scene.spawn.render_position.x, 0.0);
    assert_eq!(scene.spawn.render_position.y, 0.0);
    assert_eq!(scene.spawn.render_position.z, 0.0);
    assert!((scene.spawn.camera_yaw - (player.gamma + std::f32::consts::PI)).abs() < 1.0e-6);
    assert_eq!(scene.spawn.camera_pitch, 0.0);

    let sky = &data.flat_skies[0];

    assert_eq!(scene.sky.clear_colour.red, sky.fog_color.red);
    assert_eq!(scene.sky.clear_colour.green, sky.fog_color.green);
    assert_eq!(scene.sky.clear_colour.blue, sky.fog_color.blue);
    assert_eq!(scene.sky.z_position, sky.z_position);
    assert_eq!(scene.sky.distance, sky.distance);
    assert_eq!(
        scene.sky.dome_angle_radians,
        sky.dome_angle_degrees.to_radians()
    );
    assert_eq!(scene.sky.snap_colours, sky.snap_colours);
    assert_eq!(scene.sky.cloud_layers.len(), data.flat_sky_layers.len());
    assert_eq!(scene.sky.textures.len(), 1);
    assert_eq!(scene.sky.textures[0].width, 64);
    assert_eq!(scene.sky.textures[0].height, 64);
    assert!(scene.sky.textures[0].has_alpha);

    for (layer, record) in scene
        .sky
        .cloud_layers
        .iter()
        .zip(data.flat_sky_layers.iter())
    {
        assert_eq!(layer.texture_file_name, record.texture_file_name);
        assert_eq!(layer.scale, record.scale);
        assert_eq!(layer.x_speed, record.x_speed);
        assert_eq!(layer.y_speed, record.y_speed);
        assert_eq!(layer.alpha, record.alpha);
        assert_eq!(layer.tint.red, record.color.red);
    }
}

fn verify_lighting(scene: &WorldScene, data: &MissionData) {
    let global = data
        .global_light_keyframes
        .iter()
        .min_by(|left, right| left.time.total_cmp(&right.time))
        .expect("global keyframe");
    let dir = data
        .dir_light_keyframes
        .iter()
        .min_by(|left, right| left.time.total_cmp(&right.time))
        .expect("dirlight keyframe");

    assert_eq!(scene.lighting.global_keyframe_time, global.time);
    assert_eq!(
        scene.lighting.terrain.ambient_colour.red,
        global.terrain.ambient_colour.red
    );
    assert_eq!(
        scene.lighting.terrain.fog_density,
        global.terrain.fog_density * 0.0005
    );
    assert_eq!(
        scene.lighting.object_category_four.ambient_colour.blue,
        global.object_category_four.ambient_colour.blue
    );
    assert_eq!(scene.lighting.dirlight.time, dir.time);
    assert_eq!(
        scene.lighting.dirlight.front_colour.red,
        dir.front_colour.red
    );
    assert_eq!(
        scene.lighting.dirlight.back_colour.green,
        dir.back_colour.green
    );
    assert!(scene.lighting.dirlight.has_task);

    let direction = scene.lighting.dirlight.direction;
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();

    assert!((length - 1.0).abs() < 1.0e-5);
    assert_eq!(scene.lighting.terrain_palette.len(), 256);
    assert_eq!(
        scene
            .lighting
            .global_light
            .expect("global task")
            .radiosity_intensity,
        data.global_lights[0].radiosity_intensity
    );
}

fn verify_models(scene: &WorldScene, data: &MissionData) {
    assert_eq!(scene.placements.len(), 429);
    assert_eq!(
        scene.placements.len(),
        data.buildings.len() + data.rigid_objects.len() + data.doors.len()
    );

    let building_count = scene
        .placements
        .iter()
        .filter(|p| p.kind == PlacementKind::Building)
        .count();
    let rigid_count = scene
        .placements
        .iter()
        .filter(|p| p.kind == PlacementKind::RigidObject)
        .count();
    let door_count = scene
        .placements
        .iter()
        .filter(|p| p.kind == PlacementKind::Door)
        .count();

    assert_eq!((building_count, rigid_count, door_count), (26, 380, 23));
    assert!(
        scene
            .placements
            .windows(2)
            .all(|pair| pair[0].raw_task_index < pair[1].raw_task_index)
    );
    assert!(
        scene
            .model_textures
            .iter()
            .all(|texture| texture.width > 0 && texture.height > 0 && !texture.pixels.is_empty())
    );
    assert!(
        scene
            .models
            .iter()
            .all(|model| model.sections.iter().all(|section| {
                section
                    .texture_index
                    .is_none_or(|index| index < scene.model_textures.len())
                    && section.vertices.is_empty() == section.indices.is_empty()
            }))
    );
    assert!(scene.placements.iter().all(|placement| {
        let model = &scene.models[placement.mesh_index];
        placement.model_name == model.model_name
            && placement.render_bounds.min.x <= placement.render_bounds.max.x
            && placement.render_bounds.min.y <= placement.render_bounds.max.y
            && placement.render_bounds.min.z <= placement.render_bounds.max.z
    }));

    verify_object_lightmaps(scene);
}

fn verify_object_lightmaps(scene: &WorldScene) {
    let lightmapped = scene
        .placements
        .iter()
        .filter(|placement| placement.lightmap.is_some())
        .count();

    assert_eq!(lightmapped, 212);
    assert!(scene.object_lightmap_textures.iter().all(|texture| {
        texture.width > 0
            && texture.height > 0
            && texture.pixels.len() == (texture.width * texture.height) as usize
            && texture.pixels.iter().all(|pixel| pixel.alpha == 255)
    }));
    assert!(scene.placements.iter().all(|placement| {
        placement.lightmap.as_ref().is_none_or(|binding| {
            !binding.page_texture_indices.is_empty()
                && binding
                    .page_texture_indices
                    .iter()
                    .all(|index| *index < scene.object_lightmap_textures.len())
        })
    }));

    let security = scene
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 569)
        .expect("SecurityBuilding placement");
    let binding = security
        .lightmap
        .as_ref()
        .expect("SecurityBuilding lightmap");

    assert_eq!(binding.logical_name, "obj00014");
    assert_eq!(binding.ref_index, 0);
    assert_eq!(binding.page_texture_indices, vec![0]);
    assert_eq!(scene.object_lightmap_textures[0].width, 256);
    assert_eq!(scene.object_lightmap_textures[0].height, 64);
}

fn verify_terrain(scene: &WorldScene) {
    let terrain = &scene.terrain;
    let root = &terrain.cells[1];
    let leaves = terrain.cells.iter().filter(|cell| cell.leaf).count();

    assert_eq!(root.index, 1);
    assert_eq!(root.parent, None);
    assert_eq!(root.level, 0);
    assert_eq!(leaves, 2_160);
    assert!(
        terrain
            .cells
            .iter()
            .skip(1)
            .any(|cell| cell.active_mask != 0)
    );
    assert!(terrain.mesh_groups.iter().all(|group| {
        group.base_texture_index < scene.terrain_textures.len()
            && group.secondary_texture_index < scene.terrain_textures.len()
            && group
                .lightmap
                .is_none_or(|binding| binding.texture_index < scene.lightmap_textures.len())
            && !group.vertices.is_empty()
            && group.indices.len() % 3 == 0
    }));
    assert!(
        terrain
            .mesh_groups
            .iter()
            .any(|group| group.pass == TerrainPass::Additive)
    );
    verify_terrain_masks(terrain);
    assert_eq!(
        terrain.pass_states.base.blend,
        igix_world::BlendMode::Opaque
    );
    assert_eq!(
        terrain.pass_states.additive.blend,
        igix_world::BlendMode::Additive
    );
    assert_eq!(
        terrain.pass_states.lightmap.blend,
        igix_world::BlendMode::Multiply
    );
    assert!(!terrain.pass_states.additive.depth_write && !terrain.pass_states.lightmap.depth_write);
    verify_terrain_batch_textures(terrain);
    assert_eq!(terrain.modifiers.len(), 9);
    assert_eq!(terrain.height_maps.len(), 3);
    assert_eq!(terrain.lightmaps.len(), 268);
    assert_eq!(scene.lightmap_textures.len(), 268);
    assert!(
        scene
            .lightmap_textures
            .iter()
            .all(|texture| texture.width == texture.height)
    );
}

fn verify_terrain_masks(terrain: &igix_world::TerrainScene) {
    assert!(terrain.mesh_groups.iter().any(|group| {
        group
            .vertices
            .iter()
            .any(|vertex| vertex.base_mask > 0 && vertex.base_mask < 255)
    }));
    assert!(
        terrain
            .mesh_groups
            .iter()
            .any(|group| group.base_texture_index != group.secondary_texture_index)
    );
}

fn verify_terrain_batch_textures(terrain: &igix_world::TerrainScene) {
    use std::collections::BTreeSet;

    let base_textures: BTreeSet<usize> = terrain
        .mesh_groups
        .iter()
        .filter(|group| group.pass == TerrainPass::Base)
        .map(|group| group.base_texture_index)
        .collect();
    let additive_textures: BTreeSet<usize> = terrain
        .mesh_groups
        .iter()
        .filter(|group| group.pass == TerrainPass::Additive)
        .map(|group| group.base_texture_index)
        .collect();
    let lightmap_textures: BTreeSet<usize> = terrain
        .mesh_groups
        .iter()
        .filter_map(|group| group.lightmap.map(|binding| binding.texture_index))
        .collect();

    assert!(base_textures.len() > 1);
    assert!(additive_textures.len() > 1);
    assert!(lightmap_textures.len() > 1);
}
