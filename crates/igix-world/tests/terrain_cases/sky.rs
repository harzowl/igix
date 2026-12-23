//! Synthetic sky and lighting assertion helpers.

use super::super::*;

pub(crate) fn assert_sky(scene: &WorldScene) {
    let sky = &scene.presentation.sky;

    assert_eq!(sky.clear_colour, SceneColor::new(0.2, 0.3, 0.4));
    assert!(approx(sky.dome_environment.fog_amount, 0.75));
    assert!(approx(sky.dome_environment.z_position, 4.0));
    assert!(approx(sky.dome_environment.distance, 100.0));
    assert!(approx(
        sky.dome_environment.dome_angle_radians,
        15.0_f32.to_radians()
    ));
    assert!(sky.dome_environment.snap_colours);
    assert_eq!(sky.middle_colour_second, sky.middle_colour_first);
    assert_eq!(sky.bottom_colour_second, sky.bottom_colour_first);
    assert_eq!(sky.dome_environment.dome_stops.len(), 6);
    assert_eq!(sky.dome_environment.dome_stops[0], sky.top_colour);
    assert_eq!(sky.dome_environment.dome_stops[1], sky.top_colour);
    assert_eq!(sky.dome_environment.dome_stops[2], sky.middle_colour_first);
    assert_eq!(sky.dome_environment.dome_stops[3], sky.middle_colour_first);
    assert_eq!(sky.dome_environment.dome_stops[4], sky.bottom_colour_first);
    assert_eq!(sky.dome_environment.dome_stops[5], sky.bottom_colour_first);
    assert_eq!(sky.dome_environment.cloud_layers.len(), 1);
    assert_eq!(
        sky.dome_environment.cloud_layers[0].texture_file_name,
        support::data::SKY_TEXTURE_PATH
    );
    assert_eq!(sky.dome_environment.cloud_layers[0].texture_index, 0);
    assert!(approx(
        sky.dome_environment.cloud_layers[0].motion.alpha,
        1.0
    ));
    assert_eq!(
        sky.dome_environment.cloud_layers[0].tint,
        SceneColor::new(0.75, 0.96, 0.98)
    );
    assert_sky_texture(sky);
    assert_eq!(sky.dome_state, MaterialDrawState::sky_dome());
    assert_eq!(sky.cloud_state, MaterialDrawState::sky_cloud());
}

/// Asserts the decoded sky cloud texture dimensions, alpha and first pixel.
fn assert_sky_texture(sky: &igix_world::SkyScene) {
    assert_eq!(sky.dome_environment.textures.len(), 1);
    assert_eq!(
        sky.dome_environment.textures[0].pixels[0],
        Rgba8 {
            red: 30,
            green: 20,
            blue: 10,
            alpha: 128,
        }
    );
    assert!(sky.dome_environment.textures[0].has_alpha);
}

pub(crate) fn assert_lighting(scene: &WorldScene) {
    let lighting = &scene.presentation.lighting;

    assert!(approx(lighting.global_keyframe_time, 0.5));
    assert_eq!(
        lighting.terrain.ambient_colour,
        SceneColor::new(0.25, 0.25, 0.25)
    );
    assert_eq!(lighting.terrain.fog_colour, SceneColor::new(0.5, 0.5, 0.5));
    assert!(approx(lighting.terrain.fog_density, 0.05));
    assert_eq!(
        lighting.object_category_one.ambient_colour,
        SceneColor::new(0.3, 0.3, 0.3)
    );
    assert!(approx(lighting.object_category_one.fog_density, 0.1));
    assert!(approx(lighting.object_category_four.fog_density, 0.25));

    let global_light = lighting.global_light.expect("global light");

    assert!(approx(global_light.radiosity_intensity, 2.5));
    assert!(approx(global_light.texture_filter_gamma, 1.2));
    assert_eq!(
        global_light.texture_filter_ambient_colour,
        SceneColor::new(0.1, 0.2, 0.3)
    );
    assert_eq!(
        global_light.texture_filter_scale,
        SceneColor::new(1.0, 0.5, 0.25)
    );
    assert_eq!(lighting.sky_colour, SceneColor::new(0.5, 0.6, 0.8));
    assert_eq!(lighting.water_ambient, SceneColor::new(0.2, 0.3, 0.4));
    assert_eq!(lighting.water_colour, SceneColor::new(0.1, 0.2, 0.3));
    assert_directional_lighting(lighting);
    assert_terrain_palette(lighting);
}

/// Asserts the synthetic directional light time, direction and colour flags.
fn assert_directional_lighting(lighting: &igix_world::LightingScene) {
    assert!(approx(lighting.dirlight.time, 0.0));
    assert!(approx(lighting.dirlight.direction.x, 1.0));
    assert!(approx(lighting.dirlight.direction.y, 0.0));
    assert!(approx(lighting.dirlight.direction.z, 0.0));
    assert_eq!(
        lighting.dirlight.front_colour,
        SceneColor::new(1.0, 0.5, 0.25)
    );
    assert!(lighting.dirlight.affects_terrain && lighting.dirlight.affects_objects);
    assert!(lighting.dirlight.has_task);
}

/// Asserts the generated terrain palette endpoints and length.
fn assert_terrain_palette(lighting: &igix_world::LightingScene) {
    assert_eq!(lighting.terrain_palette.len(), 256);
    assert_eq!(lighting.terrain_palette[0], Rgba8::opaque(64, 64, 64));
    assert_eq!(lighting.terrain_palette[255], Rgba8::opaque(255, 191, 128));
}
