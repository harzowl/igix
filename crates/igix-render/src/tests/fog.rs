use crate::fog::terrain_fog_rate;
use crate::tests::approx;

#[test]
fn fog_rate_scales_density_and_guards_invalid_input() {
    assert!(approx(terrain_fog_rate(0.05), 0.2048));
    assert_eq!(terrain_fog_rate(0.0), 0.0);
    assert_eq!(terrain_fog_rate(-1.0), 0.0);
    assert_eq!(terrain_fog_rate(f32::NAN), 0.0);
    assert_eq!(terrain_fog_rate(f32::INFINITY), 0.0);
}
