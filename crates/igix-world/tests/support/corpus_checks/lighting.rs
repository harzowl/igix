use igix_mission::MissionData;
use igix_world::WorldScene;

/// Verifies global and directional lighting plus terrain palette projection.
pub fn verify_lighting(scene: &WorldScene, data: &MissionData) {
    verify_global_and_directional_lights(scene, data);
    verify_directional_direction_and_palette(scene, data);

    let control = data
        .environment_state
        .mipmap_control
        .as_ref()
        .expect("mipmap control task");

    assert_eq!(
        scene.presentation.mipmap.standard_lod_bias,
        control.standard_lod_bias
    );
}

/// Verifies earliest keyframe palette and directional light colour fields.
fn verify_global_and_directional_lights(scene: &WorldScene, data: &MissionData) {
    verify_global_lighting(scene, data);
    verify_directional_colours(scene, data);
}

/// Verifies terrain palette and object category values against global keyframes.
fn verify_global_lighting(scene: &WorldScene, data: &MissionData) {
    let global = data
        .static_state
        .global_light_keyframes
        .iter()
        .min_by(|left, right| left.time.total_cmp(&right.time))
        .expect("global keyframe");

    assert_eq!(
        scene.presentation.lighting.global_keyframe_time,
        global.time
    );
    assert_eq!(
        scene.presentation.lighting.terrain.ambient_colour.red,
        global.terrain.ambient_colour.red
    );
    assert_eq!(
        scene.presentation.lighting.terrain.fog_density,
        global.terrain.fog_density * 0.0005
    );
    assert_eq!(global.object_category_one.link_setting, 0);
    assert_eq!(global.object_category_four.link_setting, 3);
    assert_eq!(
        scene
            .presentation
            .lighting
            .object_category_one
            .ambient_colour
            .red,
        global.terrain.ambient_colour.red
    );
    assert_eq!(
        scene
            .presentation
            .lighting
            .object_category_four
            .ambient_colour
            .blue,
        global.terrain.ambient_colour.blue
    );
}

/// Verifies directional light time, colours and task attachment flags.
fn verify_directional_colours(scene: &WorldScene, data: &MissionData) {
    let dir = data
        .static_state
        .dir_light_keyframes
        .iter()
        .min_by(|left, right| left.time.total_cmp(&right.time))
        .expect("dirlight keyframe");

    assert_eq!(scene.presentation.lighting.dirlight.time, dir.time);
    assert_eq!(
        scene.presentation.lighting.dirlight.front_colour.red,
        dir.front_colour.red
    );
    assert_eq!(
        scene.presentation.lighting.dirlight.back_colour.green,
        dir.back_colour.green
    );
    assert!(scene.presentation.lighting.dirlight.has_task);
}

/// Verifies normalized directional vector, palette length and global radiosity.
fn verify_directional_direction_and_palette(scene: &WorldScene, data: &MissionData) {
    let direction = scene.presentation.lighting.dirlight.direction;
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();

    assert!((length - 1.0).abs() < 1.0e-5);
    assert_eq!(scene.presentation.lighting.terrain_palette.len(), 256);
    assert_eq!(
        scene
            .presentation
            .lighting
            .global_light
            .expect("global task")
            .radiosity_intensity,
        data.environment_state.global_lights[0].radiosity_intensity
    );
}
