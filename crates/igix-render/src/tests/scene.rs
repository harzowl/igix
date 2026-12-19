use igix_world::{ModelLightmapBinding, Rgba8, SceneColor, SceneTexture, TextureSampler};

use crate::mesh::sky_dome_mesh;
use crate::scene::RenderSceneData;
use crate::tests::approx;
use crate::tests::fixture;

#[test]
fn synthetic_scene_plan_matches_model_terrain_and_texture_counts() {
    let world = fixture::synthetic_scene();
    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();

    assert_eq!(stats.model_section_mesh_count, 1);
    assert_eq!(stats.model_section_triangle_count, 4);
    assert_eq!(stats.model_placement_count, 2);
    assert_eq!(stats.model_section_entity_count, 1);
    assert_eq!(stats.skipped_empty_section_count, 1);
    assert_eq!(stats.terrain_draw_count, 3);
    assert_eq!(stats.terrain_base_draw_count, 1);
    assert_eq!(stats.terrain_additive_draw_count, 1);
    assert_eq!(stats.terrain_lightmap_draw_count, 1);
    assert_eq!(stats.terrain_draw_triangle_count, 2);
    assert_eq!(stats.terrain_texture_count, 1);
    assert_eq!(stats.lightmap_texture_count, 1);
    assert_eq!(stats.sky_texture_count, 1);
    assert_eq!(stats.sky_cloud_layer_count, 2);
    assert_eq!(stats.texture_image_count, 6);
    assert_eq!(stats.material_asset_count, 7);
    assert_eq!(stats.warning_count, 0);
    assert_eq!(stats.error_count, 0);
    assert_eq!(scene.clear_colour(), SceneColor::new(0.1, 0.2, 0.3));

    let spawn = scene.spawn_camera_transform();

    assert!(approx(spawn.translation.x, 0.0));
    assert!(approx(spawn.translation.y, 0.0));
    assert!(approx(spawn.translation.z, 0.0));
    assert!(scene.has_pending_assets());
}

#[test]
fn synthetic_scene_plan_orders_model_terrain_and_cloud_images() {
    let scene = RenderSceneData::from_world(&fixture::synthetic_scene());
    let plan = &scene.plan;

    assert_eq!(plan.model_batches.len(), 1);
    assert!(!plan.model_batches[0].lightmapped);
    assert_eq!(plan.terrain_draws.len(), 3);
    assert_eq!(plan.terrain_draws[0].texture_index, 1);
    assert_eq!(plan.terrain_draws[1].texture_index, 1);
    assert_eq!(plan.terrain_draws[2].texture_index, 2);
    assert_eq!(plan.sky.cloud_layers.len(), 2);
    assert_eq!(plan.sky.cloud_layers[0].texture_index, 3);
    assert!(
        plan.sky
            .cloud_layers
            .iter()
            .all(|layer| layer.texture_index == 3)
    );
    assert!(approx(plan.sky.sky_params.x, 4.0 * 4096.0));
    assert!(approx(plan.sky.sky_params.y, 100.0 * 4096.0));

    let assets = scene.assets.as_ref().expect("pending assets");

    assert_eq!(assets.images.len(), 6);
    assert_eq!(assets.model_meshes.len(), 1);
    assert_eq!(assets.terrain_meshes.len(), 3);
    assert_eq!(assets.sky_dome_mesh.count_vertices(), 282);
    assert_eq!(assets.cloud_quad_mesh.count_vertices(), 4);
}

#[test]
fn scene_without_cloud_layers_plans_fewer_materials_and_images() {
    let mut world = fixture::synthetic_scene();

    world.sky.cloud_layers.clear();
    world.sky.textures.clear();

    let scene = RenderSceneData::from_world(&world);

    assert_eq!(scene.stats().sky_cloud_layer_count, 0);
    assert_eq!(scene.stats().sky_texture_count, 0);
    assert_eq!(scene.stats().texture_image_count, 5);
    assert_eq!(scene.stats().material_asset_count, 5);
}

#[test]
fn same_material_sections_merge_into_one_model_group() {
    let mut world = fixture::synthetic_scene();
    let first = world.models[0].sections[0].clone();

    world.models[0].sections[1] = first;

    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();

    assert_eq!(stats.model_section_mesh_count, 1);
    assert_eq!(stats.model_section_entity_count, 1);
    assert_eq!(scene.plan.model_batches.len(), 1);
    assert_eq!(scene.assets.as_ref().expect("assets").model_meshes.len(), 1);

    let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        scene.assets.as_ref().expect("assets").model_meshes[0]
            .attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("position attribute expected");
    };

    assert_eq!(positions.len(), 12);
}

#[test]
fn placement_lightmap_page_maps_to_a_distinct_shared_model_material() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);

    add_object_lightmap_page(&mut world);

    let scene = RenderSceneData::from_world(&world);
    let lightmapped = scene
        .plan
        .model_batches
        .iter()
        .filter(|batch| batch.lightmapped)
        .count();

    assert_eq!(scene.plan.model_batches.len(), 2);
    assert_eq!(lightmapped, 1);
    assert_eq!(
        scene.stats().texture_image_count,
        baseline.stats().texture_image_count
    );
    assert_eq!(
        scene.stats().material_asset_count,
        baseline.stats().material_asset_count + 1
    );

    let batch = scene
        .plan
        .model_batches
        .iter()
        .find(|batch| batch.lightmapped)
        .expect("lightmapped batch");
    let assets = scene.assets.as_ref().expect("assets");
    let atlas = &assets.images[scene.plan.object_lightmap_atlas_index];

    assert_eq!(atlas.texture_descriptor.size.width, 1024);
    assert_eq!(atlas.texture_descriptor.size.height, 16);

    let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv_b)) =
        assets.model_meshes[batch.mesh_index].attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("secondary UV attribute expected");
    };

    assert!(approx(uv_b[0][0], 4.0 / 1024.0));
    assert!(approx(uv_b[0][1], 4.0 / 16.0));
}

/// Adds one single-pixel object lightmap page and binds it to the first placement.
fn add_object_lightmap_page(world: &mut igix_world::WorldScene) {
    world.object_lightmap_textures.push(SceneTexture {
        name: "obj00000_00000/page0".to_owned(),
        width: 1,
        height: 1,
        pixels: vec![Rgba8 {
            red: 64,
            green: 96,
            blue: 128,
            alpha: 255,
        }],
        sampler: TextureSampler::terrain(),
        has_alpha: false,
    });
    world.models[0].sections[0].lightmap_page = Some(0);
    world.placements[0].lightmap = Some(ModelLightmapBinding {
        logical_name: "obj00000".to_owned(),
        ref_index: 0,
        page_texture_indices: vec![0],
    });
}

#[test]
fn placement_baked_vertex_colours_stay_per_vertex_and_per_shared_placement() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);
    let mut first = vec![
        Rgba8 {
            red: 64,
            green: 96,
            blue: 128,
            alpha: 255,
        };
        6
    ];
    let second = vec![
        Rgba8 {
            red: 192,
            green: 160,
            blue: 96,
            alpha: 255,
        };
        6
    ];

    first[1] = Rgba8 {
        red: 32,
        green: 48,
        blue: 64,
        alpha: 255,
    };
    world.placements[0].baked_vertex_colours = Some(first);
    world.placements[1].baked_vertex_colours = Some(second);

    let scene = RenderSceneData::from_world(&world);
    let batch = &scene.plan.model_batches[0];
    let mesh = &scene.assets.as_ref().expect("assets").model_meshes[batch.mesh_index];
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("vertex colour attribute expected");
    };

    assert_eq!(
        scene.stats().material_asset_count,
        baseline.stats().material_asset_count
    );
    assert!(approx(colours[0][0], 64.0 / 255.0));
    assert!(approx(colours[0][1], 96.0 / 255.0));
    assert!(approx(colours[0][2], 128.0 / 255.0));
    assert!(approx(colours[1][0], 32.0 / 255.0));
    assert!(approx(colours[1][1], 48.0 / 255.0));
    assert!(approx(colours[1][2], 64.0 / 255.0));
    assert!(approx(colours[6][0], 192.0 / 255.0));
    assert!(approx(colours[6][1], 160.0 / 255.0));
    assert!(approx(colours[6][2], 96.0 / 255.0));
}

#[test]
fn scene_provisional_markers_cover_renderer_subsystems_and_are_deterministic() {
    let world = fixture::synthetic_scene();
    let first = RenderSceneData::from_world(&world);
    let second = RenderSceneData::from_world(&world);
    let capabilities: Vec<&str> = first
        .provisional_markers()
        .iter()
        .map(|marker| marker.capability)
        .collect();

    assert_eq!(first.stats(), second.stats());
    assert_eq!(first.clear_colour(), second.clear_colour());
    assert_eq!(
        first.spawn_camera_transform().translation,
        second.spawn_camera_transform().translation
    );

    for capability in [
        "render.texture_sampling",
        "render.colour_pipeline",
        "render.alpha_passes",
        "render.vertex_lighting",
        "render.object_lightmaps",
        "render.fog",
        "render.sky_dome",
        "render.sky_clouds",
        "render.pass_order",
        "render.camera_projection",
    ] {
        assert!(capabilities.contains(&capability));
    }

    assert!(
        first
            .provisional_markers()
            .iter()
            .all(|marker| !marker.note.is_empty())
    );

    let dome = sky_dome_mesh(&world.sky);

    assert_eq!(dome.count_vertices(), 282);
}
