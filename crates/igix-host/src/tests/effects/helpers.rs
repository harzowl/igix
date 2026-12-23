//! Shared host effect fixture builders.

use super::*;

/// Builds one sprite frame rectangle normalized on a two-frame atlas.
pub(crate) fn sample_frame() -> EffectSpriteFrameScene {
    EffectSpriteFrameScene {
        min_u: 0.25,
        min_v: 0.0,
        max_u: 0.5,
        max_v: 0.5,
        width: 32,
        height: 16,
    }
}

/// Builds one authored weather state for host geometry tests.
pub(crate) fn sample_weather(is_rain: bool) -> WeatherState {
    WeatherState {
        task_id: 7,
        overlay: igix_gameplay::flow::types_effects::WeatherOverlay {
            is_rain,
            traceline_start: 50.0,
            traceline_end: 20.0,
            rain_alpha: 0.3125,
            fade: 0.5,
            active: true,
        },
    }
}

/// Builds the identity camera used by viewport weather tests.
pub(crate) fn sample_camera() -> WeatherCamera {
    WeatherCamera {
        snapshot: igix_render::CameraSnapshot {
            position: Vec3::new(1.0, 2.0, 3.0),
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            up: Vec3::Y,
            aspect: 16.0 / 9.0,
            tan_half_fov_y: 0.75,
        },
    }
}

/// Builds one minimal sprite descriptor used by ordering tests.
pub(crate) fn sprite_descriptor(x: f64) -> EffectDescriptor {
    EffectDescriptor::Sprite {
        position: WorldVector::new(x, 0.0, 0.0),
        sprite: EffectSprite::SmokeSpriteOne,
        frame: 0,
        size: igix_gameplay::systems::SpriteSizeState {
            current: 1.0,
            base: 1.0,
            delta: 0.0,
        },
        age_ticks: 0,
        life_ticks: 30,
        rotation: 0.0,
        alpha: 1.0,
        colour: ColorRgb::WHITE,
        fade_mode: SmokeFadeMode::Alpha,
        min_screen_half_pixels: None,
    }
}

/// Computes one weather particle centre from its mesh vertices.
pub(crate) fn quad_centre(batch: &crate::weather_effects::WeatherBatch, particle: usize) -> Vec3 {
    let stride = if batch.uses_snow_texture { 4 } else { 2 };
    let start = particle * stride;
    let mut sum = Vec3::ZERO;

    for index in 0..stride {
        sum += batch.positions[start + index];
    }

    sum / stride as f32
}

/// Counts distinct horizontal grid cells across slab placements.
pub(crate) fn unique_weather_cells(
    cells: &[crate::weather_effects::WeatherCellPlacement],
) -> usize {
    let mut keys: Vec<(i32, i32)> = cells
        .iter()
        .map(|cell| (cell.grid_x, cell.grid_z))
        .collect();

    keys.sort_unstable();
    keys.dedup();

    keys.len()
}
