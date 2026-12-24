//! Descriptor-to-geometry and descriptor-to-material mapping for effect visuals.

use bevy::mesh::Mesh;
use bevy::prelude::{Handle, Image};
use bevy::prelude::{Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectDescriptor, EffectSprite, SmokeFadeMode};
use igix_render::{EffectArtHandles, EffectMaterial};

use super::ENGINE_BILLBOARD_DIAMETER_SCALE;
use super::geometry::{
    EffectCameraView, billboard_transform, decal_material, decal_transform,
    min_screen_billboard_size, sprite_material, tracer_material, world_vec,
};

mod builders;
mod inputs;

use inputs::SpritePartInput;

/// Effect shape and material built from one gameplay descriptor.
pub(super) struct EffectParts {
    /// World-space transform applied to the query mesh.
    pub(super) transform: Transform,

    /// World-space mesh centre used for transparent phase ordering.
    pub(super) sort_center: Vec3,

    /// Optional dynamic tracer mesh replacing the shared quad.
    pub(super) mesh: Option<Mesh>,

    /// Descriptor-driven unlit effect material.
    pub(super) material: EffectMaterial,
}

impl EffectParts {
    /// Builds descriptor geometry and material, or returns `None` to skip it.
    pub(super) fn build(
        descriptor: EffectDescriptor,
        art: Option<&EffectArtHandles>,
        camera: &EffectCameraView,
        white_image: Option<&Handle<Image>>,
    ) -> Option<Self> {
        match descriptor {
            EffectDescriptor::Tracer {
                start,
                end,
                start_colour,
                end_colour,
                start_fraction,
                end_fraction,
                alpha,
            } => {
                let Some(white_image) = white_image else {
                    tracing::warn!("combat tracer skipped: missing white tracer image");

                    return None;
                };

                EffectParts::tracer_parts(
                    camera,
                    white_image.clone(),
                    igix_gameplay::systems::effects::types::ShotTracer {
                        start,
                        end,
                        start_colour,
                        end_colour,
                        start_fraction,
                        end_fraction,
                        age_ticks: 0,
                        age_fraction: 0.0,
                        life_ticks: 0,
                        alpha,
                    },
                )
            }
            other => build_card_parts(art, camera, other),
        }
    }
}

/// Builds billboard, explosion and surface cards from one effect descriptor.
fn build_card_parts(
    art: Option<&EffectArtHandles>,
    camera: &EffectCameraView,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    match descriptor {
        EffectDescriptor::Sprite { .. } => build_sprite_card_parts(art, camera, descriptor),
        EffectDescriptor::Explosion { .. } => {
            build_explosion_card_parts(art, camera.rotation(), descriptor)
        }
        other => build_surface_parts(art, other),
    }
}

/// Builds one billboard sprite card from a sprite descriptor.
fn build_sprite_card_parts(
    art: Option<&EffectArtHandles>,
    camera: &EffectCameraView,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    let EffectDescriptor::Sprite {
        position,
        sprite,
        frame,
        size,
        age_ticks,
        rotation,
        alpha,
        colour,
        fade_mode,
        min_screen_half_pixels,
        ..
    } = descriptor
    else {
        return None;
    };

    // Recovered particle size is the projected card half-extent.
    let billboard_side = size.current * ENGINE_BILLBOARD_DIAMETER_SCALE;
    let billboard_size =
        min_screen_billboard_size(billboard_side, min_screen_half_pixels, position, camera);

    let Some(art) = art else {
        tracing::warn!("sprite effect skipped: missing effect art handles");

        return None;
    };

    EffectParts::sprite_parts(
        art,
        camera.rotation(),
        SpritePartInput {
            billboard_position: position,
            sprite_kind: sprite,
            frame_hint: frame,
            particle_age: age_ticks,
            billboard_size,
            screen_rotation: rotation,
            opacity: alpha,
            tint: colour,
            fade: fade_mode,
        },
    )
}

/// Builds one expanding fireball card from an explosion descriptor.
fn build_explosion_card_parts(
    art: Option<&EffectArtHandles>,
    camera_rotation: Quat,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    let EffectDescriptor::Explosion {
        position,
        expansion,
        horizontal_scale,
        vertical_scale,
        fireballs,
        ..
    } = descriptor
    else {
        return None;
    };

    // Recovered `Explosion0` stores fragments at +0x68 and fireballs at +0x6c.
    // Only a non-zero fireball budget creates expanding fireball cards.
    if fireballs == 0 {
        return None;
    }

    let Some(art) = art else {
        tracing::warn!("explosion effect skipped: missing effect art handles");

        return None;
    };

    EffectParts::explosion_parts(
        art,
        camera_rotation,
        position,
        expansion,
        horizontal_scale,
        vertical_scale,
    )
}

/// Builds one oriented decal quad from a surface-effect descriptor.
fn build_surface_parts(
    art: Option<&EffectArtHandles>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    let EffectDescriptor::Decal {
        position,
        normal,
        texture,
        scale,
        alpha,
        ..
    } = descriptor
    else {
        return None;
    };
    let art = art?;

    EffectParts::decal_parts(art, position, normal, texture, scale, alpha)
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Transform;
    use igix_gameplay::player::WorldVector;
    use igix_gameplay::systems::EffectDescriptor;
    use igix_render::{
        EffectArtHandles, EffectBlendMode, EffectSpriteFrameScene, EffectSpriteHandles,
    };

    use super::EffectParts;
    use crate::combat_effects::geometry::EffectCameraView;
    use crate::tests::approx;

    fn sample_camera() -> EffectCameraView {
        EffectCameraView {
            transform: Transform::IDENTITY,
            tan_half_fov_y: None,
            viewport_height: None,
        }
    }

    fn sample_explosion(fireballs: u32) -> EffectDescriptor {
        EffectDescriptor::Explosion {
            position: WorldVector::ZERO,
            expansion: 0.25,
            radius: 1.0,
            falloff_radius: 0.0,
            horizontal_scale: 1.0,
            vertical_scale: 1.0,
            damage_scale: 1.0,
            fireballs,
        }
    }

    fn fireball_art() -> EffectArtHandles {
        EffectArtHandles {
            sprites: vec![EffectSpriteHandles {
                file_name: "fireball.spr".to_owned(),
                image: Default::default(),
                frames: vec![EffectSpriteFrameScene {
                    min_u: 0.0,
                    min_v: 0.0,
                    max_u: 1.0,
                    max_v: 1.0,
                    width: 32,
                    height: 32,
                }],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn effect_parts_fail_closed_without_authored_art() {
        let camera = sample_camera();
        let decal = EffectDescriptor::Decal {
            position: WorldVector::ZERO,
            normal: WorldVector::vertical(1.0),
            texture: "missing.tex".to_owned(),
            scale: 0.2,
            alpha: 1.0,
        };

        assert!(EffectParts::build(sample_explosion(1), None, &camera, None).is_none());
        assert!(
            EffectParts::build(decal, Some(&EffectArtHandles::default()), &camera, None).is_none()
        );
    }

    #[test]
    fn explosion_card_uses_additive_fireball_blend() {
        let camera = sample_camera();
        let parts = EffectParts::build(sample_explosion(1), Some(&fireball_art()), &camera, None)
            .expect("explosion parts with fireball art");

        assert_eq!(parts.material.blend_mode(), EffectBlendMode::Additive);
        assert!(approx(parts.material.tint().alpha, 0.75));
    }

    #[test]
    fn explosion_card_is_skipped_without_fireballs() {
        let camera = sample_camera();

        assert!(
            EffectParts::build(sample_explosion(0), Some(&fireball_art()), &camera, None).is_none()
        );
    }

    #[test]
    fn sprite_particle_expands_half_extent_to_full_billboard_side() {
        let camera = sample_camera();
        let sprite = EffectDescriptor::Sprite {
            position: WorldVector::ZERO,
            sprite: igix_gameplay::systems::EffectSprite::Fireball,
            frame: 0,
            size: igix_gameplay::systems::SpriteSizeState {
                current: 0.7,
                base: 0.7,
                delta: 0.0,
            },
            age_ticks: 0,
            life_ticks: 30,
            rotation: 0.0,
            alpha: 1.0,
            colour: igix_gameplay::ColorRgb::WHITE,
            fade_mode: igix_gameplay::systems::SmokeFadeMode::Alpha,
            min_screen_half_pixels: Some(0.5),
        };
        let parts = EffectParts::build(sprite, Some(&fireball_art()), &camera, None)
            .expect("sprite parts with fireball art");

        assert!(approx(parts.transform.scale.x, 1.4));
    }
}
