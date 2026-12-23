//! Geometry and material builders for individual effect descriptor families.

use super::*;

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

impl EffectParts {
    /// Builds one billboard sprite card from authored sprite art or a white fallback.
    pub(super) fn sprite_parts(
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
            .unwrap_or_else(|| {
                fallback_material(fallback_image, input.tint, input.opacity, policy)
            });

        EffectParts {
            transform,

            sort_center: transform.translation,

            mesh: None,

            material,
        }
    }

    /// Builds one explosion fireball card from authored art or a fallback tint.
    pub(super) fn explosion_parts(
        art: Option<&EffectArtHandles>,

        fallback_image: Handle<Image>,

        camera_rotation: Quat,

        position: WorldVector,

        expansion: f32,

        horizontal_scale: f32,

        vertical_scale: f32,
    ) -> EffectParts {
        let horizontal = (horizontal_scale * (0.25 + 0.75 * expansion))
            .max(ENGINE_EXPLOSION_MIN_SCALE)
            * ENGINE_BILLBOARD_DIAMETER_SCALE;
        let vertical = (vertical_scale * (0.25 + 0.75 * expansion)).max(ENGINE_EXPLOSION_MIN_SCALE)
            * ENGINE_BILLBOARD_DIAMETER_SCALE;

        let alpha = (1.0 - expansion).clamp(0.0, 1.0);

        let transform = billboard_transform(position, camera_rotation, 0.0, 1.0)
            .with_scale(Vec3::new(horizontal, vertical, 1.0));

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

            mesh: None,

            material,
        }
    }

    /// Builds one tracer ribbon mesh with authored start/end colours.
    pub(super) fn tracer_parts(
        camera_rotation: Quat,

        white_image: Handle<Image>,

        input: igix_gameplay::systems::effects::types::ShotTracer,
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

            mesh: Some(mesh),

            material,
        })
    }

    /// Builds one oriented impact flash quad tinted by authored material data.
    pub(super) fn impact_parts(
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
            .unwrap_or_else(|| {
                fallback_material(fallback_image, input.colour, alpha, decal_policy)
            });

        EffectParts {
            transform,

            sort_center: transform.translation,

            mesh: None,

            material,
        }
    }

    /// Builds one oriented decal quad from the authored texture or fallback tint.
    pub(super) fn decal_parts(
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

            mesh: None,

            material,
        }
    }
}
