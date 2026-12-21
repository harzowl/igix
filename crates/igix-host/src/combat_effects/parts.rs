//! Descriptor-to-geometry and descriptor-to-material mapping for effect visuals.

use bevy::mesh::Mesh;
use bevy::prelude::{Handle, Image};
use bevy::prelude::{Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectDescriptor, EffectSprite, SmokeFadeMode};
use igix_render::{EffectArtHandles, EffectMaterial};

use super::geometry::{
    billboard_transform, decal_transform, fallback_material, sprite_material, tracer_material,
    tracer_ribbon_mesh, world_vec,
};
use super::{
    ENGINE_BILLBOARD_DIAMETER_SCALE, ENGINE_DECAL_FALLBACK_ALPHA, ENGINE_DECAL_FALLBACK_COLOUR,
    ENGINE_EXPLOSION_FALLBACK_ALPHA, ENGINE_EXPLOSION_FALLBACK_COLOUR, ENGINE_EXPLOSION_MIN_SCALE,
    ENGINE_IMPACT_FLASH_ALPHA, ENGINE_IMPACT_LETHAL_ALPHA, ENGINE_IMPACT_MIN_SCALE,
    ENGINE_TRACER_THICKNESS,
};
use crate::effect_policy::EffectRenderPolicy;

/// Effect shape and material built from one gameplay descriptor.
pub(super) struct EffectParts {
    /// World-space transform applied to the query mesh.
    pub(super) transform: Transform,

    /// World-space mesh centre used for transparent phase ordering.
    pub(super) sort_center: Vec3,

    /// Descriptor-driven unlit effect material.
    pub(super) material: EffectMaterial,

    /// Optional dynamic tracer mesh replacing the shared quad.
    pub(super) mesh: Option<Mesh>,
}

impl EffectParts {
    /// Builds descriptor geometry and material, or returns `None` to skip it.
    pub(super) fn build(
        descriptor: EffectDescriptor,
        art: Option<&EffectArtHandles>,
        camera_rotation: Quat,
        fallback_image: Handle<Image>,
    ) -> Option<Self> {
        match descriptor {
            EffectDescriptor::Tracer {
                start,
                end,
                start_colour,
                end_colour,
                alpha,
            } => tracer_parts(
                camera_rotation,
                fallback_image,
                TracerPartInput {
                    start,
                    end,
                    start_colour,
                    end_colour,
                    alpha,
                },
            ),
            other => build_card_parts(art, fallback_image, camera_rotation, other),
        }
    }
}

/// Builds billboard, explosion and surface cards from one effect descriptor.
fn build_card_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    camera_rotation: Quat,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    match descriptor {
        EffectDescriptor::Sprite {
            position,
            sprite,
            frame,
            size,
            age_ticks,
            rotation,
            colour,
            fade_mode,
            alpha,
            ..
        } => Some(sprite_parts(
            art,
            fallback_image,
            camera_rotation,
            SpritePartInput {
                billboard_position: position,
                sprite_kind: sprite,
                frame_hint: frame,
                particle_age: age_ticks,
                billboard_size: size,
                screen_rotation: rotation,
                tint: colour,
                fade: fade_mode,
                opacity: alpha,
            },
        )),
        EffectDescriptor::Explosion {
            position,
            expansion,
            radius,
            ..
        } => Some(explosion_parts(
            art,
            fallback_image,
            camera_rotation,
            position,
            expansion,
            radius,
        )),
        other => build_surface_parts(art, fallback_image, other),
    }
}

/// Builds impact and decal quads from one surface-effect descriptor.
fn build_surface_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    descriptor: EffectDescriptor,
) -> Option<EffectParts> {
    match descriptor {
        EffectDescriptor::Impact {
            position,
            normal,
            lethal,
            colour,
            decal_texture,
            decal_scale,
            expansion,
            radius,
            ..
        } => Some(impact_parts(
            art,
            fallback_image,
            ImpactPartInput {
                position,
                normal,
                lethal,
                colour,
                decal_texture,
                decal_scale,
                expansion,
                radius,
            },
        )),
        EffectDescriptor::Decal {
            position,
            normal,
            texture,
            scale,
            alpha,
        } => Some(decal_parts(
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

/// Input values for one authored sprite descriptor.
struct SpritePartInput {
    /// World-space billboard centre in metres.
    billboard_position: WorldVector,

    /// Authored sprite resource selected by the task.
    sprite_kind: EffectSprite,

    /// Optional descriptor frame hint for multi-frame art.
    frame_hint: usize,

    /// Elapsed particle age used for frame advancement.
    particle_age: u32,

    /// Current billboard side length in metres.
    billboard_size: f32,

    /// Screen-space clockwise rotation in radians.
    screen_rotation: f32,

    /// Authored RGB tint applied to the sprite material.
    tint: ColorRgb,

    /// Authored fade mode selecting the blend state.
    fade: SmokeFadeMode,

    /// Blended particle opacity in 0..=1.
    opacity: f32,
}

/// Input values for one fireball/explosion descriptor.
struct TracerPartInput {
    /// Ray start position.
    start: WorldVector,

    /// Ray end position.
    end: WorldVector,

    /// Authored start colour.
    start_colour: ColorRgb,

    /// Authored end colour.
    end_colour: ColorRgb,

    /// Remaining tracer alpha.
    alpha: f32,
}

/// Input values for one impact flash descriptor.
struct ImpactPartInput {
    /// Impact world position.
    position: WorldVector,

    /// Hit surface normal.
    normal: WorldVector,

    /// Whether the hit killed its target.
    lethal: bool,

    /// Authored material tint.
    colour: ColorRgb,

    /// Authored decal texture name.
    decal_texture: String,

    /// Authored decal scale in metres.
    decal_scale: f32,

    /// Normalized impact expansion in 0..=1.
    expansion: f32,

    /// Maximum impact flash radius in metres.
    radius: f32,
}

/// Builds one billboard sprite card from authored sprite art or a white fallback.
fn sprite_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    camera_rotation: Quat,
    input: SpritePartInput,
) -> EffectParts {
    let policy = EffectRenderPolicy::card(input.fade);
    let transform = billboard_transform(
        input.billboard_position,
        camera_rotation,
        input.screen_rotation,
        input.billboard_size,
    );
    let material = art
        .and_then(|art| art.sprite(input.sprite_kind.file_name()))
        .map(|sprite| {
            let frame = selected_frame(sprite, input.frame_hint, input.particle_age);

            sprite_material(
                sprite.image.clone(),
                frame,
                input.tint,
                input.opacity,
                input.fade,
            )
        })
        .unwrap_or_else(|| fallback_material(fallback_image, input.tint, input.opacity, policy));

    EffectParts {
        transform,
        sort_center: transform.translation,
        material,
        mesh: None,
    }
}

/// Selects an authored frame hint or elapsed-time frame for one sprite atlas.
fn selected_frame(
    sprite: &igix_render::EffectSpriteHandles,
    frame_hint: usize,
    age_ticks: u32,
) -> Option<&igix_render::EffectSpriteFrameScene> {
    if sprite.frames.len() <= 1 {
        return sprite.frames.first();
    }

    if frame_hint > 0 {
        return sprite.frames.get(frame_hint.min(sprite.frames.len() - 1));
    }

    sprite.frame_at(age_ticks)
}

/// Builds one explosion fireball card from authored art or a fallback tint.
fn explosion_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    camera_rotation: Quat,
    position: WorldVector,
    expansion: f32,
    radius: f32,
) -> EffectParts {
    let size = (radius * (0.25 + 0.75 * expansion)).max(ENGINE_EXPLOSION_MIN_SCALE)
        * ENGINE_BILLBOARD_DIAMETER_SCALE;
    let alpha = (1.0 - expansion).clamp(0.0, 1.0);
    let transform = billboard_transform(position, camera_rotation, 0.0, size);
    let material = art
        .and_then(|art| art.sprite(EffectSprite::Fireball.file_name()))
        .map(|sprite| {
            let frame = sprite.frames.first();

            sprite_material(
                sprite.image.clone(),
                frame,
                ColorRgb::WHITE,
                alpha.max(ENGINE_EXPLOSION_FALLBACK_ALPHA),
                SmokeFadeMode::Alpha,
            )
        })
        .unwrap_or_else(|| {
            fallback_material(
                fallback_image,
                ENGINE_EXPLOSION_FALLBACK_COLOUR,
                alpha.max(ENGINE_EXPLOSION_FALLBACK_ALPHA),
                EffectRenderPolicy::card(SmokeFadeMode::Alpha),
            )
        });

    EffectParts {
        transform,
        sort_center: transform.translation,
        material,
        mesh: None,
    }
}

/// Builds one tracer ribbon mesh with authored start/end colours.
fn tracer_parts(
    camera_rotation: Quat,
    white_image: Handle<Image>,
    input: TracerPartInput,
) -> Option<EffectParts> {
    let mesh = tracer_ribbon_mesh(
        input.start,
        input.end,
        input.start_colour,
        input.end_colour,
        input.alpha,
        camera_rotation,
        ENGINE_TRACER_THICKNESS,
    )?;
    let material = tracer_material(white_image);
    let sort_center = (world_vec(input.start) + world_vec(input.end)) * 0.5;

    Some(EffectParts {
        transform: Transform::default(),
        sort_center,
        material,
        mesh: Some(mesh),
    })
}

/// Builds one oriented impact flash quad tinted by authored material data.
fn impact_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    input: ImpactPartInput,
) -> EffectParts {
    let alpha = if input.lethal {
        ENGINE_IMPACT_LETHAL_ALPHA
    } else {
        ENGINE_IMPACT_FLASH_ALPHA
    };
    let source_extent = input.radius.max(input.decal_scale);
    let size = (source_extent * (0.25 + 0.75 * input.expansion)).max(ENGINE_IMPACT_MIN_SCALE)
        * ENGINE_BILLBOARD_DIAMETER_SCALE;
    let transform = decal_transform(input.position, input.normal, size);
    let decal_policy = EffectRenderPolicy::decal();
    let material = art
        .and_then(|art| art.decal(&input.decal_texture))
        .map(|texture| {
            sprite_material(
                texture.clone(),
                None,
                input.colour,
                alpha,
                SmokeFadeMode::Alpha,
            )
        })
        .unwrap_or_else(|| fallback_material(fallback_image, input.colour, alpha, decal_policy));

    EffectParts {
        transform,
        sort_center: transform.translation,
        material,
        mesh: None,
    }
}

/// Builds one oriented decal quad from the authored texture or fallback tint.
fn decal_parts(
    art: Option<&EffectArtHandles>,
    fallback_image: Handle<Image>,
    position: WorldVector,
    normal: WorldVector,
    texture: String,
    scale: f32,
    alpha: f32,
) -> EffectParts {
    let size = scale.max(0.0) * ENGINE_BILLBOARD_DIAMETER_SCALE;
    let transform = decal_transform(position, normal, size);
    let material = art
        .and_then(|art| art.decal(&texture))
        .map(|image| {
            sprite_material(
                image.clone(),
                None,
                ColorRgb::WHITE,
                alpha,
                SmokeFadeMode::Alpha,
            )
        })
        .unwrap_or_else(|| {
            fallback_material(
                fallback_image,
                ENGINE_DECAL_FALLBACK_COLOUR,
                alpha * ENGINE_DECAL_FALLBACK_ALPHA,
                EffectRenderPolicy::decal(),
            )
        });

    EffectParts {
        transform,
        sort_center: transform.translation,
        material,
        mesh: None,
    }
}
