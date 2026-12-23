//! Descriptor-to-geometry and descriptor-to-material mapping for effect visuals.

use bevy::mesh::Mesh;
use bevy::prelude::{Handle, Image};
use bevy::prelude::{Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectDescriptor, EffectSprite, SmokeFadeMode};
use igix_render::{EffectArtHandles, EffectMaterial};

use super::geometry::{
    EffectCameraView, billboard_transform, decal_transform, min_screen_billboard_size,
    sprite_material, tracer_material, tracer_ribbon_mesh, world_vec,
};
use super::{ENGINE_BILLBOARD_DIAMETER_SCALE, RECOVERED_TRACER_THICKNESS_METRES};

mod builders;
mod inputs;

use inputs::{ImpactPartInput, SpritePartInput};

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
                alpha,
                ..
            } => {
                let Some(white_image) = white_image else {
                    tracing::warn!("combat tracer skipped: missing white ribbon image");

                    return None;
                };

                EffectParts::tracer_parts(
                    camera.rotation(),
                    white_image.clone(),
                    igix_gameplay::systems::effects::types::ShotTracer {
                        start,
                        end,
                        start_colour,
                        end_colour,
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
    let billboard_size =
        min_screen_billboard_size(size.current, min_screen_half_pixels, position, camera);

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
        ..
    } = descriptor
    else {
        return None;
    };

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

/// Builds impact and decal quads from one surface-effect descriptor.
fn build_surface_parts(
    art: Option<&EffectArtHandles>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    if matches!(descriptor, EffectDescriptor::Impact { .. }) {
        return build_impact_surface(art, descriptor);
    }

    match descriptor {
        EffectDescriptor::Decal {
            position,
            normal,
            texture,
            scale,
            alpha,
            ..
        } => {
            let art = art?;

            EffectParts::decal_parts(art, position, normal, texture, scale, alpha)
        }
        _ => None,
    }
}

/// Builds one impact surface part from an impact descriptor.
fn build_impact_surface(
    art: Option<&EffectArtHandles>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    let EffectDescriptor::Impact {
        position,
        normal,
        expansion,
        radius,
        colour,
        decal_texture,
        decal_scale,
        ..
    } = descriptor
    else {
        return None;
    };

    let art = art?;

    surface_impact_parts(
        art,
        ImpactPartInput {
            position,
            normal,
            colour,
            decal_texture,
            decal_scale,
            expansion,
            radius,
        },
    )
}

/// Builds one impact part from a grouped surface request.
fn surface_impact_parts(art: &EffectArtHandles, input: ImpactPartInput) -> Option<EffectParts> {
    EffectParts::impact_parts(art, input)
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Transform;
    use igix_gameplay::player::WorldVector;
    use igix_gameplay::systems::EffectDescriptor;
    use igix_render::EffectArtHandles;

    use super::EffectParts;
    use crate::combat_effects::geometry::EffectCameraView;

    #[test]
    fn effect_parts_fail_closed_without_authored_art() {
        let camera = EffectCameraView {
            transform: Transform::IDENTITY,
            tan_half_fov_y: None,
            viewport_height: None,
        };
        let explosion = EffectDescriptor::Explosion {
            position: WorldVector::ZERO,
            expansion: 0.25,
            radius: 1.0,
            falloff_radius: 0.0,
            horizontal_scale: 1.0,
            vertical_scale: 1.0,
            damage_scale: 1.0,
            fireballs: 1,
            fireballs_left: 1,
        };
        let decal = EffectDescriptor::Decal {
            position: WorldVector::ZERO,
            normal: WorldVector::vertical(1.0),
            texture: "missing.tex".to_owned(),
            scale: 0.2,
            alpha: 1.0,
        };

        assert!(EffectParts::build(explosion, None, &camera, None).is_none());
        assert!(
            EffectParts::build(decal, Some(&EffectArtHandles::default()), &camera, None).is_none()
        );
    }
}
