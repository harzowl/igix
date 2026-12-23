//! Descriptor-to-geometry and descriptor-to-material mapping for effect visuals.

use bevy::mesh::Mesh;
use bevy::prelude::{Handle, Image};
use bevy::prelude::{Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectDescriptor, EffectSprite, SmokeFadeMode};
use igix_render::{EffectArtHandles, EffectMaterial};

use super::geometry::{
    EffectCameraView, billboard_transform, decal_transform, fallback_material,
    min_screen_billboard_size, sprite_material, tracer_material, tracer_ribbon_mesh, world_vec,
};
use super::{
    ENGINE_BILLBOARD_DIAMETER_SCALE, ENGINE_DECAL_FALLBACK_ALPHA, ENGINE_DECAL_FALLBACK_COLOUR,
    ENGINE_EXPLOSION_FALLBACK_ALPHA, ENGINE_EXPLOSION_FALLBACK_COLOUR, ENGINE_EXPLOSION_MIN_SCALE,
    ENGINE_IMPACT_FLASH_ALPHA, ENGINE_IMPACT_LETHAL_ALPHA, ENGINE_IMPACT_MIN_SCALE,
    ENGINE_TRACER_THICKNESS,
};
use crate::effect_policy::EffectRenderPolicy;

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
        fallback_image: Handle<Image>,
    ) -> Option<Self> {
        match descriptor {
            EffectDescriptor::Tracer {
                start,
                end,
                start_colour,
                end_colour,
                alpha,
                ..
            } => EffectParts::tracer_parts(
                camera.rotation(),
                fallback_image,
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
            ),
            other => build_card_parts(art, fallback_image, camera, other),
        }
    }
}

/// Builds billboard, explosion and surface cards from one effect descriptor.
fn build_card_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    camera: &EffectCameraView,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    match descriptor {
        EffectDescriptor::Sprite { .. } => {
            build_sprite_card_parts(art, fallback_image, camera, descriptor)
        }
        EffectDescriptor::Explosion { .. } => {
            build_explosion_card_parts(art, fallback_image, camera.rotation(), descriptor)
        }
        other => build_surface_parts(art, fallback_image, other),
    }
}

/// Builds one billboard sprite card from a sprite descriptor.
fn build_sprite_card_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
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

    Some(EffectParts::sprite_parts(
        art,
        fallback_image,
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
    ))
}

/// Builds one expanding fireball card from an explosion descriptor.
fn build_explosion_card_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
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

    Some(EffectParts::explosion_parts(
        art,
        fallback_image,
        camera_rotation,
        position,
        expansion,
        horizontal_scale,
        vertical_scale,
    ))
}

/// Builds impact and decal quads from one surface-effect descriptor.
fn build_surface_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    if matches!(descriptor, EffectDescriptor::Impact { .. }) {
        return build_impact_surface(art, fallback_image, descriptor);
    }

    match descriptor {
        EffectDescriptor::Decal {
            position,
            normal,
            texture,
            scale,
            alpha,
            ..
        } => Some(EffectParts::decal_parts(
            art,
            fallback_image,
            position,
            normal,
            texture,
            scale,
            alpha,
        )),
        _ => None,
    }
}

/// Builds one impact surface part from an impact descriptor.
fn build_impact_surface(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    let EffectDescriptor::Impact {
        position,
        normal,
        lethal,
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

    Some(surface_impact_parts(
        art,
        fallback_image,
        ImpactPartInput {
            position,
            normal,
            colour,
            lethal,
            decal_texture,
            decal_scale,
            expansion,
            radius,
        },
    ))
}

/// Builds one impact part from a grouped surface request.
fn surface_impact_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    input: ImpactPartInput,
) -> EffectParts {
    EffectParts::impact_parts(art, fallback_image, input)
}
