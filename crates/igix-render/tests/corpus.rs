//! Opt-in retail corpus tests for static render scene planning.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_render::RenderSceneData;
use igix_test_support::corpus_root;
use igix_world::{ModelMesh, TerrainPass, WorldScene, load_world};

fn level1_world() -> WorldScene {
    let data_root = DataRoot::open(corpus_root()).expect("retail data root opens");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path parses");

    load_world(&data_root, &mission_path).expect("level1 static world loads")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_render_scene_plan_matches_world_invariants() {
    let world = level1_world();
    let scene = RenderSceneData::from_world(&world);
    let stats = scene.stats();
    let nonempty_sections = count_nonempty_sections(&world);
    let entity_sections = count_placement_sections(&world);

    assert_eq!(stats.model_section_mesh_count, nonempty_sections);
    assert_eq!(stats.model_placement_count, world.placements.len());
    assert_eq!(stats.model_placement_count, 476);
    assert_eq!(stats.model_section_entity_count, entity_sections);
    assert!(stats.model_section_entity_count >= stats.model_section_mesh_count);
    assert_eq!(stats.sky_cloud_layer_count, 2);
    assert_eq!(stats.terrain_texture_count, 18);
    assert_eq!(stats.lightmap_texture_count, 268);

    let texture_tables = [
        world.model_textures.len(),
        world.object_lightmap_textures.len(),
        world.terrain_textures.len(),
        world.lightmap_textures.len(),
        world.sky.textures.len(),
    ];
    let expected_images: usize = 1 + texture_tables.iter().sum::<usize>();

    assert_eq!(stats.texture_image_count, expected_images);
    verify_terrain_draws(&world, &scene);
    assert!(stats.material_asset_count > 0);
    assert_eq!(stats.warning_count + stats.error_count, 0);
    assert_eq!(scene.clear_colour(), world.sky.clear_colour);

    let spawn = scene.spawn_camera_transform();

    assert!(spawn.translation.length() < 1.0e-5);
    assert!(
        scene
            .provisional_markers()
            .iter()
            .any(|marker| marker.capability == "render.fog")
    );
    assert_eq!(RenderSceneData::from_world(&world).stats(), stats);
}

fn count_nonempty_sections(world: &WorldScene) -> usize {
    world.models.iter().map(geometry_section_count).sum()
}

fn count_placement_sections(world: &WorldScene) -> usize {
    world
        .placements
        .iter()
        .map(|placement| geometry_section_count(&world.models[placement.mesh_index]))
        .sum()
}

fn geometry_section_count(model: &ModelMesh) -> usize {
    model
        .sections
        .iter()
        .filter(|section| !section.vertices.is_empty() && !section.indices.is_empty())
        .count()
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
