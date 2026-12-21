//! Public lighting and keyframe task record types.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, TaskHeader};

/// Typed `GlobalLight` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [GlobalLight], store = lighting::global_lights)]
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
#[task(types = [Dirlight], store = lighting::dir_lights)]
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

    /// Keyframe time value.
    pub time: f32,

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
}

/// Typed `DirlightKeyframe` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [DirlightKeyframe], store = lighting::dir_light_keyframes)]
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
#[task(types = [LightmapInfo], store = lighting::lightmap_infos)]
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
    #[task(field = "Filename", ty = StringShort)]
    pub filename: String,
}
