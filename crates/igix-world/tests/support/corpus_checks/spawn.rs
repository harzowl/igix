use igix_mission::MissionData;
use igix_world::WorldScene;

/// Verifies spawn anchoring and sky/fog projection against mission records.
pub fn verify_spawn_and_sky(scene: &WorldScene, data: &MissionData) {
    verify_player_spawn(scene, data);
    verify_sky_scene(scene, data);
}

/// Verifies player spawn model, team, raw origin and camera orientation.
fn verify_player_spawn(scene: &WorldScene, data: &MissionData) {
    let player = &data.world_state.human_players[0];

    assert_eq!(scene.geometry.spawn.model, player.heading_model.model);
    assert_eq!(scene.geometry.spawn.team, player.team);
    assert_eq!(
        scene.geometry.spawn.source_raw.x,
        f64::from(player.position.x)
    );
    assert_eq!(
        scene.geometry.spawn.source_raw.y,
        f64::from(player.position.y)
    );
    assert_eq!(
        scene.geometry.spawn.source_raw.z,
        f64::from(player.position.z)
    );
    assert_eq!(scene.geometry.spawn.render_position.x, 0.0);
    assert!(
        (scene.geometry.spawn.render_position.y - igix_core::HUMAN_STANDING_TARGET_HEIGHT as f32)
            .abs()
            < 1.0e-6
    );
    assert_eq!(scene.geometry.spawn.render_position.z, 0.0);
    assert!(
        (scene.geometry.spawn.feet_position().y + igix_core::HUMAN_BODY_ORIGIN_HEIGHT as f32).abs()
            < 1.0e-6
    );
    assert!(
        (scene.geometry.spawn.camera_yaw - (player.heading_model.gamma + std::f32::consts::PI))
            .abs()
            < 1.0e-6
    );
    assert_eq!(scene.geometry.spawn.camera_pitch, 0.0);
}

/// Verifies fog, dome, cloud layer and texture fields against extracted sky tasks.
fn verify_sky_scene(scene: &WorldScene, data: &MissionData) {
    verify_sky_dome(scene, data);
    verify_cloud_layers(scene, data);
}

/// Verifies fog colour, dome projection and decoded sky texture fields.
fn verify_sky_dome(scene: &WorldScene, data: &MissionData) {
    let sky = &data.world_state.flat_skies[0];

    assert_eq!(scene.presentation.sky.clear_colour.red, sky.fog_color.red);
    assert_eq!(
        scene.presentation.sky.clear_colour.green,
        sky.fog_color.green
    );
    assert_eq!(scene.presentation.sky.clear_colour.blue, sky.fog_color.blue);
    assert_eq!(
        scene.presentation.sky.dome_environment.z_position,
        sky.z_position
    );
    assert_eq!(
        scene.presentation.sky.dome_environment.distance,
        sky.distance
    );
    assert_eq!(
        scene.presentation.sky.dome_environment.dome_angle_radians,
        sky.dome_angle_degrees.to_radians()
    );
    assert_eq!(
        scene.presentation.sky.dome_environment.snap_colours,
        sky.snap_colours
    );
    assert_eq!(
        scene.presentation.sky.dome_environment.cloud_layers.len(),
        data.environment_state.flat_sky_layers.len()
    );
    assert_eq!(scene.presentation.sky.dome_environment.textures.len(), 1);
    assert_eq!(
        scene.presentation.sky.dome_environment.textures[0].width,
        64
    );
    assert_eq!(
        scene.presentation.sky.dome_environment.textures[0].height,
        64
    );
    assert!(scene.presentation.sky.dome_environment.textures[0].has_alpha);
}

/// Verifies each sky cloud layer matches its extracted texture, motion and tint.
fn verify_cloud_layers(scene: &WorldScene, data: &MissionData) {
    for (layer, record) in scene
        .presentation
        .sky
        .dome_environment
        .cloud_layers
        .iter()
        .zip(data.environment_state.flat_sky_layers.iter())
    {
        assert_eq!(layer.texture_file_name, record.texture_file_name);
        assert_eq!(layer.motion.scale, record.motion.scale);
        assert_eq!(layer.motion.x_speed, record.motion.x_speed);
        assert_eq!(layer.motion.y_speed, record.motion.y_speed);
        assert_eq!(layer.motion.alpha, record.motion.alpha);
        assert_eq!(layer.tint.red, record.color.red);
    }
}
