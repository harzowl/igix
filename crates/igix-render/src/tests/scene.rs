use igix_world::{Rgba8, SceneColor, SceneTexture, TextureSampler};

use crate::mesh::sky_dome_mesh;
use crate::scene::RenderSceneData;
use crate::tests::approx;
use crate::tests::fixture;

/// Builds one render scene from a synthetic world fixture.
fn build_scene(world: &igix_world::WorldScene) -> RenderSceneData {
    RenderSceneData::from_world(world)
}

#[test]
fn synthetic_scene_plan_matches_model_terrain_and_texture_counts() {
    let world = fixture::synthetic_scene();
    let scene = build_scene(&world);
    let stats = scene.stats();

    assert_eq!(stats.render_model.model_section_mesh_count, 1);
    assert_eq!(stats.render_model.model_section_triangle_count, 4);
    assert_eq!(stats.render_model.model_placement_count, 2);
    assert_eq!(stats.render_model.model_section_entity_count, 1);
    assert_eq!(stats.render_core.skipped_empty_section_count, 1);
    assert_eq!(stats.render_terrain.terrain_draw_count, 3);
    assert_eq!(stats.render_terrain.terrain_base_draw_count, 1);
    assert_eq!(stats.render_terrain.terrain_additive_draw_count, 1);
    assert_eq!(stats.render_terrain.terrain_lightmap_draw_count, 1);
    assert_eq!(stats.render_terrain.terrain_draw_triangle_count, 2);
    assert_eq!(stats.render_terrain.terrain_texture_count, 1);
    assert_eq!(stats.render_core.lightmap_texture_count, 1);
    assert_eq!(stats.render_sky.sky_texture_count, 1);
    assert_eq!(stats.render_sky.sky_cloud_layer_count, 2);
    assert_eq!(stats.render_core.texture_image_count, 6);
    assert_eq!(stats.render_core.material_asset_count, 7);
    assert_eq!(stats.render_core.warning_count, 0);
    assert_eq!(stats.render_core.error_count, 0);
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

    world.presentation.sky.dome_environment.cloud_layers.clear();
    world.presentation.sky.dome_environment.textures.clear();

    let scene = RenderSceneData::from_world(&world);

    assert_eq!(scene.stats().render_sky.sky_cloud_layer_count, 0);
    assert_eq!(scene.stats().render_sky.sky_texture_count, 0);
    assert_eq!(scene.stats().render_core.texture_image_count, 5);
    assert_eq!(scene.stats().render_core.material_asset_count, 5);
}

#[test]
fn same_material_sections_merge_into_one_model_group() {
    let mut world = fixture::synthetic_scene();
    let first = world.geometry.models[0].sections[0].clone();

    world.geometry.models[0].sections[1] = first;

    let scene = build_scene(&world);
    let stats = scene.stats();

    assert_eq!(stats.render_model.model_section_mesh_count, 1);
    assert_eq!(stats.render_model.model_section_entity_count, 1);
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

fn assert_batch_lighting_states(scene: &RenderSceneData) {
    assert!(
        scene
            .plan
            .model_batches
            .iter()
            .any(|batch| !batch.lightmapped && batch.state.lighting_enabled)
    );
    assert!(
        scene
            .plan
            .model_batches
            .iter()
            .filter(|batch| batch.lightmapped)
            .all(|batch| !batch.state.lighting_enabled)
    );
}

#[test]
fn placement_lightmap_page_maps_to_a_distinct_shared_model_material() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);

    fixture::add_object_lightmap_page(&mut world);

    let scene = RenderSceneData::from_world(&world);
    let lightmapped = scene
        .plan
        .model_batches
        .iter()
        .filter(|batch| batch.lightmapped)
        .count();

    assert_eq!(scene.plan.model_batches.len(), 2);
    assert_eq!(lightmapped, 1);
    assert_batch_lighting_states(&scene);
    assert_eq!(
        scene.stats().render_core.texture_image_count,
        baseline.stats().render_core.texture_image_count
    );
    assert_eq!(
        scene.stats().render_core.material_asset_count,
        baseline.stats().render_core.material_asset_count + 1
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
    assert_eq!(atlas.texture_descriptor.size.height, 32);

    let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv_b)) =
        assets.model_meshes[batch.mesh_index].attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("secondary UV attribute expected");
    };

    assert!(approx(uv_b[0][0], 8.0 / 1024.0));
    assert!(approx(uv_b[0][1], 8.0 / 32.0));
}

#[test]
fn atlas_mips_stay_inside_aligned_padded_blocks() {
    let scene = scene_with_neighbouring_model_textures();
    let assets = scene.assets.as_ref().expect("assets");
    let atlas = &assets.images[scene.plan.model_atlas_index];

    assert_eq!(atlas.texture_descriptor.mip_level_count, 4);
    assert_eq!(atlas.texture_descriptor.size.width, 2048);
    assert_eq!(atlas.texture_descriptor.size.height, 32);

    let data = atlas.data.as_deref().expect("atlas data");
    let level3 = (2048 * 32 + 1024 * 16 + 512 * 8) * 4;

    for y in 0..3 {
        for x in 0..3 {
            assert_mip_colour(data, level3, x, y, [128, 128, 64, 223]);
        }
    }

    for y in 0..3 {
        for x in 3..6 {
            assert_mip_colour(data, level3, x, y, [255, 255, 255, 255]);
        }
    }
}

/// Builds a scene whose model atlas packs a textured page beside a white page.
fn scene_with_neighbouring_model_textures() -> RenderSceneData {
    let mut world = fixture::synthetic_scene();
    let neighbor = SceneTexture {
        name: "neighbor".to_owned(),
        width: 2,
        height: 2,
        pixels: vec![Rgba8::opaque(255, 255, 255); 4],
        has_alpha: false,
        sampler: TextureSampler::model(),
    };

    world.geometry.model_textures.push(neighbor);

    RenderSceneData::from_world(&world)
}

/// Asserts one level-three atlas texel colour.
fn assert_mip_colour(data: &[u8], offset: usize, x: usize, y: usize, expected: [u8; 4]) {
    let index = offset + (y * 256 + x) * 4;
    let pixel = [
        data[index],
        data[index + 1],
        data[index + 2],
        data[index + 3],
    ];

    for (actual, expected) in pixel.iter().zip(expected) {
        assert!(approx(f32::from(*actual), f32::from(expected)));
    }
}

#[test]
fn object_lighting_effect_splits_and_preserves_model_batches() {
    let mut world = fixture::synthetic_scene();
    let effect = igix_world::PlacementLightingEffect {
        ambient: SceneColor::new(0.25, 0.5, 0.75),
        angular: SceneColor::new(0.8, 0.6, 0.4),
    };

    world.geometry.placements[0].shading.lighting_effect = effect;

    let scene = RenderSceneData::from_world(&world);
    let authored = scene
        .plan
        .model_batches
        .iter()
        .find(|batch| batch.object_lighting == effect)
        .expect("authored effect batch");
    let default = scene
        .plan
        .model_batches
        .iter()
        .find(|batch| batch.object_lighting == igix_world::PlacementLightingEffect::default())
        .expect("default effect batch");

    assert_eq!(scene.plan.model_batches.len(), 2);
    assert_ne!(authored.mesh_index, default.mesh_index);
}

#[test]
fn lit_model_batches_ignore_baked_terrain_fallback_colours() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);
    let baked = vec![Rgba8::opaque(64, 96, 128); 6];

    world.geometry.placements[0].shading.baked_vertex_colours = Some(baked.clone());
    world.geometry.placements[1].shading.baked_vertex_colours = Some(baked);

    let scene = RenderSceneData::from_world(&world);
    let batch = &scene.plan.model_batches[0];
    let mesh = &scene.assets.as_ref().expect("assets").model_meshes[batch.mesh_index];
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("vertex colour attribute expected");
    };

    assert!(batch.state.lighting_enabled);
    assert_eq!(
        scene.stats().render_core.material_asset_count,
        baseline.stats().render_core.material_asset_count
    );
    assert!(colours.iter().all(|colour| {
        approx(colour[0], 1.0) && approx(colour[1], 1.0) && approx(colour[2], 1.0)
    }));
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
        "render.effect_presentation",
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

    let dome = sky_dome_mesh(&world.presentation.sky);

    assert_eq!(dome.count_vertices(), 282);
}
