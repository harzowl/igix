//! Synthetic lighting records for world fixture missions.

use igix_mission::{
    ColorRgb, DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightCategoryState, TaskHeader,
};

pub fn header(index: usize, id: i32, name: &str) -> TaskHeader {
    TaskHeader {
        raw_task_index: index,
        task_id: id,
        script_name: name.to_owned(),
    }
}

pub fn color(red: f32, green: f32, blue: f32) -> ColorRgb {
    ColorRgb { red, green, blue }
}

fn category(ambient: f32, fog: f32, density: f32) -> LightCategoryState {
    LightCategoryState {
        ambient_colour: color(ambient, ambient, ambient),
        fog_colour: color(fog, fog, fog),
        fog_density: density,
        link_setting: -1,
    }
}

pub fn global_light_records() -> Vec<GlobalLightRecord> {
    vec![GlobalLightRecord {
        header: header(39, -1, "global"),
        radiosity_intensity: 2.5,
        texture_filter_ambient_colour: color(0.1, 0.2, 0.3),
        texture_filter_scale: color(1.0, 0.5, 0.25),
        texture_filter_gamma: 1.2,
    }]
}

pub fn dir_light_records() -> Vec<DirlightRecord> {
    vec![DirlightRecord {
        header: header(41, -1, "dir"),
        affects_terrain: true,
        affects_objects: true,
        radiosity_intensity: 3.0,
    }]
}

pub fn global_keyframe_records() -> Vec<GlobalLightKeyframeRecord> {
    let first = GlobalLightKeyframeRecord {
        header: header(40, -1, "global_keys"),
        link_all_sliders: false,
        time: 0.5,
        terrain: category(0.25, 0.5, 100.0),
        object_category_one: category(0.3, 0.55, 200.0),
        object_category_two: category(0.35, 0.6, 300.0),
        object_category_three: category(0.4, 0.65, 400.0),
        object_category_four: category(0.45, 0.7, 500.0),
        sky_colour: color(0.5, 0.6, 0.8),
        water_ambient: color(0.2, 0.3, 0.4),
        water_colour: color(0.1, 0.2, 0.3),
    };
    let mut later = first.clone();

    later.time = 2.0;
    later.terrain = category(0.8, 0.8, 10.0);

    vec![first, later]
}

pub fn dir_keyframe_records() -> Vec<DirlightKeyframeRecord> {
    let first = DirlightKeyframeRecord {
        header: header(42, -1, "dir_keys"),
        beta: 0.0,
        gamma: 0.0,
        front_colour: color(1.0, 0.5, 0.25),
        back_colour: color(0.1, 0.2, 0.3),
        time: 0.0,
    };
    let mut later = first.clone();

    later.beta = 0.5;
    later.gamma = 0.25;
    later.time = 1.5;

    vec![first, later]
}
