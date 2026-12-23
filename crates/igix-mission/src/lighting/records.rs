//! Public lighting and keyframe task record types.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, TaskHeader};

/// Typed `MipMapControl` renderer sampling task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [MipMapControl], store = lighting::mipmap_controls)]
pub struct MipMapControlRecord {
    /// Raw task index, id and script name for `MipMapControlRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Authored `LOD blend` flag preserved from the task.
    ///
    /// Unused metadata: recovered `RegisterMipMapControlClass` declares the
    /// byte at task `+0x2c` and `MipMapControlUpdateHandler` never reads it.
    #[task(field = "LOD blend")]
    pub lod_blend: bool,

    /// Authored mipmap mode selector preserved from the task.
    ///
    /// Unused metadata: recovered `RegisterMipMapControlClass` declares task
    /// `+0x28`; `MipMapControlUpdateHandler` only uploads the standard LOD
    /// bias and never reads this selector.
    #[task(field = "MipMap mode")]
    pub mipmap_mode: i32,

    /// Standard mipmapping LOD bias uploaded as texture stage state 19.
    #[task(field = "LOD bias (Standard MipMapping)")]
    pub standard_lod_bias: f32,

    /// Trilinear mipmapping LOD bias preserved from the task.
    ///
    /// Unused metadata: recovered `RegisterMipMapControlClass` declares task
    /// `+0x24`; `MipMapControlUpdateHandler` uploads only task `+0x20`.
    #[task(field = "LOD bias (Trilinear MipMapping)")]
    pub trilinear_lod_bias: f32,
}

/// Typed `GlobalLight` task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [GlobalLight], store = lighting::global_lights)]
pub struct GlobalLightRecord {
    /// Raw task index, id and script name for `GlobalLightRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Radiosity intensity from the declared first Real32 field for `GlobalLightRecord`.
    ///
    /// Unused metadata: recovered `RegisterGlobalLightTaskTypes` declares the
    /// value at task `+0x48`, but `GlobalLightEventHandler0`,
    /// `UpdateGlobalLightKeyframeRange` and `UpdateGlobalLightRendering` never
    /// read that task field; all live lighting comes from keyframe categories.
    #[task(field = "Radiosity intensity")]
    pub radiosity_intensity: f32,

    /// Texture filter ambient colour channels for `GlobalLightRecord`.
    ///
    /// Unused metadata: recovered task initialization and
    /// `SaveGlobalRenderState` copy the seven-float record, but the executable
    /// contains no reader of that global render-state block; preserved on
    /// `LightingScene` without a substitute.
    #[task(field = "Texture filter ambient colour")]
    pub texture_filter_ambient_colour: ColorRgb,

    /// Texture filter scale channels for `GlobalLightRecord`.
    ///
    /// Unused metadata: preserved with the write-only global render-state
    /// record described by `texture_filter_ambient_colour`.
    #[task(field = "Texture filter scale")]
    pub texture_filter_scale: ColorRgb,

    /// Gamma input consumed by the texture-filter base-state fields for `GlobalLightRecord`.
    ///
    /// Unused metadata: preserved with the write-only global render-state
    /// record described by `texture_filter_ambient_colour`.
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
    ///
    /// Unused metadata: recovered `RegisterDirlightTaskTypes` declares the
    /// value in reserved bytes at task `+0x50`, but `DirlightEventHandler0`,
    /// `UpdateDirlightLighting` and the pooled effect copy never read it.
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

    /// Second object lighting category and link source.
    ///
    /// Resolved by authored link settings into the rendered category set; the
    /// recovered renderer publishes all five category arrays but only reads
    /// terrain and first-object category globals.
    pub object_category_two: LightCategoryState,

    /// Third object lighting category and link source.
    ///
    /// Resolved by authored link settings into the rendered category set; the
    /// recovered renderer publishes all five category arrays but only reads
    /// terrain and first-object category globals.
    pub object_category_three: LightCategoryState,

    /// Fourth object lighting category and link source.
    ///
    /// Resolved by authored link settings into the rendered category set; the
    /// recovered renderer publishes all five category arrays but only reads
    /// terrain and first-object category globals.
    pub object_category_four: LightCategoryState,

    /// Sky colour channels carried as the first base-state vector.
    ///
    /// Unused metadata: recovered `SetGlobalLightBaseStateA` writes the
    /// write-only sky debug direction and `SetGlobalLightBaseStateB` copies
    /// the vector into the water task's `+0x4b58` state; no recovered sky or
    /// water shading reader consumes it, so the value is preserved on
    /// `LightingScene` without a substitute.
    pub sky_colour: ColorRgb,

    /// Water ambient colour channels carried later in the base-state block.
    ///
    /// Unused metadata: recovered keyframe interpolation copies the base-state
    /// block, but `SetGlobalLightBaseStateA/B` only read the first three
    /// floats and no recovered reader touches this vector.
    pub water_ambient: ColorRgb,

    /// Water colour channels carried later in the base-state block.
    ///
    /// Unused metadata: recovered keyframe interpolation copies the base-state
    /// block, but `SetGlobalLightBaseStateA/B` only read the first three
    /// floats and no recovered reader touches this vector.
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
    ///
    /// Unused metadata: `LightmapInfoParameterHandler` overwrites task
    /// `+0x8c` with `1.0f` before reloading resources, and the reconstructed
    /// `LoadLightmapResource` ignores its cell-scale argument.
    #[task(field = "Texture scale")]
    pub texture_scale: f32,

    /// Radiosity pass count for `LightmapInfoRecord`.
    ///
    /// Unused metadata: recovered `LightmapInfoInitializeHandler` writes `+0xb4`
    /// to `1` and no recovered runtime reader references the field.
    #[task(field = "Passes")]
    pub passes: i32,

    /// Hemicube resolution declared for radiosity lightmap generation for `LightmapInfoRecord`.
    ///
    /// Unused metadata: `LightmapInfoParameterHandler` passes `+0xa4` only to
    /// `CreateLightmapGridTable`, whose result is destroyed immediately; no
    /// runtime consumer persists or uses the generated grid.
    #[task(field = "Hemicube resolution")]
    pub hemicube_resolution: i32,

    /// Dirlight shadow-map resolution declared for generation for `LightmapInfoRecord`.
    ///
    /// Unused metadata: recovered `LightmapInfoParameterHandler` never reads
    /// task `+0xa0`; runtime lightmap reload uses the `.lmp` filename only.
    #[task(field = "Dirlight resolution")]
    pub dirlight_resolution: i32,

    /// Gamma adjustment input declared for lightmap generation for `LightmapInfoRecord`.
    ///
    /// Unused metadata: recovered `LightmapInfoParameterHandler` never reads
    /// task `+0x90`; no runtime lightmap shader or bake path consumes it.
    #[task(field = "Gamma")]
    pub gamma: f32,

    /// Maximum radiosity per square metre for `LightmapInfoRecord`.
    ///
    /// Unused metadata: recovered `LightmapInfoParameterHandler` never reads
    /// task `+0x94`; the reconstructed resource loader ignores configuration.
    #[task(field = "Max radiosity per square meter")]
    pub max_radiosity_per_square_meter: f32,

    /// Indoors ambient light colour channels for `LightmapInfoRecord`.
    ///
    /// Unused metadata: recovered `LightmapInfoInitializeHandler` clears task
    /// `+0xd0` through `+0xd8` and no recovered runtime reader uses the value.
    #[task(field = "Indoors ambient light")]
    pub indoors_ambient_light: ColorRgb,

    /// Lightmap filename stem for `LightmapInfoRecord`.
    #[task(field = "Filename", ty = StringShort)]
    pub filename: String,
}
