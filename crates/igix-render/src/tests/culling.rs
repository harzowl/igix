use bevy::math::Vec3;

use crate::camera::CameraSnapshot;
use crate::systems::{ObjectCullBound, object_is_visible};

fn camera(position: Vec3, forward: Vec3) -> CameraSnapshot {
    CameraSnapshot {
        position,
        forward: forward.normalize(),
        right: Vec3::X,
        up: Vec3::Y,
        aspect: 16.0 / 9.0,
        tan_half_fov_y: 0.75,
    }
}

fn bound(center: (f32, f32, f32), radius: f32) -> ObjectCullBound {
    ObjectCullBound {
        center: Vec3::new(center.0, center.1, center.2),
        radius,
    }
}

#[test]
fn object_culling_rejects_behind_outside_and_tiny_distant_bounds() {
    let camera = camera(Vec3::ZERO, Vec3::NEG_Z);

    assert!(object_is_visible(&bound((0.0, 0.0, -10.0), 1.0), &camera));
    assert!(!object_is_visible(&bound((0.0, 0.0, 10.0), 1.0), &camera));
    assert!(!object_is_visible(
        &bound((100.0, 0.0, -10.0), 1.0),
        &camera
    ));
    assert!(!object_is_visible(
        &bound((0.0, 0.0, -1000.0), 0.2),
        &camera
    ));
    assert!(object_is_visible(&bound((0.0, 0.0, -100.0), 5.0), &camera));
    assert!(object_is_visible(&bound((0.0, 0.0, 0.0), 1.0), &camera));
}
