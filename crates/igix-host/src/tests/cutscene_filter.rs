//! Cutscene filter data mapping and overlay label tests.

use igix_gameplay::flow::{
    CutsceneCameraEffects, CutsceneCameraPose, CutsceneFilterColor, CutsceneFilterMode,
};
use igix_gameplay::player::WorldVector;
use igix_gameplay::random::PseudoRandomState;

use crate::cutscene_filter::{
    CutsceneFilterModeValue, FILTER_ALPHA, band_label_text, band_label_visible,
    filter_layer_visible, uniform_for_pose,
};
use crate::cutscene_filter_line::{CameraFilterRandom, LineTableState, line_table_image};
use crate::cutscene_overlay::filter_label_color;
use crate::cutscene_overlay_metrics::overlay_font_size_for_bytes;

/// Builds one cutscene camera pose for filter tests.
fn pose(
    filter_mode: CutsceneFilterMode,
    filter_color: CutsceneFilterColor,
    noise: f64,
    filter_mode_number: i32,
) -> CutsceneCameraPose {
    CutsceneCameraPose {
        position: WorldVector::new(0.0, 0.0, 0.0),
        forward: WorldVector::new(0.0, 0.0, 1.0),
        up: WorldVector::new(0.0, 1.0, 0.0),
        fov_scale: 1.0,
        viewport_height_factor: 0.7,
        filter_mode_number,
        effects: CutsceneCameraEffects {
            noise,
            camera_shake: 0.0,
        },
        playback_seconds: 0.0,
        time_of_day: 0.0,
        camera_keyframe_index: 0,
        filter_mode,
        filter_color,
    }
}

#[test]
fn band_filter_uniform_uses_authored_qvm_colour_noise_and_mode() {
    let pose = pose(
        CutsceneFilterMode::Band,
        CutsceneFilterColor {
            red: 0.6,
            green: 1.0,
            blue: 0.8,
        },
        0.1,
        1,
    );
    let (params, color, screen) = uniform_for_pose(&pose, 1484.0, 952.0).parts();

    assert_eq!(params.x, 2.0);
    assert!((params.y - 0.1).abs() < 1.0e-6);
    assert!((color.x - 0.6).abs() < 1.0e-6);
    assert!((color.y - 1.0).abs() < 1.0e-6);
    assert!((color.z - 0.8).abs() < 1.0e-6);
    assert!((color.w - FILTER_ALPHA).abs() < 1.0e-6);
    assert_eq!(screen.x, 1484.0);
    assert_eq!(screen.y, 952.0);
}

#[test]
fn filter_mode_codes_and_visibility_follow_authored_mode() {
    let plain = CutsceneFilterColor {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
    };
    let band = pose(CutsceneFilterMode::Band, plain, 0.1, 1);
    let update = pose(CutsceneFilterMode::BandUpdate, plain, 0.1, 1);
    let line = pose(CutsceneFilterMode::Line, plain, 1.0, 1);
    let none = pose(CutsceneFilterMode::None, plain, 1.0, 1);
    let handicam = pose(CutsceneFilterMode::Handicam, plain, 0.1, 1);

    assert_eq!(CutsceneFilterMode::None.filter_mode_value(), 0.0);
    assert_eq!(CutsceneFilterMode::Line.filter_mode_value(), 1.0);
    assert_eq!(CutsceneFilterMode::Band.filter_mode_value(), 2.0);
    assert_eq!(CutsceneFilterMode::BandUpdate.filter_mode_value(), 2.0);
    assert_eq!(CutsceneFilterMode::Handicam.filter_mode_value(), 3.0);
    assert!(filter_layer_visible(Some(band)));
    assert!(filter_layer_visible(Some(update)));
    assert!(filter_layer_visible(Some(line)));
    assert!(filter_layer_visible(Some(handicam)));
    assert!(!filter_layer_visible(Some(none)));
    assert!(!filter_layer_visible(None));
}

#[test]
fn band_label_uses_engine_mode_number_and_requires_noise() {
    let colour = CutsceneFilterColor {
        red: 0.6,
        green: 1.0,
        blue: 0.8,
    };
    let first = pose(CutsceneFilterMode::Band, colour, 0.1, 1);
    let cycled = pose(CutsceneFilterMode::BandUpdate, colour, 0.1, 4);
    let solid = pose(CutsceneFilterMode::Band, colour, 0.0, 1);
    let line = pose(CutsceneFilterMode::Line, colour, 1.0, 1);

    assert!(band_label_visible(Some(first)));
    assert!(band_label_visible(Some(cycled)));
    assert!(!band_label_visible(Some(solid)));
    assert!(!band_label_visible(Some(line)));
    assert_eq!(band_label_text(&first), "CAMERA 1");
    assert_eq!(band_label_text(&cycled), "CAMERA 4");
}

#[test]
fn line_filter_table_uses_reference_prng_and_spacing() {
    let mut random = PseudoRandomState::camera_filter();
    let mut image = line_table_image(720);
    let state = LineTableState::build(1.0, 1280.0, 720.0, &mut random, &mut image);

    assert_eq!(state.rows, 720);
    assert_eq!(state.spacing, 1.0);
    assert!((state.alpha - 1.0).abs() < 1.0e-6);

    let data = image.data.expect("line table bytes");
    let corner_x_one = f32::from_bits(u32::from_le_bytes(data[0..4].try_into().expect("x1 bytes")));

    assert!((corner_x_one - 411.914_06).abs() < 1.0e-3);
    assert_eq!(
        u32::from_le_bytes(data[8..12].try_into().expect("grey bytes")),
        164
    );
    assert_eq!(
        f32::from_bits(u32::from_le_bytes(data[4..8].try_into().expect("x2 bytes"))),
        453.974_15
    );
}

#[test]
fn filter_label_uses_reference_grey_scale() {
    let color = filter_label_color().to_linear();
    let expected = 100.0 / 128.0;

    assert!((color.red - expected).abs() < 1.0e-6);
    assert!((color.green - expected).abs() < 1.0e-6);
    assert!((color.blue - expected).abs() < 1.0e-6);
    assert_eq!(color.alpha, 1.0);
}

#[test]
fn overlay_font_size_fits_reference_configured_font_box() {
    let arimo = include_bytes!("../runtime/fonts/arimo.ttf");

    assert_eq!(overlay_font_size_for_bytes(arimo), Some(16.0));
    assert_eq!(overlay_font_size_for_bytes(&[]), None);
}

#[test]
fn handicam_battery_blinks_on_retail_task_clock_and_resets_per_keyframe() {
    let colour = CutsceneFilterColor {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
    };
    let mut animation = crate::cutscene_filter::CutsceneFilterAnimation::default();
    let mut at = |playback_seconds: f64, keyframe: usize| {
        let mut pose = pose(CutsceneFilterMode::Handicam, colour, 0.0, 1);
        pose.playback_seconds = playback_seconds;
        pose.camera_keyframe_index = keyframe;
        animation.advance_for_pose(&pose, (playback_seconds * 30.0).floor() as u64);

        animation.handicam_battery_visible()
    };

    assert!(!at(0.0, 19));
    assert!(!at(0.7, 19));
    assert!(at(0.8, 19));
    assert!(at(1.5, 19));
    assert!(!at(1.6, 19));
    assert!(!at(2.0, 19));
    assert!(!at(2.3, 20));
    assert!(at(3.1, 20));
}
