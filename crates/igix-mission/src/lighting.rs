//! Typed global/directional light and lightmap metadata task projections.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, TaskHeader};

/// Typed `GlobalLight` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [GlobalLight], store = global_lights)]
pub struct GlobalLightRecord {
    /// Raw task index, id and script name for `GlobalLightRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Radiosity intensity from the declared first Real32 field for `GlobalLightRecord`.
    #[task(field = "Radiosity intensity")]
    pub radiosity_intensity: f32,

    /// Texture filter ambient colour channels for `GlobalLightRecord`.
    #[task(field = "Texture filter ambient colour")]
    pub texture_filter_ambient_colour: ColorRgb,

    /// Texture filter scale channels for `GlobalLightRecord`.
    #[task(field = "Texture filter scale")]
    pub texture_filter_scale: ColorRgb,

    /// Gamma input consumed by the texture-filter base-state fields for `GlobalLightRecord`.
    #[task(field = "Texture filter gamma")]
    pub texture_filter_gamma: f32,
}

/// Typed `Dirlight` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Dirlight], store = dir_lights)]
pub struct DirlightRecord {
    /// Raw task index, id and script name for `DirlightRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Whether the light affects terrain for `DirlightRecord`.
    #[task(field = "Affects terrain")]
    pub affects_terrain: bool,

    /// Whether the light affects objects for `DirlightRecord`.
    #[task(field = "Affects objects")]
    pub affects_objects: bool,

    /// Radiosity intensity from the declared third field for `DirlightRecord`.
    #[task(field = "Radiosity intensity")]
    pub radiosity_intensity: f32,
}

/// One ambient/fog/state category from a global light keyframe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightCategoryState {
    /// Category ambient RGB channels.
    pub ambient_colour: ColorRgb,

    /// Category fog RGB channels.
    pub fog_colour: ColorRgb,

    /// Category fog density.
    pub fog_density: f32,

    /// Category link-setting integer.
    pub link_setting: i32,
}

/// Typed `GlobalLightKeyframe` task.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalLightKeyframeRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Link-all-sliders control value.
    pub link_all_sliders: bool,

    /// Terrain lighting category.
    pub terrain: LightCategoryState,

    /// First object lighting category.
    pub object_category_one: LightCategoryState,

    /// Second object lighting category.
    pub object_category_two: LightCategoryState,

    /// Third object lighting category.
    pub object_category_three: LightCategoryState,

    /// Fourth object lighting category.
    pub object_category_four: LightCategoryState,

    /// Sky colour channels.
    pub sky_colour: ColorRgb,

    /// Water ambient colour channels.
    pub water_ambient: ColorRgb,

    /// Water colour channels.
    pub water_colour: ColorRgb,

    /// Keyframe time value.
    pub time: f32,
}

/// Flat `GlobalLightKeyframe` field stream converted into category owners.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [GlobalLightKeyframe],
    store = global_light_keyframes,
    convert = convert_global_keyframe
)]
struct GlobalLightKeyframeTask {
    /// Raw task index, id and script name for `GlobalLightKeyframeTask`.
    #[task(header)]
    header: TaskHeader,

    /// Link-all-sliders control value for `GlobalLightKeyframeTask`.
    #[task(field = "Link All Sliders", ty = PushButton)]
    link_all_sliders: bool,

    /// Ambient RGB channels serialized for the terrain lighting category for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color terrain")]
    terrain_ambient: ColorRgb,

    /// Fog RGB channels serialized for the terrain lighting category for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color terrain")]
    terrain_fog: ColorRgb,

    /// Terrain fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density terrain")]
    terrain_density: f32,

    /// Terrain link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting terrain")]
    terrain_link: i32,

    /// Ambient RGB channels serialized for object lighting category one for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 1")]
    category_one_ambient: ColorRgb,

    /// Fog RGB channels serialized for object lighting category one for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 1")]
    category_one_fog: ColorRgb,

    /// First category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 1")]
    category_one_density: f32,

    /// First category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 1")]
    category_one_link: i32,

    /// Ambient RGB channels serialized for object lighting category two for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 2")]
    category_two_ambient: ColorRgb,

    /// Fog RGB channels serialized for object lighting category two for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 2")]
    category_two_fog: ColorRgb,

    /// Second category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 2")]
    category_two_density: f32,

    /// Second category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 2")]
    category_two_link: i32,

    /// Ambient RGB channels serialized for object lighting category three for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 3")]
    category_three_ambient: ColorRgb,

    /// Fog RGB channels serialized for object lighting category three for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 3")]
    category_three_fog: ColorRgb,

    /// Third category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 3")]
    category_three_density: f32,

    /// Third category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 3")]
    category_three_link: i32,

    /// Fourth category ambient colour for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 4")]
    category_four_ambient: ColorRgb,

    /// Fourth category fog colour for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 4")]
    category_four_fog: ColorRgb,

    /// Fourth category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 4")]
    category_four_density: f32,

    /// Fourth category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 4")]
    category_four_link: i32,

    /// Sky RGB channels stored on the keyframe for `GlobalLightKeyframeTask`.
    #[task(field = "Sky color")]
    sky_colour: ColorRgb,

    /// Water-ambient RGB channels stored on the keyframe for `GlobalLightKeyframeTask`.
    #[task(field = "Water ambient")]
    water_ambient: ColorRgb,

    /// Water RGB channels stored on the keyframe for `GlobalLightKeyframeTask`.
    #[task(field = "Water color")]
    water_colour: ColorRgb,

    /// Keyframe time for `GlobalLightKeyframeTask`.
    #[task(field = "Time")]
    time: f32,
}

/// Converts the flat keyframe stream into its public category owner.
fn convert_global_keyframe(
    _task_type: crate::TaskType,
    task: GlobalLightKeyframeTask,
) -> GlobalLightKeyframeRecord {
    GlobalLightKeyframeRecord {
        header: task.header,
        link_all_sliders: task.link_all_sliders,
        terrain: category(
            task.terrain_ambient,
            task.terrain_fog,
            task.terrain_density,
            task.terrain_link,
        ),
        object_category_one: category(
            task.category_one_ambient,
            task.category_one_fog,
            task.category_one_density,
            task.category_one_link,
        ),
        object_category_two: category(
            task.category_two_ambient,
            task.category_two_fog,
            task.category_two_density,
            task.category_two_link,
        ),
        object_category_three: category(
            task.category_three_ambient,
            task.category_three_fog,
            task.category_three_density,
            task.category_three_link,
        ),
        object_category_four: category(
            task.category_four_ambient,
            task.category_four_fog,
            task.category_four_density,
            task.category_four_link,
        ),
        sky_colour: task.sky_colour,
        water_ambient: task.water_ambient,
        water_colour: task.water_colour,
        time: task.time,
    }
}

/// Builds one category state from its decoded columns.
fn category(
    ambient_colour: ColorRgb,
    fog_colour: ColorRgb,
    fog_density: f32,
    link_setting: i32,
) -> LightCategoryState {
    LightCategoryState {
        ambient_colour,
        fog_colour,
        fog_density,
        link_setting,
    }
}

/// Typed `DirlightKeyframe` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [DirlightKeyframe], store = dir_light_keyframes)]
pub struct DirlightKeyframeRecord {
    /// Raw task index, id and script name for `DirlightKeyframeRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Beta angle value for `DirlightKeyframeRecord`.
    #[task(field = "Beta", ty = Angle)]
    pub beta: f32,

    /// Gamma angle value for `DirlightKeyframeRecord`.
    #[task(field = "Gamma", ty = Angle)]
    pub gamma: f32,

    /// Front colour channels for `DirlightKeyframeRecord`.
    #[task(field = "Front Color")]
    pub front_colour: ColorRgb,

    /// Back colour channels for `DirlightKeyframeRecord`.
    #[task(field = "Back Color")]
    pub back_colour: ColorRgb,

    /// Keyframe time value for `DirlightKeyframeRecord`.
    #[task(field = "Time")]
    pub time: f32,
}

/// Typed `LightmapInfo` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [LightmapInfo], store = lightmap_infos)]
pub struct LightmapInfoRecord {
    /// Raw task index, id and script name for `LightmapInfoRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Lightmap texture scale value for `LightmapInfoRecord`.
    #[task(field = "Texture scale")]
    pub texture_scale: f32,

    /// Radiosity pass count for `LightmapInfoRecord`.
    #[task(field = "Passes")]
    pub passes: i32,

    /// Hemicube resolution declared for radiosity lightmap generation for `LightmapInfoRecord`.
    #[task(field = "Hemicube resolution")]
    pub hemicube_resolution: i32,

    /// Dirlight shadow-map resolution declared for generation for `LightmapInfoRecord`.
    #[task(field = "Dirlight resolution")]
    pub dirlight_resolution: i32,

    /// Gamma adjustment input declared for lightmap generation for `LightmapInfoRecord`.
    #[task(field = "Gamma")]
    pub gamma: f32,

    /// Maximum radiosity per square metre for `LightmapInfoRecord`.
    #[task(field = "Max radiosity per square meter")]
    pub max_radiosity_per_square_meter: f32,

    /// Indoors ambient light colour channels for `LightmapInfoRecord`.
    #[task(field = "Indoors ambient light")]
    pub indoors_ambient_light: ColorRgb,

    /// Lightmap filename stem for `LightmapInfoRecord`.
    #[task(field = "Filename", ty = String16)]
    pub filename: String,
}
