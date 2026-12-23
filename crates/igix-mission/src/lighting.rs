//! Typed global/directional light and lightmap metadata task projections.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, TaskHeader};

mod records;

pub use records::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightCategoryState, LightmapInfoRecord, MipMapControlRecord,
};

/// Global light keyframe slider link flag.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeSliderState {
    /// Link-all-sliders control value for `GlobalLightKeyframeTask`.
    #[task(field = "Link All Sliders", ty = PushButton)]
    link_all_sliders: bool,
}

/// Global light keyframe terrain density and link state.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeTerrain {
    /// Terrain fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density terrain")]
    terrain_density: f32,

    /// Terrain link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting terrain")]
    terrain_link: i32,
}

/// Global light keyframe first object-category density and link state.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeCategory {
    /// First category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 1")]
    category_one_density: f32,

    /// First category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 1")]
    category_one_link: i32,
}

/// Global light keyframe second object-category density and link state.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeCategoryTwo {
    /// Second category fog density for `GlobalLightKeyframeTask`.
    #[task(field = "Fog density object category 2")]
    category_two_density: f32,

    /// Second category link setting for `GlobalLightKeyframeTask`.
    #[task(field = "Link setting object category 2")]
    category_two_link: i32,
}

/// Global light keyframe slider, terrain and first two object-category fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeFirstHalf {
    /// Global light keyframe slider link flag.
    #[task(component)]
    slider_state: GlobalLightKeyframeSliderState,

    /// Ambient RGB channels serialized for the terrain lighting category for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color terrain")]
    terrain_ambient: ColorRgb,

    /// Fog RGB channels serialized for the terrain lighting category for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color terrain")]
    terrain_fog: ColorRgb,

    /// Global light keyframe terrain density and link state.
    #[task(component)]
    global_light_keyframe_terrain: GlobalLightKeyframeTerrain,

    /// Ambient RGB channels serialized for object lighting category one for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 1")]
    category_one_ambient: ColorRgb,

    /// Fog RGB channels serialized for object lighting category one for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 1")]
    category_one_fog: ColorRgb,

    /// Global light keyframe first object-category density and link state.
    #[task(component)]
    global_light_keyframe_category: GlobalLightKeyframeCategory,

    /// Ambient RGB channels serialized for object lighting category two for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 2")]
    category_two_ambient: ColorRgb,

    /// Fog RGB channels serialized for object lighting category two for `GlobalLightKeyframeTask`.
    #[task(field = "Fog color object category 2")]
    category_two_fog: ColorRgb,

    /// Global light keyframe second object-category density and link state.
    #[task(component)]
    category_two_state: GlobalLightKeyframeCategoryTwo,

    /// Ambient RGB channels serialized for object lighting category three for `GlobalLightKeyframeTask`.
    #[task(field = "Ambient color object category 3")]
    category_three_ambient: ColorRgb,
}

/// Global light keyframe third and fourth category fields, water and sky colours and timing.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct GlobalLightKeyframeSecondHalf {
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

/// Flat `GlobalLightKeyframe` field stream converted into category owners.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [GlobalLightKeyframe],
    store = lighting::global_light_keyframes,
    convert = convert_global_keyframe
)]
struct GlobalLightKeyframeTask {
    /// Raw task index, id and script name for `GlobalLightKeyframeTask`.
    #[task(header)]
    header: TaskHeader,

    /// Global light keyframe slider, terrain and first two object-category fields.
    #[task(component)]
    first_half: GlobalLightKeyframeFirstHalf,

    /// Global light keyframe third and fourth category fields, water and sky colours and timing.
    #[task(component)]
    second_half: GlobalLightKeyframeSecondHalf,
}

/// Converts the flat keyframe stream into its public category owner.
fn convert_global_keyframe(
    _task_type: crate::TaskType,
    task: GlobalLightKeyframeTask,
) -> GlobalLightKeyframeRecord {
    let categories = KeyframeCategories::from_task(&task);

    GlobalLightKeyframeRecord {
        header: task.header,
        link_all_sliders: task.first_half.slider_state.link_all_sliders,
        time: task.second_half.time,
        terrain: categories.terrain,
        object_category_one: categories.first_object,
        object_category_two: categories.second_object,
        object_category_three: categories.third_object,
        object_category_four: categories.fourth_object,
        sky_colour: task.second_half.sky_colour,
        water_ambient: task.second_half.water_ambient,
        water_colour: task.second_half.water_colour,
    }
}

/// Decoded category states for one global-light keyframe task.
struct KeyframeCategories {
    /// Terrain lighting category.
    terrain: LightCategoryState,

    /// First object lighting category.
    first_object: LightCategoryState,

    /// Second object lighting category.
    second_object: LightCategoryState,

    /// Third object lighting category.
    third_object: LightCategoryState,

    /// Fourth object lighting category.
    fourth_object: LightCategoryState,
}

impl KeyframeCategories {
    /// Extracts all five keyframe category states from flat task fields.
    fn from_task(task: &GlobalLightKeyframeTask) -> Self {
        Self {
            terrain: category(
                task.first_half.terrain_ambient,
                task.first_half.terrain_fog,
                task.first_half
                    .global_light_keyframe_terrain
                    .terrain_density,
                task.first_half.global_light_keyframe_terrain.terrain_link,
            ),
            first_object: category(
                task.first_half.category_one_ambient,
                task.first_half.category_one_fog,
                task.first_half
                    .global_light_keyframe_category
                    .category_one_density,
                task.first_half
                    .global_light_keyframe_category
                    .category_one_link,
            ),
            second_object: category(
                task.first_half.category_two_ambient,
                task.first_half.category_two_fog,
                task.first_half.category_two_state.category_two_density,
                task.first_half.category_two_state.category_two_link,
            ),
            third_object: category(
                task.first_half.category_three_ambient,
                task.second_half.category_three_fog,
                task.second_half.category_three_density,
                task.second_half.category_three_link,
            ),
            fourth_object: category(
                task.second_half.category_four_ambient,
                task.second_half.category_four_fog,
                task.second_half.category_four_density,
                task.second_half.category_four_link,
            ),
        }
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
