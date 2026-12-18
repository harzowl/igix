//! Typed global/directional light and lightmap metadata task projections.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{ColorRgb, FieldReader, TaskHeader, task_reader};

/// Typed `GlobalLight` task.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalLightRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Radiosity intensity from the declared first Real32 field.
    pub radiosity_intensity: f32,

    /// Texture filter ambient colour channels.
    pub texture_filter_ambient_colour: ColorRgb,

    /// Texture filter scale channels.
    pub texture_filter_scale: ColorRgb,

    /// Gamma input consumed by the texture-filter base-state fields.
    pub texture_filter_gamma: f32,
}

/// Typed `Dirlight` task.
#[derive(Debug, Clone, PartialEq)]
pub struct DirlightRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Whether the light affects terrain.
    pub affects_terrain: bool,

    /// Whether the light affects objects.
    pub affects_objects: bool,

    /// Radiosity intensity from the declared third field.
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

/// Typed `DirlightKeyframe` task.
#[derive(Debug, Clone, PartialEq)]
pub struct DirlightKeyframeRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Beta angle value.
    pub beta: f32,

    /// Gamma angle value.
    pub gamma: f32,

    /// Front colour channels.
    pub front_colour: ColorRgb,

    /// Back colour channels.
    pub back_colour: ColorRgb,

    /// Keyframe time value.
    pub time: f32,
}

/// Typed `LightmapInfo` task.
#[derive(Debug, Clone, PartialEq)]
pub struct LightmapInfoRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Lightmap texture scale value.
    pub texture_scale: f32,

    /// Radiosity pass count.
    pub passes: i32,

    /// Hemicube resolution declared for radiosity lightmap generation.
    pub hemicube_resolution: i32,

    /// Dirlight shadow-map resolution declared for generation.
    pub dirlight_resolution: i32,

    /// Gamma adjustment input declared for lightmap generation.
    pub gamma: f32,

    /// Maximum radiosity per square metre.
    pub max_radiosity_per_square_meter: f32,

    /// Indoors ambient light colour channels.
    pub indoors_ambient_light: ColorRgb,

    /// Lightmap filename stem.
    pub filename: String,
}

/// Extracts one `GlobalLight` projection using its explicit schema order.
pub(crate) fn extract_global_light(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<GlobalLightRecord, MissionError> {
    let mut reader = task_reader(call, "GlobalLight");

    Ok(GlobalLightRecord {
        header,
        radiosity_intensity: reader.float("Radiosity intensity")?,
        texture_filter_ambient_colour: reader.color("Texture filter ambient colour")?,
        texture_filter_scale: reader.color("Texture filter scale")?,
        texture_filter_gamma: reader.float("Texture filter gamma")?,
    })
}

/// Extracts one `Dirlight` projection using its explicit schema order.
pub(crate) fn extract_dirlight(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<DirlightRecord, MissionError> {
    let mut reader = task_reader(call, "Dirlight");

    Ok(DirlightRecord {
        header,
        affects_terrain: reader.bool("Affects terrain")?,
        affects_objects: reader.bool("Affects objects")?,
        radiosity_intensity: reader.float("Radiosity intensity")?,
    })
}

/// Reads one category subset from a global-light keyframe field stream.
fn read_light_category(
    reader: &mut FieldReader<'_>,
    ambient_field: &str,
    fog_field: &str,
    density_field: &str,
    link_field: &str,
) -> Result<LightCategoryState, MissionError> {
    Ok(LightCategoryState {
        ambient_colour: reader.color(ambient_field)?,
        fog_colour: reader.color(fog_field)?,
        fog_density: reader.float(density_field)?,
        link_setting: reader.int(link_field)?,
    })
}

/// Extracts one `GlobalLightKeyframe` projection using its explicit schema order.
pub(crate) fn extract_global_light_keyframe(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<GlobalLightKeyframeRecord, MissionError> {
    let mut reader = task_reader(call, "GlobalLightKeyframe");
    let link_all_sliders = reader.bool("Link All Sliders")?;
    let terrain = read_light_category(
        &mut reader,
        "Ambient color terrain",
        "Fog color terrain",
        "Fog density terrain",
        "Link setting terrain",
    )?;
    let object_category_one = read_light_category(
        &mut reader,
        "Ambient color object category 1",
        "Fog color object category 1",
        "Fog density object category 1",
        "Link setting object category 1",
    )?;
    let object_category_two = read_light_category(
        &mut reader,
        "Ambient color object category 2",
        "Fog color object category 2",
        "Fog density object category 2",
        "Link setting object category 2",
    )?;
    let object_category_three = read_light_category(
        &mut reader,
        "Ambient color object category 3",
        "Fog color object category 3",
        "Fog density object category 3",
        "Link setting object category 3",
    )?;
    let object_category_four = read_light_category(
        &mut reader,
        "Ambient color object category 4",
        "Fog color object category 4",
        "Fog density object category 4",
        "Link setting object category 4",
    )?;

    Ok(GlobalLightKeyframeRecord {
        header,
        link_all_sliders,
        terrain,
        object_category_one,
        object_category_two,
        object_category_three,
        object_category_four,
        sky_colour: reader.color("Sky color")?,
        water_ambient: reader.color("Water ambient")?,
        water_colour: reader.color("Water color")?,
        time: reader.float("Time")?,
    })
}

/// Extracts one `DirlightKeyframe` projection using its explicit schema order.
pub(crate) fn extract_dirlight_keyframe(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<DirlightKeyframeRecord, MissionError> {
    let mut reader = task_reader(call, "DirlightKeyframe");

    Ok(DirlightKeyframeRecord {
        header,
        beta: reader.float("Beta")?,
        gamma: reader.float("Gamma")?,
        front_colour: reader.color("Front Color")?,
        back_colour: reader.color("Back Color")?,
        time: reader.float("Time")?,
    })
}

/// Extracts one `LightmapInfo` projection using its explicit schema order.
pub(crate) fn extract_lightmap_info(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<LightmapInfoRecord, MissionError> {
    let mut reader = task_reader(call, "LightmapInfo");

    Ok(LightmapInfoRecord {
        header,
        texture_scale: reader.float("Texture scale")?,
        passes: reader.int("Passes")?,
        hemicube_resolution: reader.int("Hemicube resolution")?,
        dirlight_resolution: reader.int("Dirlight resolution")?,
        gamma: reader.float("Gamma")?,
        max_radiosity_per_square_meter: reader.float("Max radiosity per square meter")?,
        indoors_ambient_light: reader.color("Indoors ambient light")?,
        filename: reader.string("Filename")?,
    })
}
