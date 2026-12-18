use bevy::math::Vec3;

use crate::fog::{FogRange, object_fog_range, terrain_fog_rate};
use crate::tests::approx;

#[test]
fn object_fog_range_matches_recovered_exponential_linearization() {
    let density = 0.01_f32;
    let rate = density * 4.096_f32;
    let near_distance = 18.0_f32;
    let far_distance = 22.0_f32;
    let near_factor = (-near_distance * rate).exp();
    let far_factor = (-far_distance * rate).exp();
    let ratio =
        (far_factor * near_distance - near_factor * far_distance) / (far_factor - near_factor);
    let expected_start = ratio - (ratio - near_distance) / near_factor;
    let range = object_fog_range(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, 20.0), 2.0, density);

    assert!(range.enabled);
    assert!(approx(range.start, expected_start));
    assert!(approx(range.end, ratio));
    assert!(range.start < range.end);
}

#[test]
fn object_fog_range_disables_zero_density_behind_camera_and_invalid_input() {
    let zero = object_fog_range(Vec3::ZERO, Vec3::Z, Vec3::Z * 10.0, 1.0, 0.0);
    let behind = object_fog_range(Vec3::ZERO, Vec3::Z, Vec3::NEG_Z * 10.0, 1.0, 0.01);
    let nan = object_fog_range(Vec3::ZERO, Vec3::Z, Vec3::Z * 10.0, 1.0, f32::NAN);
    let disabled = FogRange::disabled();

    assert!(!zero.enabled && !behind.enabled && !nan.enabled);
    assert!(!disabled.enabled);
    assert_eq!(disabled.start, 0.0);
    assert_eq!(disabled.end, 0.0);
}

#[test]
fn terrain_fog_rate_scales_density_and_guards_invalid_input() {
    assert!(approx(terrain_fog_rate(0.05), 0.2048));
    assert_eq!(terrain_fog_rate(0.0), 0.0);
    assert_eq!(terrain_fog_rate(-1.0), 0.0);
    assert_eq!(terrain_fog_rate(f32::NAN), 0.0);
    assert_eq!(terrain_fog_rate(f32::INFINITY), 0.0);
}
