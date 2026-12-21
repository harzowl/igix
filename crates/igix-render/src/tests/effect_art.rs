//! Render scene tests for effect sprite atlases, decals and snow images.

use bevy::prelude::Handle;
use igix_world::{
    EffectArtScene, EffectSpriteFrameScene, EffectSpriteScene, Rgba8, SceneTexture, TextureSampler,
};

use crate::effect_art::{EffectArtHandles, EffectSpriteHandles};
use crate::scene::RenderSceneData;
use crate::tests::fixture;
use crate::tests::spawn::headless_app;

/// Builds one tiny display-space sprite texture.
fn sprite_texture(name: &str, width: u32, height: u32) -> SceneTexture {
    SceneTexture {
        name: name.to_owned(),
        width,
        height,
        pixels: vec![Rgba8::opaque(255, 128, 64); (width * height) as usize],
        has_alpha: true,
        sampler: TextureSampler::sprite(),
    }
}

/// Builds one synthetic effect art scene with sprite, decal and snow textures.
fn effect_art_scene() -> EffectArtScene {
    EffectArtScene {
        sprites: vec![sprite_scene()],
        decals: vec![sprite_texture("bullethole_concrete.tex", 1, 1)],
        snow: Some(sprite_texture("snow.tex", 1, 1)),
    }
}

/// Builds one two-frame blood sprite scene.
fn sprite_scene() -> EffectSpriteScene {
    EffectSpriteScene {
        file_name: "blood1.spr".to_owned(),
        frames: sprite_frames(),
        texture: sprite_texture("blood1.spr", 2, 1),
    }
}

/// Builds the two half-page sprite frames.
fn sprite_frames() -> Vec<EffectSpriteFrameScene> {
    vec![sprite_frame(0.0, 0.5), sprite_frame(0.5, 1.0)]
}

/// Builds one horizontal half-page sprite frame.
fn sprite_frame(min_u: f32, max_u: f32) -> EffectSpriteFrameScene {
    EffectSpriteFrameScene {
        min_u,
        min_v: 0.0,
        max_u,
        max_v: 1.0,
        width: 1,
        height: 1,
    }
}

#[test]
fn effect_art_images_append_after_scene_textures_and_keep_metadata() {
    let mut world = fixture::synthetic_scene();
    let baseline = RenderSceneData::from_world(&world);
    let baseline_images = baseline.stats().render_core.texture_image_count;

    world.presentation.effect_art = effect_art_scene();

    let scene = RenderSceneData::from_world(&world);
    let plan = &scene.plan.effect_art;

    assert_eq!(
        scene.stats().render_core.texture_image_count,
        baseline_images + 3
    );
    assert_eq!(plan.sprites.len(), 1);
    assert_eq!(plan.sprites[0].file_name, "blood1.spr");
    assert_eq!(plan.sprites[0].frames.len(), 2);
    assert_eq!(plan.decals.len(), 1);
    assert_eq!(plan.decals[0].name, "bullethole_concrete.tex");
    assert!(plan.snow.is_some());

    let assets = scene.assets.as_ref().expect("assets");
    let sprite_image = &assets.images[plan.sprites[0].image_index];

    assert_eq!(sprite_image.texture_descriptor.size.width, 2);
    assert_eq!(sprite_image.texture_descriptor.size.height, 1);
    assert_eq!(sprite_image.texture_descriptor.mip_level_count, 1);
    assert_eq!(
        assets.images[plan.decals[0].image_index]
            .texture_descriptor
            .size
            .width,
        1
    );
}

#[test]
fn effect_sprite_handles_select_advancing_frames_and_clamp_at_last() {
    let handles = EffectSpriteHandles {
        file_name: "blood1.spr".to_owned(),
        image: Handle::default(),
        frames: effect_art_scene().sprites[0].frames.clone(),
    };

    assert_eq!(handles.frame_index_at(0), Some(0));
    assert_eq!(handles.frame_index_at(1), Some(1));
    assert_eq!(handles.frame_index_at(2), Some(1));
    assert_eq!(handles.frame_index_at(100), Some(1));
    assert_eq!(handles.frame_at(1).expect("second frame").max_u, 1.0);
}

#[test]
fn spawn_scene_inserts_uploaded_effect_art_handles() {
    let mut world = fixture::synthetic_scene();

    world.presentation.effect_art = effect_art_scene();

    let scene = RenderSceneData::from_world(&world);
    let mut app = headless_app(scene);

    app.update();

    let handles = app.world().resource::<EffectArtHandles>();

    assert_eq!(handles.sprites.len(), 1);
    assert_eq!(handles.sprites[0].file_name, "blood1.spr");
    assert_eq!(handles.sprites[0].frames.len(), 2);
    assert_eq!(handles.decals.len(), 1);
    assert_eq!(handles.decals[0].name, "bullethole_concrete.tex");
    assert!(handles.snow.is_some());
    assert!(handles.fallback_image.is_some());
    assert!(handles.has_effect_art());
}
