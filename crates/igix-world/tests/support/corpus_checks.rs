//! Shared corpus assertions for level 1 static world checks.

mod object_lightmaps;

use igix_mission::MissionData;
use igix_world::{PlacementKind, TerrainPass, WorldScene};

pub fn verify_spawn_and_sky(scene: &WorldScene, data: &MissionData) {
    let player = &data.human_players[0];

    assert_eq!(scene.spawn.model, player.model);
    assert_eq!(scene.spawn.team, player.team);
    assert_eq!(scene.spawn.source_raw.x, f64::from(player.position.x));
    assert_eq!(scene.spawn.source_raw.y, f64::from(player.position.y));
    assert_eq!(scene.spawn.source_raw.z, f64::from(player.position.z));
    assert_eq!(scene.spawn.render_position.x, 0.0);
    assert!((scene.spawn.render_position.y + 0.466_635_5).abs() < 0.01);
    assert_eq!(scene.spawn.render_position.z, 0.0);
    assert!((scene.spawn.feet_position().y + 2.084_635_5).abs() < 0.01);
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

pub fn verify_lighting(scene: &WorldScene, data: &MissionData) {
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

fn verify_alpha_section_states(scene: &WorldScene) {
    let tree = scene
        .models
        .iter()
        .find(|model| model.model_name == "905_01_1")
        .expect("tree sprite model");
    assert!(tree.sections.iter().all(|section| {
        section.texture_name.as_deref() == Some("905_01_1_argb8888")
            && section.draw_state == igix_world::MaterialDrawState::model_sprite()
    }));

    let fence = scene
        .models
        .iter()
        .find(|model| model.model_name == "303_02_1")
        .expect("chain-link fence model");

    for texture in ["302_03_1_argb8888", "302_01_1_argb8888"] {
        assert!(fence.sections.iter().any(|section| {
            section.texture_name.as_deref() == Some(texture)
                && section.draw_state == igix_world::MaterialDrawState::model_sprite()
        }));
    }

    assert!(fence.sections.iter().any(|section| {
        section.texture_name.as_deref() == Some("302_02_1")
            && section.draw_state == igix_world::MaterialDrawState::model_section()
    }));
}

pub fn verify_models(scene: &WorldScene, data: &MissionData) {
    assert_eq!(scene.placements.len(), 943);
    assert_eq!(
        scene.placements.len(),
        data.buildings.len()
            + data.rigid_objects.len()
            + data.doors.len()
            + 80
            + 375
            + 19
            + 3
            + 26
            + 11
    );
    verify_placement_counts(scene);
    verify_model_meshes(scene);
    verify_alpha_section_states(scene);
    object_lightmaps::verify_object_lightmaps(scene);
}

/// Checks placement counts for each task family in the level-1 scene.
fn verify_placement_counts(scene: &WorldScene) {
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::Building),
            super::placement_count(scene, PlacementKind::RigidObject),
            super::placement_count(scene, PlacementKind::Door),
        ),
        (26, 380, 23)
    );
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::Fence),
            super::placement_count(scene, PlacementKind::Switch),
            super::placement_count(scene, PlacementKind::Terminal),
            super::placement_count(scene, PlacementKind::ExplodeObject),
            super::placement_count(scene, PlacementKind::SecurityCamera),
            super::placement_count(scene, PlacementKind::Wire),
            super::placement_count(scene, PlacementKind::SplineSegment),
            super::placement_count(scene, PlacementKind::Attachment),
            super::placement_count(scene, PlacementKind::GunPickup),
            super::placement_count(scene, PlacementKind::AmmoPickup),
        ),
        (1, 6, 2, 6, 10, 3, 19, 375, 6, 5)
    );
    verify_dynamic_family_counts(scene);
    verify_attachment_and_spline_models(scene);
}

/// Checks newer model-family placement counts in the level-1 scene.
fn verify_dynamic_family_counts(scene: &WorldScene) {
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::HumanSoldier),
            super::placement_count(scene, PlacementKind::Car),
            super::placement_count(scene, PlacementKind::Heli),
            super::placement_count(scene, PlacementKind::Plane),
            super::placement_count(scene, PlacementKind::Train),
            super::placement_count(scene, PlacementKind::AiStationaryGunHolder),
            super::placement_count(scene, PlacementKind::HumanSoldierFemale),
            super::placement_count(scene, PlacementKind::HumanSoldierRpg),
            super::placement_count(scene, PlacementKind::EnemyWeapon),
        ),
        (29, 1, 2, 0, 23, 0, 0, 0, 26)
    );
}

/// Checks attachment and spline segment presence and placement ordering.
fn verify_attachment_and_spline_models(scene: &WorldScene) {
    for ladder in ["314_01_1", "400_17_1", "400_18_1", "417_02_1", "435_02_1"] {
        assert!(scene.placements.iter().any(|placement| {
            placement.kind == PlacementKind::Attachment && placement.model_name == ladder
        }));
    }

    assert!(!scene.placements.iter().any(|placement| {
        placement.kind == PlacementKind::Attachment && placement.model_name == "313_04_1"
    }));
    assert!(
        scene
            .placements
            .iter()
            .any(|p| { p.kind == PlacementKind::SplineSegment && p.model_name == "368_01_1" })
    );
    assert!(
        scene
            .placements
            .iter()
            .any(|p| { p.kind == PlacementKind::SplineSegment && p.model_name == "320_02_1" })
    );
    assert!(
        scene
            .placements
            .windows(2)
            .all(|pair| pair[0].raw_task_index <= pair[1].raw_task_index)
    );
}

/// Checks model textures, section validity and placement matches.
fn verify_model_meshes(scene: &WorldScene) {
    assert!(
        scene.model_textures.iter().all(|texture| {
            texture.width > 0 && texture.height > 0 && !texture.pixels.is_empty()
        })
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
    assert!(scene.placements.iter().all(|placement| {
        placement.lightmap.is_some() || placement.baked_vertex_colours.is_some()
    }));
}

/// Checks level-3 interior building, attachment and multi-model camera bindings.
pub fn verify_level3_interior_lightmaps(scene: &WorldScene) {
    object_lightmaps::verify_level3_building_bindings(scene);
    object_lightmaps::verify_level3_security_camera_bindings(scene);
}

pub fn verify_terrain(scene: &WorldScene) {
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
    verify_terrain_pass_states(terrain);
    verify_terrain_winding(terrain);
    verify_terrain_batch_textures(terrain);
    assert_eq!(terrain.modifiers.len(), 9);
    assert_eq!(terrain.height_maps.len(), 3);
    assert!(terrain.discards.is_empty());
    assert_eq!(terrain.lightmaps.len(), 268);
    assert_eq!(scene.lightmap_textures.len(), 268);
    assert!(
        scene
            .lightmap_textures
            .iter()
            .all(|texture| texture.width == texture.height)
    );
}

fn verify_terrain_pass_states(terrain: &igix_world::TerrainScene) {
    assert_eq!(
        terrain.pass_states.base.blend,
        igix_world::BlendMode::Opaque
    );
    assert_eq!(terrain.pass_states.base.cull, igix_world::CullMode::Back);

    assert_eq!(
        terrain.pass_states.additive.blend,
        igix_world::BlendMode::Additive
    );
    assert_eq!(
        terrain.pass_states.additive.cull,
        igix_world::CullMode::Back
    );

    assert_eq!(
        terrain.pass_states.lightmap.blend,
        igix_world::BlendMode::Multiply
    );
    assert_eq!(
        terrain.pass_states.lightmap.cull,
        igix_world::CullMode::Back
    );
    assert!(!terrain.pass_states.additive.depth_write && !terrain.pass_states.lightmap.depth_write);
}

fn verify_terrain_winding(terrain: &igix_world::TerrainScene) {
    let mut upward = 0_usize;
    let mut total = 0_usize;

    assert!(terrain.mesh_groups.iter().all(|group| {
        group.indices.as_chunks::<3>().0.iter().all(|triangle| {
            let first = group.vertices[triangle[0] as usize].position;
            let second = group.vertices[triangle[1] as usize].position;
            let third = group.vertices[triangle[2] as usize].position;
            let edge_one_z = second.z - first.z;
            let edge_one_x = second.x - first.x;
            let edge_two_z = third.z - first.z;
            let edge_two_x = third.x - first.x;
            let normal_y = edge_one_z * edge_two_x - edge_one_x * edge_two_z;

            total += 1;
            if normal_y >= 0.0 {
                upward += 1;
            }

            normal_y.is_finite()
        })
    }));
    assert!(
        upward > 0 && upward * 2 >= total,
        "terrain cut must keep finite source-wound faces across coarse and detailed cells"
    );
}

pub fn verify_camera_morph_vertices(groups: &[igix_world::TerrainMeshGroup]) {
    assert!(groups.iter().any(|group| {
        group.vertices.iter().any(|vertex| {
            vertex.position != vertex.coarse_position
                || vertex.morph_displacement != 0.0
                || vertex.morph_unit > 0.0
        })
    }));
}

pub fn verify_terrain_masks(terrain: &igix_world::TerrainScene) {
    assert!(terrain.mesh_groups.iter().any(|group| {
        group
            .vertices
            .iter()
            .any(|vertex| vertex.mask_mode == 1 || vertex.mask_mode == 3)
    }));
    verify_camera_morph_vertices(&terrain.mesh_groups);
    assert!(terrain.mesh_groups.iter().any(|group| {
        group
            .vertices
            .iter()
            .any(|vertex| vertex.mask_mode == 2 || vertex.mask_mode == 4 || vertex.mask_mode == 5)
    }));
    assert!(
        terrain
            .mesh_groups
            .iter()
            .any(|group| group.base_texture_index != group.secondary_texture_index)
    );
}

pub fn verify_terrain_batch_textures(terrain: &igix_world::TerrainScene) {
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
