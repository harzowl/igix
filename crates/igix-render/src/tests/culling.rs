use bevy::math::Vec3;

use bevy::prelude::{App, Update, Visibility};

use crate::camera::CameraSnapshot;
use crate::systems::{
    CameraTracking, ObjectCullBound, PresentationVariant, cull_model_objects, object_is_visible,
};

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

#[test]
fn inactive_presentation_variant_stays_hidden_even_when_visible_to_camera() {
    let mut app = App::new();

    app.init_resource::<CameraTracking>();
    app.add_systems(Update, cull_model_objects);

    let visible = app
        .world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 1.0),
            Visibility::Hidden,
            PresentationVariant {
                raw_task_index: 1,
                model_name: "on".to_owned(),
                active: true,
            },
        ))
        .id();
    let hidden = app
        .world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 1.0),
            Visibility::Visible,
            PresentationVariant {
                raw_task_index: 1,
                model_name: "off".to_owned(),
                active: false,
            },
        ))
        .id();

    app.update();

    assert_eq!(
        *app.world().get::<Visibility>(visible).expect("visible"),
        Visibility::Visible
    );
    assert_eq!(
        *app.world().get::<Visibility>(hidden).expect("hidden"),
        Visibility::Hidden
    );
}
