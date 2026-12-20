//! Synthetic static world assembly tests over temporary data roots.

mod support;

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_world::{
    AlphaTest, BlendMode, CullMode, MaterialDrawState, PlacementKind, Rgba8, TextureAddressMode,
    TextureFilterMode, TextureSampler, WorldScene, build_world,
};

use support::{approx, approx_position};

fn load_synthetic() -> (tempfile::TempDir, WorldScene) {
    let (temp, root, mission) = support::write_default_case();
    let scene = build_world(&root, &mission).expect("synthetic world assembles");

    (temp, scene)
}

#[test]
fn synthetic_world_assembles_transforms_meshes_textures_and_stats() {
    let (_temp, scene) = load_synthetic();

    assert_anchor_and_stats(&scene);
    assert_placements(&scene);
    assert_model_sections(&scene);
    assert_model_texture(&scene);
}

#[test]
fn synthetic_world_is_deterministic_and_exposes_provisional_markers() {
    let (_temp, first) = load_synthetic();
    let (_second_temp, root, mission) = support::write_default_case();
    let second = build_world(&root, &mission).expect("second synthetic build");

    assert_eq!(first, second);
    assert!(!first.provisional_markers().is_empty());
    assert!(
        first
            .provisional_markers()
            .iter()
            .any(|marker| marker.capability == "render.transforms")
    );
    assert!(
        first
            .provisional_markers()
            .iter()
            .any(|marker| marker.capability == "terrain.multi_pass_render")
    );
    assert_eq!(first.terrain.pass_states.base.blend, BlendMode::Opaque);
    assert_eq!(first.terrain.pass_states.base.cull, CullMode::Back);
    assert!(first.terrain.pass_states.base.depth_write);
    assert_eq!(
        first.terrain.pass_states.additive.blend,
        BlendMode::Additive
    );
    assert_eq!(first.terrain.pass_states.additive.cull, CullMode::Back);
    assert!(!first.terrain.pass_states.additive.depth_write);
    assert_eq!(
        first.terrain.pass_states.lightmap.blend,
        BlendMode::Multiply
    );
    assert_eq!(first.terrain.pass_states.lightmap.cull, CullMode::Back);
    assert!(!first.terrain.pass_states.lightmap.depth_write);
    assert_eq!(
        first.terrain.pass_states.base.alpha_test,
        AlphaTest::Disabled
    );

    let sampler = MaterialDrawState::model_section().sampler;

    assert_eq!(sampler, TextureSampler::model());
    assert_eq!(sampler.address_u, TextureAddressMode::Repeat);
    assert_eq!(sampler.mip_filter, TextureFilterMode::Linear);
}

fn assert_anchor_and_stats(scene: &WorldScene) {
    let stats = scene.stats;

    assert_eq!(
        scene.origin_raw,
        RawPosition {
            x: 4096.0,
            y: -8192.0,
            z: 12288.0,
        }
    );
    assert_eq!(
        scene.origin_engine,
        EnginePosition {
            x: 1.0,
            y: 3.0,
            z: 2.0,
        }
    );
    assert_eq!(scene.spawn.model, "prop");
    assert_eq!(scene.spawn.team, 1);
    assert_eq!(
        scene.spawn.render_position,
        RenderPosition {
            x: 0.0,
            y: 1.618,
            z: 0.0,
        }
    );
    assert!(approx(scene.spawn.camera_yaw, 0.5 + std::f32::consts::PI));
    assert_eq!(scene.spawn.camera_pitch, 0.0);
    assert_eq!(
        scene.spawn_transform().translation,
        scene.spawn.render_position
    );
    assert_eq!(stats.building_count, 2);
    assert_eq!(stats.rigid_object_count, 1);
    assert_eq!(stats.door_count, 1);
    assert_eq!(stats.static_placement_count, 4);
    assert_eq!(stats.human_player_count, 1);
    assert_eq!(stats.loaded_model_count, 1);
    assert_eq!(stats.loaded_texture_count, 1);
    assert_eq!(stats.loaded_mesh_section_count, 2);
    assert_eq!(stats.raw_task_count, 0);
    assert_eq!(stats.warning_count, 0);
    assert_eq!(stats.error_count, 0);
    assert_eq!(scene.models.len(), 1);
    assert_eq!(scene.placements.len(), 4);
    assert_eq!(scene.model_textures.len(), 1);
}

fn assert_placements(scene: &WorldScene) {
    let order: Vec<usize> = scene.placements.iter().map(|p| p.raw_task_index).collect();

    assert_eq!(order, vec![0, 1, 2, 3]);
    assert_eq!(scene.placements[0].kind, PlacementKind::Building);
    assert_eq!(scene.placements[1].kind, PlacementKind::RigidObject);
    assert_eq!(scene.placements[2].kind, PlacementKind::Door);
    assert_eq!(scene.placements[3].kind, PlacementKind::Building);
    assert!(approx_position(
        scene.placements[0].transform.translation,
        (2.0, 0.5, -1.0)
    ));
    assert!(approx_position(
        scene.placements[1].transform.translation,
        (-1.0, 0.0, 0.0)
    ));
    assert!(approx_position(
        scene.placements[2].transform.translation,
        (0.0, 0.0, -2.0)
    ));
    assert!(approx_position(
        scene.placements[3].transform.translation,
        (1.0, 1.0, 0.0)
    ));
    assert_eq!(scene.placements[0].mesh_index, 0);
    assert_eq!(scene.placements[1].mesh_index, 0);
    assert_eq!(
        scene.placements[0].source_position,
        RawPosition {
            x: 12288.0,
            y: -4096.0,
            z: 14336.0,
        }
    );

    let transformed = scene.placements[0]
        .transform
        .transform_point(RenderPosition {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        });

    assert!(approx_position(transformed, (2.0, 0.5, -2.0)));
    assert_eq!(
        scene.placements[0].local_radius,
        scene.models[0].bounding_radius
    );
    assert!(
        scene
            .placements
            .iter()
            .all(|placement| placement.baked_vertex_colours.is_some())
    );
    assert!(
        scene.placements[0].render_bounds.min.x
            <= scene.models[0].bounds.expect("bounds").min.x + 10.0
    );
}

fn assert_model_sections(scene: &WorldScene) {
    let model = &scene.models[0];

    assert_eq!(model.model_name, "prop");
    assert_eq!(model.sections.len(), 2);
    assert!(model.bounding_radius > 0.0);
    assert!(model.bounds.is_some());

    let textured = &model.sections[0];

    assert_eq!(textured.texture_slot, Some(0));
    assert_eq!(textured.texture_name.as_deref(), Some("tex_a"));
    assert_eq!(textured.texture_index, Some(0));
    assert_eq!(textured.raw_header[0], 0xaa);
    assert_eq!(textured.raw_header.len(), 0x1c);
    assert_eq!(textured.draw_state, MaterialDrawState::model_section());
    assert_eq!(textured.vertices.len(), 3);
    assert_eq!(textured.indices, vec![0, 1, 2]);
    assert!(approx_position(
        textured.vertices[0].position,
        (1.0, 0.0, 0.0)
    ));
    assert!(approx(textured.vertices[0].normal.y, 1.0));
    assert!(approx(textured.vertices[0].uv.u, 0.0));
    assert_eq!(textured.vertices[0].secondary_uv, None);
    assert_eq!(
        textured.vertices[0].colour,
        Rgba8 {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 255,
        }
    );

    let untextured = &model.sections[1];

    assert_eq!(untextured.texture_slot, None);
    assert_eq!(untextured.texture_name, None);
    assert_eq!(untextured.texture_index, None);
    assert!(approx_position(
        untextured.vertices[0].position,
        (0.0, 0.0, -1.0)
    ));
    assert!(approx(untextured.vertices[0].normal.x, 1.0));
}

fn assert_model_texture(scene: &WorldScene) {
    let texture = &scene.model_textures[0];

    assert_eq!(texture.name, "tex_a");
    assert_eq!((texture.width, texture.height), (2, 2));
    assert_eq!(texture.pixels.len(), 4);
    assert!(!texture.has_alpha);
    assert_eq!(texture.sampler, TextureSampler::model());
    assert_eq!(
        texture.pixels[0],
        Rgba8 {
            red: 255,
            green: 0,
            blue: 0,
            alpha: 255,
        }
    );
}
