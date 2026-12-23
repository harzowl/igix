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
    /// Builds one billboard sprite card from authored sprite art.
    pub(super) fn sprite_parts(
        art: &EffectArtHandles,
        camera_rotation: Quat,
        input: SpritePartInput,
    ) -> Option<EffectParts> {
        let Some(sprite_handles) = art.sprite(input.sprite_kind.file_name()) else {
            tracing::warn!(
                sprite = input.sprite_kind.file_name(),
                "sprite effect skipped: missing authored sprite art"
            );

            return None;
        };
        let transform = billboard_transform(
            input.billboard_position,
            camera_rotation,
            input.screen_rotation,
            input.billboard_size,
        );
        let frame = selected_frame(sprite_handles, input.frame_hint, input.particle_age);
        let material = sprite_material(
            sprite_handles.image.clone(),
            frame,
            input.tint,
            input.opacity,
            input.fade,
        );

        Some(EffectParts {
            transform,
            sort_center: transform.translation,
            mesh: None,
            material,
        })
    }

    /// Builds one explosion fireball card from authored fireball art.
    pub(super) fn explosion_parts(
        art: &EffectArtHandles,
        camera_rotation: Quat,
        position: WorldVector,
        expansion: f32,
        horizontal_scale: f32,
        vertical_scale: f32,
    ) -> Option<EffectParts> {
        let Some(sprite) = art.sprite(EffectSprite::Fireball.file_name()) else {
            tracing::warn!("explosion effect skipped: missing authored fireball sprite art");

            return None;
        };
        let factor = 0.25 + 0.75 * expansion.clamp(0.0, 1.0);
        let horizontal = horizontal_scale.max(0.0) * factor * ENGINE_BILLBOARD_DIAMETER_SCALE;
        let vertical = vertical_scale.max(0.0) * factor * ENGINE_BILLBOARD_DIAMETER_SCALE;

        if horizontal <= 0.0 && vertical <= 0.0 {
            tracing::warn!("explosion effect skipped: non-positive authored effect scale");

            return None;
        }

        let alpha = (1.0 - expansion).clamp(0.0, 1.0);
        let transform = billboard_transform(position, camera_rotation, 0.0, 1.0)
            .with_scale(Vec3::new(horizontal, vertical, 1.0));
        let material = sprite_material(
            sprite.image.clone(),
            sprite.frames.first(),
            ColorRgb::WHITE,
            alpha,
            SmokeFadeMode::Alpha,
        );

        Some(EffectParts {
            transform,
            sort_center: transform.translation,
            mesh: None,
            material,
        })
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
            RECOVERED_TRACER_THICKNESS_METRES,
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
        art: &EffectArtHandles,
        input: ImpactPartInput,
    ) -> Option<EffectParts> {
        if input.decal_texture.trim().is_empty() {
            tracing::warn!("impact effect skipped: descriptor has no authored impact texture");

            return None;
        }

        let Some(texture) = art.decal(&input.decal_texture) else {
            tracing::warn!(
                texture = input.decal_texture,
                "impact effect skipped: missing authored impact texture"
            );

            return None;
        };
        let alpha = (1.0 - input.expansion).clamp(0.0, 1.0);
        let source_extent = input.radius.max(input.decal_scale);
        let size = source_extent
            * (0.25 + 0.75 * input.expansion.clamp(0.0, 1.0))
            * ENGINE_BILLBOARD_DIAMETER_SCALE;

        if size <= 0.0 {
            tracing::warn!("impact effect skipped: non-positive authored impact scale");

            return None;
        }

        let transform = decal_transform(input.position, input.normal, size);
        let material = sprite_material(
            texture.clone(),
            None,
            input.colour,
            alpha,
            SmokeFadeMode::Alpha,
        );

        Some(EffectParts {
            transform,
            sort_center: transform.translation,
            mesh: None,
            material,
        })
    }

    /// Builds one oriented decal quad from the authored texture.
    pub(super) fn decal_parts(
        art: &EffectArtHandles,
        position: WorldVector,
        normal: WorldVector,
        texture: String,
        scale: f32,
        alpha: f32,
    ) -> Option<EffectParts> {
        if texture.trim().is_empty() {
            tracing::warn!("decal effect skipped: descriptor has no authored texture");

            return None;
        }

        let Some(image) = art.decal(&texture) else {
            tracing::warn!(
                texture = texture,
                "decal effect skipped: missing authored decal texture"
            );

            return None;
        };
        let size = scale.max(0.0) * ENGINE_BILLBOARD_DIAMETER_SCALE;

        if size <= 0.0 {
            tracing::warn!("decal effect skipped: non-positive authored decal scale");

            return None;
        }

        let transform = decal_transform(position, normal, size);
        let material = sprite_material(
            image.clone(),
            None,
            ColorRgb::WHITE,
            alpha,
            SmokeFadeMode::Alpha,
        );

        Some(EffectParts {
            transform,
            sort_center: transform.translation,
            mesh: None,
            material,
        })
    }
}
