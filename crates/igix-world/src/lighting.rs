//! Static mission-start lighting, fog categories and terrain lightmap ramps.

use igix_mission::{
    ColorRgb, DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord,
    LightCategoryState, MissionData,
};

use crate::geometry::SceneDirection;
use crate::material::SceneColor;
use crate::texture::Rgba8;

/// Recovered fog-density conversion applied when global light state is set.
const FOG_DENSITY_SCALE: f32 = 0.0005;

/// Ambient and fog state for one terrain or object lighting category.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticLightCategory {
    /// Ambient RGB applied to diffuse lighting in this category.
    pub ambient_colour: SceneColor,

    /// Fog colour blended into fragments in this category.
    pub fog_colour: SceneColor,

    /// Fog density after the recovered `0.0005` apply scale.
    pub fog_density: f32,
}

impl StaticLightCategory {
    /// Creates the black-ambient, white-fog zero-density fallback category.
    fn fallback() -> Self {
        Self {
            ambient_colour: SceneColor::new(0.0, 0.0, 0.0),
            fog_colour: SceneColor::new(1.0, 1.0, 1.0),
            fog_density: 0.0,
        }
    }
}

/// Base `GlobalLight` task fields retained alongside keyframe categories.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlobalLightBaseState {
    /// Radiosity intensity declared by the task script.
    pub radiosity_intensity: f32,

    /// Texture-filter gamma base-state value.
    pub texture_filter_gamma: f32,

    /// Texture-filter ambient colour base-state channels.
    pub texture_filter_ambient_colour: SceneColor,

    /// Texture-filter scale base-state channels.
    pub texture_filter_scale: SceneColor,
}

/// Selected static mission-start directional light state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLightState {
    /// Normalized engine-space light direction after axis mapping.
    pub direction: SceneDirection,

    /// Front-facing light colour channels.
    pub front_colour: SceneColor,

    /// Back-facing light colour channels.
    pub back_colour: SceneColor,

    /// Whether the source task declared terrain illumination.
    pub affects_terrain: bool,

    /// Whether the source task declared object illumination.
    pub affects_objects: bool,

    /// Radiosity intensity declared by the `Dirlight` task.
    pub radiosity_intensity: f32,

    /// Time value of the selected mission-start keyframe.
    pub time: f32,

    /// Whether a typed `Dirlight` task existed in the mission.
    pub has_task: bool,
}

/// Static mission-start lighting inputs for terrain, models, fog and lightmaps.
#[derive(Debug, Clone, PartialEq)]
pub struct LightingScene {
    /// Terrain category zero ambient and fog values.
    pub terrain: StaticLightCategory,

    /// Object category one ambient and fog values.
    pub object_category_one: StaticLightCategory,

    /// Object category two ambient and fog values.
    pub object_category_two: StaticLightCategory,

    /// Object category three ambient and fog values.
    pub object_category_three: StaticLightCategory,

    /// Object category four ambient and fog values.
    pub object_category_four: StaticLightCategory,

    /// Optional `GlobalLight` base-state record.
    pub global_light: Option<GlobalLightBaseState>,

    /// Selected global-light keyframe time, or zero when no keyframe exists.
    pub global_keyframe_time: f32,

    /// 256-entry display-space grayscale/colour ramp for indexed terrain lightmaps.
    pub terrain_palette: Vec<Rgba8>,

    /// Mission-start directional light and direction state.
    pub dirlight: DirectionalLightState,

    /// Sky colour carried by the selected global-light keyframe.
    pub sky_colour: SceneColor,

    /// Water ambient colour carried by the selected global-light keyframe.
    pub water_ambient: SceneColor,

    /// Water colour carried by the selected global-light keyframe.
    pub water_colour: SceneColor,
}

impl LightingScene {
    /// Builds static lighting state from typed mission lighting records.
    pub(crate) fn build(mission: &MissionData) -> Self {
        let global_keyframe = earliest_global_keyframe(mission);
        let dir_keyframe = earliest_dirlight_keyframe(mission);
        let categories = global_categories(global_keyframe);
        let global_light = mission
            .environment_state
            .global_lights
            .first()
            .map(map_global_light);
        let dirlight =
            build_directional_light(mission.environment_state.dir_lights.first(), dir_keyframe);
        let palette = build_palette(&categories.terrain, &dirlight);

        Self {
            terrain: categories.terrain,
            object_category_one: categories.object_category_one,
            object_category_two: categories.object_category_two,
            object_category_three: categories.object_category_three,
            object_category_four: categories.object_category_four,
            global_light,
            global_keyframe_time: global_keyframe.map_or(0.0, |record| record.time),
            terrain_palette: palette,
            dirlight,
            sky_colour: global_keyframe
                .map(|record| map_color(record.sky_colour))
                .unwrap_or(SceneColor::new(0.0, 0.0, 0.0)),
            water_ambient: global_keyframe
                .map(|record| map_color(record.water_ambient))
                .unwrap_or(SceneColor::new(0.0, 0.0, 0.0)),
            water_colour: global_keyframe
                .map(|record| map_color(record.water_colour))
                .unwrap_or(SceneColor::new(0.0, 0.0, 0.0)),
        }
    }
}

/// Five named static category values extracted from one keyframe or fallback.
struct StaticCategories {
    /// Terrain category zero used by lightmap and terrain fog inputs.
    terrain: StaticLightCategory,

    /// First object category consumed by model lighting and fog.
    object_category_one: StaticLightCategory,

    /// Second object category preserved for later category attribution.
    object_category_two: StaticLightCategory,

    /// Third object category preserved for later category attribution.
    object_category_three: StaticLightCategory,

    /// Fourth object category preserved for later category attribution.
    object_category_four: StaticLightCategory,
}

/// Selects the earliest keyframe time, preserving task order on ties.
fn earliest_global_keyframe(mission: &MissionData) -> Option<&GlobalLightKeyframeRecord> {
    let mut selected: Option<&GlobalLightKeyframeRecord> = None;

    for keyframe in &mission.static_state.global_light_keyframes {
        if selected.is_none_or(|current| keyframe.time < current.time) {
            selected = Some(keyframe);
        }
    }

    selected
}

/// Selects the earliest directional-light keyframe time, preserving task order.
fn earliest_dirlight_keyframe(mission: &MissionData) -> Option<&DirlightKeyframeRecord> {
    let mut selected: Option<&DirlightKeyframeRecord> = None;

    for keyframe in &mission.static_state.dir_light_keyframes {
        if selected.is_none_or(|current| keyframe.time < current.time) {
            selected = Some(keyframe);
        }
    }

    selected
}

/// Maps keyframe categories or script defaults into static scene values.
fn global_categories(keyframe: Option<&GlobalLightKeyframeRecord>) -> StaticCategories {
    let Some(keyframe) = keyframe else {
        let fallback = StaticLightCategory::fallback();

        return StaticCategories {
            terrain: fallback,
            object_category_one: fallback,
            object_category_two: fallback,
            object_category_three: fallback,
            object_category_four: fallback,
        };
    };

    StaticCategories {
        terrain: map_category(keyframe.terrain),
        object_category_one: map_category(keyframe.object_category_one),
        object_category_two: map_category(keyframe.object_category_two),
        object_category_three: map_category(keyframe.object_category_three),
        object_category_four: map_category(keyframe.object_category_four),
    }
}

/// Converts one extracted category applying the recovered density scale.
fn map_category(category: LightCategoryState) -> StaticLightCategory {
    StaticLightCategory {
        ambient_colour: map_color(category.ambient_colour),
        fog_colour: map_color(category.fog_colour),
        fog_density: category.fog_density * FOG_DENSITY_SCALE,
    }
}

/// Converts one mission RGB triple into scene colour channels.
fn map_color(colour: ColorRgb) -> SceneColor {
    SceneColor::new(colour.red, colour.green, colour.blue)
}

/// Maps the optional `GlobalLight` task fields into scene base state.
fn map_global_light(record: &igix_mission::GlobalLightRecord) -> GlobalLightBaseState {
    GlobalLightBaseState {
        radiosity_intensity: record.radiosity_intensity,
        texture_filter_gamma: record.texture_filter_gamma,
        texture_filter_ambient_colour: map_color(record.texture_filter_ambient_colour),
        texture_filter_scale: map_color(record.texture_filter_scale),
    }
}

/// Builds directional light state from the optional task and chosen keyframe.
fn build_directional_light(
    task: Option<&DirlightRecord>,
    keyframe: Option<&DirlightKeyframeRecord>,
) -> DirectionalLightState {
    let (direction, front_colour, back_colour, time) = match keyframe {
        Some(record) => (
            direction_for_angles(record.beta, record.gamma),
            map_color(record.front_colour),
            map_color(record.back_colour),
            record.time,
        ),
        None => (
            SceneDirection::up(),
            SceneColor::new(0.0, 0.0, 0.0),
            SceneColor::new(0.0, 0.0, 0.0),
            0.0,
        ),
    };

    DirectionalLightState {
        direction,
        front_colour,
        back_colour,
        affects_terrain: task.is_some_and(|record| record.affects_terrain),
        affects_objects: task.is_some_and(|record| record.affects_objects),
        radiosity_intensity: task.map_or(0.0, |record| record.radiosity_intensity),
        time,
        has_task: task.is_some(),
    }
}

/// Derives the recovered raw-to-engine light direction for keyframe angles.
///
/// The direction points from surfaces toward the light source. The recovered
/// write path starts from raw `(1, 0, 0)`, rotates it around the raw Z axis
/// with the left-handed gamma sign and then around the raw Y axis with beta,
/// and finally applies the raw-to-engine axis mapping. The gamma sign keeps
/// vertex lighting aligned with the baked lightmap lighting direction.
fn direction_for_angles(beta: f32, gamma: f32) -> SceneDirection {
    let (sin_beta, cos_beta) = beta.sin_cos();
    let (sin_gamma, cos_gamma) = gamma.sin_cos();
    let raw_x = cos_beta * cos_gamma;
    let raw_y = -sin_gamma;
    let raw_z = -sin_beta * cos_gamma;
    let length = (raw_x * raw_x + raw_y * raw_y + raw_z * raw_z).sqrt();

    if length <= f32::EPSILON {
        return SceneDirection::up();
    }

    SceneDirection {
        x: raw_x / length,
        y: raw_z / length,
        z: -raw_y / length,
    }
}

/// Builds the 256-entry lightmap palette from terrain ambient and dirlight colour.
///
/// The directional ramp term is included only when a `Dirlight` task exists
/// and its authored `Affects terrain` flag is set; otherwise terrain lightmaps
/// receive ambient-only illumination.
fn build_palette(terrain: &StaticLightCategory, dirlight: &DirectionalLightState) -> Vec<Rgba8> {
    let ambient = terrain.ambient_colour.clamped();
    let front = if dirlight.has_task && dirlight.affects_terrain {
        dirlight.front_colour.clamped()
    } else {
        SceneColor::new(0.0, 0.0, 0.0)
    };
    let mut palette = Vec::with_capacity(256);

    for index in 0..256 {
        let scale = index as f32;
        let red = ambient.red * 255.0 + front.red * scale;
        let green = ambient.green * 255.0 + front.green * scale;
        let blue = ambient.blue * 255.0 + front.blue * scale;

        palette.push(Rgba8 {
            red: clamp_byte(red),
            green: clamp_byte(green),
            blue: clamp_byte(blue),
            alpha: u8::MAX,
        });
    }

    palette
}

/// Rounds and clamps one ramp channel into 0..=255.
fn clamp_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::{DirectionalLightState, StaticLightCategory, build_palette, direction_for_angles};
    use crate::geometry::SceneDirection;
    use crate::material::SceneColor;

    #[test]
    fn directional_light_angles_point_toward_the_baked_light_source() {
        let quarter_turn = std::f32::consts::FRAC_PI_2;
        let gamma_turn = direction_for_angles(0.0, quarter_turn);

        assert!(gamma_turn.x.abs() < 1.0e-6);
        assert!(gamma_turn.y.abs() < 1.0e-6);
        assert!((gamma_turn.z - 1.0).abs() < 1.0e-6);

        let low_sun = direction_for_angles(0.35, -4.0);

        assert!((low_sun.x + 0.614_015).abs() < 1.0e-4);
        assert!((low_sun.y - 0.224_133).abs() < 1.0e-4);
        assert!((low_sun.z - 0.756_802).abs() < 1.0e-4);
    }

    #[test]
    fn terrain_palette_omits_directional_ramp_when_terrain_flag_is_clear() {
        let terrain = StaticLightCategory {
            ambient_colour: SceneColor::new(0.5, 0.25, 0.125),
            fog_colour: SceneColor::new(1.0, 1.0, 1.0),
            fog_density: 0.0,
        };
        let dirlight = DirectionalLightState {
            direction: SceneDirection::up(),
            front_colour: SceneColor::new(1.0, 1.0, 1.0),
            back_colour: SceneColor::new(0.0, 0.0, 0.0),
            affects_terrain: false,
            affects_objects: true,
            radiosity_intensity: 1.0,
            time: 0.0,
            has_task: true,
        };
        let palette = build_palette(&terrain, &dirlight);

        assert_eq!(palette[0], palette[255]);
        assert_eq!(palette[255].red, 128);

        let enabled = DirectionalLightState {
            affects_terrain: true,
            ..dirlight
        };
        let lit = build_palette(&terrain, &enabled);

        assert!(lit[255].red > lit[0].red);
    }
}
