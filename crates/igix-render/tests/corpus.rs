//! Opt-in retail corpus tests for static render scene planning.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_render::RenderSceneData;
use igix_test_support::corpus_root;
use igix_world::{TerrainPass, WorldScene};

fn level1_world() -> WorldScene {
    let data_root = DataRoot::open(corpus_root()).expect("retail data root opens");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path parses");

    WorldScene::builder()
        .root(&data_root)
        .mission(&mission_path)
        .build()
        .expect("level1 static world loads")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_render_scene_plan_matches_world_invariants() {
    let world = level1_world();
    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();

    assert_eq!(stats.render_model.model_section_mesh_count, 414);
    assert_eq!(stats.render_model.model_section_entity_count, 414);
    assert_eq!(stats.render_presentation.presentation_object_count, 27);
    assert_eq!(stats.render_presentation.presentation_variant_count, 78);
    assert_eq!(
        stats.render_model.model_placement_count,
        world.geometry.placements.len()
    );
    assert_eq!(stats.render_model.model_placement_count, 943);
    assert_eq!(stats.render_core.dynamic_placement_count, 259);
    assert!(stats.render_model.model_section_triangle_count > 0);
    assert_eq!(stats.render_sky.sky_cloud_layer_count, 2);
    assert_eq!(stats.render_terrain.terrain_texture_count, 18);
    assert_eq!(stats.render_core.lightmap_texture_count, 268);

    let expected_images = expected_image_count(&world);

    assert_effect_art(&world);
    assert_eq!(stats.render_core.texture_image_count, expected_images);
    verify_terrain_draws(&world, &scene);
    assert!(stats.render_core.material_asset_count > 0);
    assert_eq!(
        stats.render_core.warning_count + stats.render_core.error_count,
        0
    );
    assert_eq!(scene.clear_colour(), world.presentation.sky.clear_colour);

    let spawn = scene.spawn_camera_transform();

    assert!(spawn.translation.x.abs() < 1.0e-5);
    assert!((spawn.translation.y - igix_core::HUMAN_STANDING_TARGET_HEIGHT as f32).abs() < 1.0e-6);
    assert!(spawn.translation.z.abs() < 1.0e-5);
    assert!(
        scene
            .provisional_markers()
            .iter()
            .any(|marker| marker.capability == "render.fog")
    );
    assert_eq!(RenderSceneData::from_world(&world).stats(), stats);
}

/// Asserts decoded retail effect art counts and the concrete dust sprite.
fn assert_effect_art(world: &WorldScene) {
    let art = &world.presentation.effect_art;

    assert_eq!(art.sprites.len(), 5);
    assert!(art.sprite("concrete1.spr").is_some());
    assert_eq!(art.decals.len(), 7);
    assert!(art.snow.is_some());
}

/// Counts global image table entries expected from terrain, sky and effect art.
fn expected_image_count(world: &WorldScene) -> usize {
    let effect_images = world.presentation.effect_art.image_count();

    3 + world.geometry.terrain_textures.len()
        + world.geometry.lightmap_textures.len()
        + world.presentation.sky.dome_environment.textures.len()
        + effect_images
}

fn verify_terrain_draws(world: &WorldScene, scene: &RenderSceneData) {
    let stats = scene.stats();
    let terrain = &world.geometry.terrain;
    let base = terrain.pass_texture_indices(TerrainPass::Base);
    let additive = terrain.pass_texture_indices(TerrainPass::Additive);
    let lightmaps = terrain.lightmap_texture_indices();

    assert_eq!(stats.render_terrain.terrain_base_draw_count, base.len());
    assert_eq!(
        stats.render_terrain.terrain_additive_draw_count,
        additive.len()
    );
    assert_eq!(
        stats.render_terrain.terrain_lightmap_draw_count,
        lightmaps.len()
    );
    assert_eq!(
        stats.render_terrain.terrain_draw_count,
        base.len() + additive.len() + lightmaps.len()
    );
    assert!(
        stats.render_terrain.terrain_draw_count < world.geometry.terrain.geometry.mesh_groups.len()
    );
    assert!(stats.render_terrain.terrain_draw_triangle_count > 0);
}
