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

    assert_eq!(stats.model_section_mesh_count, 2);
    assert_eq!(stats.model_section_triangle_count, 2);
    assert_eq!(stats.model_placement_count, 2);
    assert_eq!(stats.model_section_entity_count, 4);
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
    assert_eq!(stats.texture_image_count, 5);
    assert_eq!(stats.material_asset_count, 8);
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

    assert_eq!(plan.model_meshes.len(), 1);
    assert_eq!(plan.model_meshes[0].sections.len(), 2);
    assert_eq!(plan.model_meshes[0].sections[0].texture_index, 1);
    assert_eq!(plan.model_meshes[0].sections[1].texture_index, 0);
    assert_eq!(plan.placements.len(), 2);
    assert_eq!(plan.terrain_draws.len(), 3);
    assert_eq!(plan.terrain_draws[0].texture_index, 2);
    assert_eq!(plan.terrain_draws[1].texture_index, 2);
    assert_eq!(plan.terrain_draws[2].texture_index, 3);
    assert_eq!(plan.sky.cloud_layers.len(), 2);
    assert_eq!(plan.sky.cloud_layers[0].texture_index, 4);
    assert!(
        plan.sky
            .cloud_layers
            .iter()
            .all(|layer| layer.texture_index == 4)
    );
    assert!(approx(plan.sky.sky_params.x, 4.0 * 4096.0));
    assert!(approx(plan.sky.sky_params.y, 100.0 * 4096.0));

    let assets = scene.assets.as_ref().expect("pending assets");

    assert_eq!(assets.images.len(), 5);
    assert_eq!(assets.model_meshes.len(), 2);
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
    assert_eq!(scene.stats().texture_image_count, 4);
    assert_eq!(scene.stats().material_asset_count, 6);
}

#[test]
fn placement_lightmap_page_maps_to_a_distinct_shared_model_material() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);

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

    let scene = RenderSceneData::from_world(&world);

    assert_eq!(scene.plan.placements[0].lightmap_texture_indices, vec![2]);
    assert!(scene.plan.placements[1].lightmap_texture_indices.is_empty());
    assert_eq!(
        scene.plan.model_meshes[0].sections[0].lightmap_page,
        Some(0)
    );
    assert_eq!(
        scene.stats().texture_image_count,
        baseline.stats().texture_image_count + 1
    );
    assert_eq!(
        scene.stats().material_asset_count,
        baseline.stats().material_asset_count + 1
    );
}

#[test]
fn placement_baked_light_maps_to_a_distinct_shared_model_material() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);
    let tint = Rgba8 {
        red: 64,
        green: 96,
        blue: 128,
        alpha: 255,
    };

    world.placements[0].baked_light = Some(tint);

    let scene = RenderSceneData::from_world(&world);

    assert_eq!(scene.plan.placements[0].baked_light, Some(tint));
    assert!(
        scene.stats().material_asset_count > baseline.stats().material_asset_count,
        "baked tint must not share a material with unbaked placements"
    );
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
