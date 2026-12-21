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

    assert_eq!(stats.model_section_mesh_count, 329);
    assert_eq!(stats.model_section_entity_count, 329);
    assert_eq!(stats.presentation_object_count, 8);
    assert_eq!(stats.presentation_variant_count, 16);
    assert_eq!(stats.model_placement_count, world.placements.len());
    assert_eq!(stats.model_placement_count, 943);
    assert_eq!(stats.dynamic_placement_count, 259);
    assert!(stats.model_section_triangle_count > 0);
    assert_eq!(stats.sky_cloud_layer_count, 2);
    assert_eq!(stats.terrain_texture_count, 18);
    assert_eq!(stats.lightmap_texture_count, 268);

    let effect_images = world.effect_art.sprites.len()
        + world.effect_art.decals.len()
        + usize::from(world.effect_art.snow.is_some());
    let expected_images = 3
        + world.terrain_textures.len()
        + world.lightmap_textures.len()
        + world.sky.textures.len()
        + effect_images;

    assert_eq!(world.effect_art.sprites.len(), 4);
    assert_eq!(world.effect_art.decals.len(), 7);
    assert!(world.effect_art.snow.is_some());
    assert_eq!(stats.texture_image_count, expected_images);
    verify_terrain_draws(&world, &scene);
    assert!(stats.material_asset_count > 0);
    assert_eq!(stats.warning_count + stats.error_count, 0);
    assert_eq!(scene.clear_colour(), world.sky.clear_colour);

    let spawn = scene.spawn_camera_transform();

    assert!(spawn.translation.x.abs() < 1.0e-5);
    assert!((spawn.translation.y + 0.466_635_5).abs() < 0.01);
    assert!(spawn.translation.z.abs() < 1.0e-5);
    assert!(
        scene
            .provisional_markers()
            .iter()
            .any(|marker| marker.capability == "render.fog")
    );
    assert_eq!(RenderSceneData::from_world(&world).stats(), stats);
}

fn verify_terrain_draws(world: &WorldScene, scene: &RenderSceneData) {
    use std::collections::BTreeSet;

    let stats = scene.stats();
    let base: BTreeSet<usize> = world
        .terrain
        .mesh_groups
        .iter()
        .filter(|group| group.pass == TerrainPass::Base)
        .map(|group| group.base_texture_index)
        .collect();
    let additive: BTreeSet<usize> = world
        .terrain
        .mesh_groups
        .iter()
        .filter(|group| group.pass == TerrainPass::Additive)
        .map(|group| group.base_texture_index)
        .collect();
    let lightmaps: BTreeSet<usize> = world
        .terrain
        .mesh_groups
        .iter()
        .filter_map(|group| group.lightmap.map(|binding| binding.texture_index))
        .collect();

    assert_eq!(stats.terrain_base_draw_count, base.len());
    assert_eq!(stats.terrain_additive_draw_count, additive.len());
    assert_eq!(stats.terrain_lightmap_draw_count, lightmaps.len());
    assert_eq!(
        stats.terrain_draw_count,
        base.len() + additive.len() + lightmaps.len()
    );
    assert!(stats.terrain_draw_count < world.terrain.mesh_groups.len());
    assert!(stats.terrain_draw_triangle_count > 0);
}
