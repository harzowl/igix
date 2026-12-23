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

/// Recovered runtime lighting keyframe time.
///
/// `UpdateDirlightKeyframeRange` and `UpdateGlobalLightKeyframeRange` both call
/// their time setter only with `0.0`, and the executable has no other call site
/// that advances either lighting clock.
const RUNTIME_LIGHTING_TIME: f32 = 0.0;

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
        let sample = sample_global_lighting(
            &mission.static_state.global_light_keyframes,
            RUNTIME_LIGHTING_TIME,
        );
        let directional = sample_directional_lighting(
            &mission.static_state.dir_light_keyframes,
            RUNTIME_LIGHTING_TIME,
        );
        let global_light = mission
            .environment_state
            .global_lights
            .first()
            .map(map_global_light);
        let dirlight =
            build_directional_light(mission.environment_state.dir_lights.first(), directional);
        let palette = build_palette(&sample.categories.terrain, &dirlight);

        Self {
            terrain: sample.categories.terrain,
            object_category_one: sample.categories.object_category_one,
            object_category_two: sample.categories.object_category_two,
            object_category_three: sample.categories.object_category_three,
            object_category_four: sample.categories.object_category_four,
            global_light,
            global_keyframe_time: sample.keyframe_time,
            terrain_palette: palette,
            dirlight,
            sky_colour: sample.sky_colour,
            water_ambient: sample.water_ambient,
            water_colour: sample.water_colour,
        }
    }
}

/// Five named static category values extracted from one keyframe or blend.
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

/// Resolved static category values and base-state colours at one lighting time.
struct GlobalLightingSample {
    /// Five resolved static lighting categories.
    categories: StaticCategories,

    /// Sampled sky colour vector.
    sky_colour: SceneColor,

    /// Sampled water ambient vector.
    water_ambient: SceneColor,

    /// Sampled water colour vector.
    water_colour: SceneColor,

    /// Selected keyframe or sample time.
    keyframe_time: f32,
}

/// Sampled directional-light values before task flags are applied.
struct DirectionalLightingSample {
    /// Normalized engine-space light direction.
    direction: SceneDirection,

    /// Front-facing light colour.
    front_colour: SceneColor,

    /// Back-facing light colour.
    back_colour: SceneColor,

    /// Selected keyframe or sample time.
    keyframe_time: f32,
}

/// Samples global-light categories and base colours at one time.
fn sample_global_lighting(
    records: &[GlobalLightKeyframeRecord],
    time: f32,
) -> GlobalLightingSample {
    let Some(selection) = select_keyframe(records, time, |record| record.time) else {
        return GlobalLightingSample {
            categories: global_categories(None),
            sky_colour: SceneColor::new(0.0, 0.0, 0.0),
            water_ambient: SceneColor::new(0.0, 0.0, 0.0),
            water_colour: SceneColor::new(0.0, 0.0, 0.0),
            keyframe_time: 0.0,
        };
    };

    match selection {
        KeyframeChoice::Single { record } => GlobalLightingSample {
            categories: global_categories(Some(record)),
            sky_colour: map_color(record.sky_colour),
            water_ambient: map_color(record.water_ambient),
            water_colour: map_color(record.water_colour),
            keyframe_time: record.time,
        },
        KeyframeChoice::Blend {
            lower,
            upper,
            factor,
        } => GlobalLightingSample {
            categories: blend_global_categories(lower, upper, factor),
            sky_colour: mix_color(lower.sky_colour, upper.sky_colour, factor),
            water_ambient: mix_color(lower.water_ambient, upper.water_ambient, factor),
            water_colour: mix_color(lower.water_colour, upper.water_colour, factor),
            keyframe_time: time,
        },
    }
}

/// One keyframe selection or interpolated bracket for one record slice.
enum KeyframeChoice<'a, T> {
    /// Exact or single-sided keyframe selection.
    Single {
        /// Selected keyframe record.
        record: &'a T,
    },

    /// Interpolation between bracketing keyframes.
    Blend {
        /// Earlier keyframe.
        lower: &'a T,

        /// Later keyframe.
        upper: &'a T,

        /// Blend factor in zero..one.
        factor: f32,
    },
}

/// Exact, lower and upper keyframe candidates for one requested time.
struct KeyframeBracket<'a, T> {
    /// Keyframe exactly matching the requested time.
    exact: Option<&'a T>,

    /// Latest keyframe before the requested time.
    lower: Option<&'a T>,

    /// Earliest keyframe after the requested time.
    upper: Option<&'a T>,
}

/// Selects exact, single-sided or bracketing keyframes with recovered tie rules.
fn select_keyframe<'a, T>(
    records: &'a [T],
    time: f32,
    key_time: impl Fn(&T) -> f32,
) -> Option<KeyframeChoice<'a, T>> {
    let first = records.first()?;

    if records
        .iter()
        .all(|record| key_time(record) == key_time(first))
    {
        return Some(KeyframeChoice::Single { record: first });
    }

    let bracket = bracket_keyframes(records, time, &key_time);

    if let Some(record) = bracket.exact {
        return Some(KeyframeChoice::Single { record });
    }

    if bracket.lower.is_none() {
        return bracket
            .upper
            .map(|record| KeyframeChoice::Single { record });
    }

    if let Some(upper) = bracket.upper
        && let Some(lower) = bracket.lower
        && key_time(lower) != key_time(upper)
    {
        let lower_time = key_time(lower);
        let upper_time = key_time(upper);
        let factor = (time - lower_time) / (upper_time - lower_time);

        return Some(KeyframeChoice::Blend {
            lower,
            upper,
            factor,
        });
    }

    bracket
        .lower
        .map(|record| KeyframeChoice::Single { record })
}

/// Brackets one requested time across keyframe records with recovered tie rules.
fn bracket_keyframes<'a, T>(
    records: &'a [T],
    time: f32,
    key_time: &impl Fn(&T) -> f32,
) -> KeyframeBracket<'a, T> {
    let mut bracket = KeyframeBracket {
        exact: None,
        lower: None,
        upper: None,
    };

    for record in records {
        let record_time = key_time(record);

        if record_time == time {
            bracket.exact = Some(record);

            break;
        }

        if record_time < time
            && bracket
                .lower
                .is_none_or(|current: &T| key_time(current) <= record_time)
        {
            bracket.lower = Some(record);
        }

        if time < record_time
            && bracket
                .upper
                .is_none_or(|current: &T| record_time < key_time(current))
        {
            bracket.upper = Some(record);
        }
    }

    bracket
}

/// Blends two resolved global-light keyframe category sets.
fn blend_global_categories(
    lower: &GlobalLightKeyframeRecord,
    upper: &GlobalLightKeyframeRecord,
    factor: f32,
) -> StaticCategories {
    let lower = LinkedCategories::resolve(lower);
    let upper = LinkedCategories::resolve(upper);

    StaticCategories {
        terrain: blend_category(lower.terrain, upper.terrain, factor),
        object_category_one: blend_category(
            lower.object_category_one,
            upper.object_category_one,
            factor,
        ),
        object_category_two: blend_category(
            lower.object_category_two,
            upper.object_category_two,
            factor,
        ),
        object_category_three: blend_category(
            lower.object_category_three,
            upper.object_category_three,
            factor,
        ),
        object_category_four: blend_category(
            lower.object_category_four,
            upper.object_category_four,
            factor,
        ),
    }
}

/// Blends one category's ambient colour, fog colour and fog density.
fn blend_category(
    lower: LightCategoryState,
    upper: LightCategoryState,
    factor: f32,
) -> StaticLightCategory {
    StaticLightCategory {
        ambient_colour: mix_color(lower.ambient_colour, upper.ambient_colour, factor),
        fog_colour: mix_color(lower.fog_colour, upper.fog_colour, factor),
        fog_density: (lower.fog_density + (upper.fog_density - lower.fog_density) * factor)
            * FOG_DENSITY_SCALE,
    }
}

/// Linearly blends one mission RGB triple into a scene colour.
fn mix_color(lower: ColorRgb, upper: ColorRgb, factor: f32) -> SceneColor {
    SceneColor::new(
        lower.red + (upper.red - lower.red) * factor,
        lower.green + (upper.green - lower.green) * factor,
        lower.blue + (upper.blue - lower.blue) * factor,
    )
}

/// Samples directional-light direction and colours at one time.
fn sample_directional_lighting(
    records: &[DirlightKeyframeRecord],
    time: f32,
) -> DirectionalLightingSample {
    let Some(selection) = select_keyframe(records, time, |record| record.time) else {
        return DirectionalLightingSample {
            direction: SceneDirection::up(),
            front_colour: SceneColor::new(0.0, 0.0, 0.0),
            back_colour: SceneColor::new(0.0, 0.0, 0.0),
            keyframe_time: 0.0,
        };
    };

    match selection {
        KeyframeChoice::Single { record } => DirectionalLightingSample {
            direction: direction_for_angles(record.beta, record.gamma),
            front_colour: map_color(record.front_colour),
            back_colour: map_color(record.back_colour),
            keyframe_time: record.time,
        },
        KeyframeChoice::Blend {
            lower,
            upper,
            factor,
        } => {
            let lower_direction = direction_for_angles(lower.beta, lower.gamma);
            let upper_direction = direction_for_angles(upper.beta, upper.gamma);

            DirectionalLightingSample {
                direction: blend_directions(lower_direction, upper_direction, factor),
                front_colour: mix_color(lower.front_colour, upper.front_colour, factor),
                back_colour: mix_color(lower.back_colour, upper.back_colour, factor),
                keyframe_time: time,
            }
        }
    }
}

/// Rotates one unit direction toward another by a fraction of their angle.
fn blend_directions(lower: SceneDirection, upper: SceneDirection, factor: f32) -> SceneDirection {
    let dot = (lower.x * upper.x + lower.y * upper.y + lower.z * upper.z).clamp(-1.0, 1.0);
    let cross = SceneDirection {
        x: lower.y * upper.z - lower.z * upper.y,
        y: lower.z * upper.x - lower.x * upper.z,
        z: lower.x * upper.y - lower.y * upper.x,
    };
    let axis_length = (cross.x * cross.x + cross.y * cross.y + cross.z * cross.z).sqrt();

    if axis_length <= 1.0e-6 || dot <= -1.0 + 1.0e-6 {
        return lower;
    }

    let axis = SceneDirection {
        x: cross.x / axis_length,
        y: cross.y / axis_length,
        z: cross.z / axis_length,
    };
    let angle = dot.acos() * factor;

    rotate_direction(lower, axis, angle)
}

/// Rotates one direction around a unit axis using Rodrigues' formula.
fn rotate_direction(direction: SceneDirection, axis: SceneDirection, angle: f32) -> SceneDirection {
    let (sin_angle, cos_angle) = angle.sin_cos();
    let cross = SceneDirection {
        x: axis.y * direction.z - axis.z * direction.y,
        y: axis.z * direction.x - axis.x * direction.z,
        z: axis.x * direction.y - axis.y * direction.x,
    };
    let along = axis.x * direction.x + axis.y * direction.y + axis.z * direction.z;
    let rotated = SceneDirection {
        x: direction.x * cos_angle + cross.x * sin_angle + axis.x * along * (1.0 - cos_angle),
        y: direction.y * cos_angle + cross.y * sin_angle + axis.y * along * (1.0 - cos_angle),
        z: direction.z * cos_angle + cross.z * sin_angle + axis.z * along * (1.0 - cos_angle),
    };
    let length = (rotated.x * rotated.x + rotated.y * rotated.y + rotated.z * rotated.z).sqrt();

    if length <= f32::EPSILON {
        return SceneDirection::up();
    }

    SceneDirection {
        x: rotated.x / length,
        y: rotated.y / length,
        z: rotated.z / length,
    }
}

/// Resolved raw keyframe categories after authored link-setting copies.
#[derive(Clone, Copy)]
struct LinkedCategories {
    /// Terrain category at link index zero.
    terrain: LightCategoryState,

    /// First object category copied from its link target when linked.
    object_category_one: LightCategoryState,

    /// Second object category copied from its link target when linked.
    object_category_two: LightCategoryState,

    /// Third object category copied from its link target when linked.
    object_category_three: LightCategoryState,

    /// Fourth object category copied from its link target when linked.
    object_category_four: LightCategoryState,
}

/// Copies one category from its valid linked snapshot index.
fn copy_linked(category: LightCategoryState, snapshot: &LinkedCategories) -> LightCategoryState {
    let source = category.link_setting;

    if (0..5).contains(&source) {
        snapshot.at(source as usize)
    } else {
        category
    }
}

impl LinkedCategories {
    /// Copies each category from its authored link target over five passes.
    fn resolve(keyframe: &GlobalLightKeyframeRecord) -> Self {
        let mut categories = Self {
            terrain: keyframe.terrain,
            object_category_one: keyframe.object_category_one,
            object_category_two: keyframe.object_category_two,
            object_category_three: keyframe.object_category_three,
            object_category_four: keyframe.object_category_four,
        };

        if keyframe.link_all_sliders {
            categories.apply_link_all();
        }

        for _ in 0..5 {
            categories.copy_linked_categories();
        }

        categories
    }

    /// Applies the recovered `Link All Sliders` link generation.
    fn apply_link_all(&mut self) {
        let link_chain = self.object_category_one.link_setting != 0;
        let object_one = if link_chain { 0 } else { -1 };
        let object_two = if link_chain { 1 } else { -1 };
        let object_three = if link_chain { 2 } else { -1 };
        let object_four = if link_chain { 3 } else { -1 };

        self.terrain.link_setting = -1;
        self.object_category_one.link_setting = object_one;
        self.object_category_two.link_setting = object_two;
        self.object_category_three.link_setting = object_three;
        self.object_category_four.link_setting = object_four;
    }

    /// Returns the category at a link index in terrain-to-object-four order.
    fn at(&self, index: usize) -> LightCategoryState {
        match index {
            0 => self.terrain,
            1 => self.object_category_one,
            2 => self.object_category_two,
            3 => self.object_category_three,
            _ => self.object_category_four,
        }
    }

    /// Copies each category from a valid linked category index once.
    fn copy_linked_categories(&mut self) {
        let snapshot = *self;
        let terrain = copy_linked(self.terrain, &snapshot);
        let object_one = copy_linked(self.object_category_one, &snapshot);
        let object_two = copy_linked(self.object_category_two, &snapshot);
        let object_three = copy_linked(self.object_category_three, &snapshot);
        let object_four = copy_linked(self.object_category_four, &snapshot);

        self.terrain = terrain;
        self.object_category_one = object_one;
        self.object_category_two = object_two;
        self.object_category_three = object_three;
        self.object_category_four = object_four;
    }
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

    let categories = LinkedCategories::resolve(keyframe);

    StaticCategories {
        terrain: map_category(categories.terrain),
        object_category_one: map_category(categories.object_category_one),
        object_category_two: map_category(categories.object_category_two),
        object_category_three: map_category(categories.object_category_three),
        object_category_four: map_category(categories.object_category_four),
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

/// Builds directional light state from the optional task and sampled keyframes.
fn build_directional_light(
    task: Option<&DirlightRecord>,
    sample: DirectionalLightingSample,
) -> DirectionalLightState {
    DirectionalLightState {
        direction: sample.direction,
        front_colour: sample.front_colour,
        back_colour: sample.back_colour,
        affects_terrain: task.is_some_and(|record| record.affects_terrain),
        affects_objects: task.is_some_and(|record| record.affects_objects),
        radiosity_intensity: task.map_or(0.0, |record| record.radiosity_intensity),
        time: sample.keyframe_time,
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
    use super::{
        DirectionalLightState, LinkedCategories, StaticLightCategory, build_palette,
        direction_for_angles, sample_directional_lighting, sample_global_lighting,
    };
    use crate::geometry::SceneDirection;
    use crate::material::SceneColor;
    use igix_mission::{
        ColorRgb, DirlightKeyframeRecord, GlobalLightKeyframeRecord, LightCategoryState, TaskHeader,
    };

    /// Builds one raw lighting category with a distinct gray level and link setting.
    fn raw_category(level: f32, link_setting: i32) -> LightCategoryState {
        let colour = ColorRgb {
            red: level,
            green: level,
            blue: level,
        };

        LightCategoryState {
            ambient_colour: colour,
            fog_colour: colour,
            fog_density: level * 10.0,
            link_setting,
        }
    }

    /// Builds one keyframe carrying five distinct category levels and links.
    fn linked_keyframe(links: [i32; 5], link_all_sliders: bool) -> GlobalLightKeyframeRecord {
        GlobalLightKeyframeRecord {
            header: TaskHeader {
                raw_task_index: 0,
                task_id: 1,
                script_name: "Lights".to_owned(),
            },
            link_all_sliders,
            time: 0.0,
            terrain: raw_category(1.0, links[0]),
            object_category_one: raw_category(2.0, links[1]),
            object_category_two: raw_category(3.0, links[2]),
            object_category_three: raw_category(4.0, links[3]),
            object_category_four: raw_category(5.0, links[4]),
            sky_colour: raw_category(0.0, -1).ambient_colour,
            water_ambient: raw_category(0.0, -1).ambient_colour,
            water_colour: raw_category(0.0, -1).ambient_colour,
        }
    }

    #[test]
    fn keyframe_category_links_copy_the_linked_category_values() {
        let keyframe = linked_keyframe([-1, 0, 1, -1, 3], false);
        let categories = LinkedCategories::resolve(&keyframe);

        assert_eq!(categories.object_category_one.ambient_colour.red, 1.0);
        assert_eq!(categories.object_category_two.ambient_colour.red, 1.0);
        assert_eq!(categories.object_category_three.ambient_colour.red, 4.0);
        assert_eq!(categories.object_category_four.ambient_colour.red, 4.0);
    }

    #[test]
    fn link_all_sliders_controls_generated_category_links() {
        let unlinked = linked_keyframe([-1, 0, 2, 3, 4], true);
        let categories = LinkedCategories::resolve(&unlinked);

        assert_eq!(categories.object_category_one.ambient_colour.red, 2.0);
        assert_eq!(categories.object_category_four.ambient_colour.red, 5.0);

        let chained = linked_keyframe([-1, 1, 2, 3, 4], true);
        let categories = LinkedCategories::resolve(&chained);

        assert_eq!(categories.terrain.ambient_colour.red, 1.0);
        assert_eq!(categories.object_category_one.ambient_colour.red, 1.0);
        assert_eq!(categories.object_category_four.ambient_colour.red, 1.0);
    }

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
    fn global_keyframes_use_recovered_time_zero_bracket_and_blend() {
        let mut lower = linked_keyframe([-1, -1, -1, -1, -1], false);
        let mut upper = lower.clone();

        lower.time = -1.0;
        upper.time = 1.0;
        lower.terrain = raw_category(1.0, -1);
        upper.terrain = raw_category(3.0, -1);
        lower.sky_colour = ColorRgb {
            red: 0.2,
            green: 0.4,
            blue: 0.6,
        };
        upper.sky_colour = ColorRgb {
            red: 0.6,
            green: 0.8,
            blue: 1.0,
        };

        let sample = sample_global_lighting(&[lower, upper], 0.0);

        assert_eq!(sample.keyframe_time, 0.0);
        assert!((sample.categories.terrain.ambient_colour.red - 2.0).abs() < 1.0e-6);
        assert!(
            (sample.categories.terrain.fog_density - 20.0 * super::FOG_DENSITY_SCALE).abs()
                < 1.0e-8
        );
        assert!((sample.sky_colour.red - 0.4).abs() < 1.0e-6);
        assert!((sample.sky_colour.blue - 0.8).abs() < 1.0e-6);
    }

    #[test]
    fn directional_keyframes_rotate_and_blend_at_recovered_time_zero() {
        let header = TaskHeader {
            raw_task_index: 0,
            task_id: 1,
            script_name: "DirLights".to_owned(),
        };
        let lower = DirlightKeyframeRecord {
            header: header.clone(),
            beta: 0.0,
            gamma: 0.0,
            front_colour: ColorRgb {
                red: 1.0,
                green: 0.0,
                blue: 0.0,
            },
            back_colour: ColorRgb {
                red: 0.0,
                green: 0.0,
                blue: 1.0,
            },
            time: -1.0,
        };
        let upper = DirlightKeyframeRecord {
            header,
            beta: 0.0,
            gamma: std::f32::consts::FRAC_PI_2,
            front_colour: ColorRgb {
                red: 0.0,
                green: 1.0,
                blue: 0.0,
            },
            back_colour: ColorRgb {
                red: 1.0,
                green: 0.0,
                blue: 0.0,
            },
            time: 1.0,
        };

        let sample = sample_directional_lighting(&[lower, upper], 0.0);

        assert_eq!(sample.keyframe_time, 0.0);
        assert!((sample.front_colour.red - 0.5).abs() < 1.0e-6);
        assert!((sample.front_colour.green - 0.5).abs() < 1.0e-6);
        assert!((sample.back_colour.blue - 0.5).abs() < 1.0e-6);
        assert!((sample.direction.x - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-5);
        assert!((sample.direction.z - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-5);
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
