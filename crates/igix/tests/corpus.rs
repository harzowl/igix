//! End-to-end opt-in corpus invariants through the public facade.

use std::path::PathBuf;

use igix::assets::DataRoot;
use igix::core::MissionPath;
use igix::formats::ilff::ResourceArchive;
use igix::formats::loop_tex::LoopTexture;
use igix::host::ViewerSession;
use igix::render::RenderSceneData;
use igix::settings::Settings;
use igix::world::WorldScene;
use igix_test_support::{corpus_read, corpus_root};

fn validate_loop_archive(relative_path: &str, expected_entries: usize) {
    let bytes = corpus_read(relative_path);
    let archive =
        ResourceArchive::parse(&bytes).unwrap_or_else(|error| panic!("{relative_path}: {error}"));

    assert_eq!(archive.entries().len(), expected_entries, "{relative_path}");

    for entry in archive.entries() {
        let body = entry
            .value()
            .as_body()
            .unwrap_or_else(|| panic!("{relative_path}: {} is not a BODY", entry.name()));
        let texture = LoopTexture::parse(body)
            .unwrap_or_else(|error| panic!("{relative_path}: {}: {error}", entry.name()));

        assert!(
            matches!(texture, LoopTexture::Texture { .. }),
            "{relative_path}: {} is not a v11 texture",
            entry.name()
        );
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_host_summary_and_texture_archives_match_invariants() {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");
    let world = WorldScene::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level1 static world");
    let render_scene = RenderSceneData::from_world(&world);
    let render_stats = render_scene.stats();
    assert_level1_render_assets(&world, &render_scene);
    assert!(world.presentation.hud.has_health_sprites());
    assert!(world.presentation.cursor.has_pointer_sprite());
    assert!(world.presentation.stats.world_loaded.loaded_model_count > 0);
    assert!(world.presentation.stats.world_loaded.loaded_texture_count > 0);
    assert!(
        world
            .presentation
            .stats
            .world_loaded
            .loaded_mesh_section_count
            > 0
    );
    assert_eq!(render_stats.render_model.model_placement_count, 943);
    assert_eq!(render_stats.render_sky.sky_cloud_layer_count, 2);
    assert_eq!(render_stats.render_terrain.terrain_texture_count, 18);
    assert_eq!(render_stats.render_core.lightmap_texture_count, 268);
    assert_eq!(
        render_stats.render_core.warning_count + render_stats.render_core.error_count,
        0
    );

    let mut settings = Settings::default();

    settings.paths.game_dir = PathBuf::from(root.path());

    let session = ViewerSession::builder()
        .settings(settings)
        .world(&world)
        .render_scene(render_scene)
        .build()
        .expect("prepared viewer session");

    assert_level1_hud(&world, &session.initial_hud_text());
    validate_loop_archive("missions/location0/level1/textures/level1.res", 393);
    validate_loop_archive("missions/location0/common/textures/location0.res", 274);
}

/// Checks decoded HUD and cursor image dimensions for level1 rendering.
fn assert_level1_render_assets(world: &WorldScene, render_scene: &RenderSceneData) {
    let hud_sprites = render_scene
        .hud_sprites()
        .expect("decoded status HUD sprites");

    assert_eq!(hud_sprites.background.texture_descriptor.size.width, 64);
    assert_eq!(hud_sprites.background.texture_descriptor.size.height, 78);
    assert_eq!(hud_sprites.fill.texture_descriptor.size.width, 23);
    assert_eq!(hud_sprites.fill.texture_descriptor.size.height, 70);

    let crosshair = hud_sprites
        .crosshair
        .as_ref()
        .expect("decoded crosshair sprite");

    assert!(crosshair.texture_descriptor.size.width > 0);
    assert!(crosshair.texture_descriptor.size.height > 0);

    let cursor_image = render_scene
        .cursor_image()
        .expect("decoded retail pointer image");

    assert_eq!(cursor_image.texture_descriptor.size.width, 20);
    assert_eq!(cursor_image.texture_descriptor.size.height, 22);
    assert_eq!(cursor_image.texture_descriptor.mip_level_count, 1);
    assert_eq!(cursor_image.data.as_ref().map(Vec::len), Some(20 * 22 * 4));
    assert!(world.presentation.cursor.has_pointer_sprite());
}

/// Checks the required level1 HUD summary fields against loaded world stats.
fn assert_level1_hud(world: &WorldScene, hud: &str) {
    let assets_line = format!(
        "Assets: models {} | textures {} | mesh sections {}",
        world.presentation.stats.world_loaded.loaded_model_count,
        world.presentation.stats.world_loaded.loaded_texture_count,
        world
            .presentation
            .stats
            .world_loaded
            .loaded_mesh_section_count
    );

    assert!(hud.contains("Mission: location0/level1"), "{hud}");
    assert!(
        hud.contains(
            "Load: tasks 1360 | placements 429 (Building 26, EditRigidObj 380, Door 23) | HumanPlayer 1"
        ),
        "{hud}"
    );
    assert!(hud.contains(&assets_line), "{hud}");
    assert!(
        hud.contains(
            "Terrain: cells 11022 | triangles 55224 | materials 6 | tile maps 8 | textures 18 | sky layers 2"
        ),
        "{hud}"
    );
    assert!(
        hud.contains(&format!(
            "Camera: position (0.00, {:.2}, 0.00) m | yaw ",
            igix::core::HUMAN_STANDING_TARGET_HEIGHT
        )),
        "{hud}"
    );
    assert!(
        hud.contains(" deg | pitch 0.0 deg | speed 10.00 m/s"),
        "{hud}"
    );
    assert!(hud.contains("Frame: 0.00 ms | 0.0 FPS"), "{hud}");
    assert!(
        hud.contains("Status: warnings 0 | errors 0 | latest: none"),
        "{hud}"
    );
    assert!(
        hud.contains("Hint: Click the focused window to capture the mouse"),
        "{hud}"
    );
}
