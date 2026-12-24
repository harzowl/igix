use bevy::math::Vec3;

use bevy::prelude::{App, Update, Visibility};

use crate::camera::CameraSnapshot;
use crate::dynamic::DynamicSectionLink;
use crate::object_override::DynamicObjectOverrides;
use crate::systems::{
    BreakableVisual, CameraTracking, ObjectCullBound, PresentationVariant, cull_model_objects,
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

    assert!(bound((0.0, 0.0, -10.0), 1.0).is_visible(&camera));
    assert!(!bound((0.0, 0.0, 10.0), 1.0).is_visible(&camera));
    assert!(!bound((100.0, 0.0, -10.0), 1.0).is_visible(&camera));
    assert!(!bound((0.0, 0.0, -1000.0), 0.2).is_visible(&camera));
    assert!(bound((0.0, 0.0, -100.0), 5.0).is_visible(&camera));
    assert!(bound((0.0, 0.0, 0.0), 1.0).is_visible(&camera));
}

/// Builds one culling test app with the required resources.
fn culling_app() -> App {
    let mut app = App::new();

    app.init_resource::<CameraTracking>();
    app.init_resource::<DynamicObjectOverrides>();
    app.add_systems(Update, cull_model_objects);

    app
}

/// Spawns one culled entity with an explicit marker component.
fn spawn_culled<T: bevy::ecs::component::Component>(
    app: &mut App,
    component: T,
) -> bevy::prelude::Entity {
    app.world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 1.0),
            Visibility::Visible,
            component,
        ))
        .id()
}

/// Spawns one culled presentation variant entity for the supplied raw task.
fn spawn_variant(
    app: &mut App,
    raw_task_index: usize,
    model_name: &str,
    active: bool,
    visibility: Visibility,
) -> bevy::prelude::Entity {
    app.world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 1.0),
            visibility,
            PresentationVariant {
                raw_task_index,
                model_instance_index: 0,
                attachment_path: Vec::new(),
                model_name: model_name.to_owned(),
                active,
            },
        ))
        .id()
}

#[test]
fn inactive_presentation_variant_stays_hidden_even_when_visible_to_camera() {
    let mut app = culling_app();
    let visible = spawn_variant(&mut app, 1, "on", true, Visibility::Hidden);
    let hidden = spawn_variant(&mut app, 1, "off", false, Visibility::Visible);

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

#[test]
fn disabled_container_task_hides_active_presentation_variant() {
    let mut app = culling_app();
    let hidden = spawn_variant(&mut app, 2, "on", true, Visibility::Visible);

    app.world_mut()
        .resource_mut::<DynamicObjectOverrides>()
        .replace(Vec::new(), vec![2]);
    app.update();

    assert_eq!(
        *app.world()
            .get::<Visibility>(hidden)
            .expect("container hidden"),
        Visibility::Hidden
    );
}

#[test]
fn disabled_container_task_hides_dynamic_section_entity() {
    let mut app = culling_app();
    let hidden = spawn_culled(
        &mut app,
        DynamicSectionLink {
            position: crate::scene::data::DynamicPlacementPosition {
                placement_index: 0,
                raw_task_index: 3,
                is_root: true,
                local_center: Vec3::ZERO,
                local_radius: 1.0,
            },
            section_indices: vec![0],
            copy_index: 0,
        },
    );

    app.world_mut()
        .resource_mut::<DynamicObjectOverrides>()
        .replace(Vec::new(), vec![3]);
    app.update();

    assert_eq!(
        *app.world()
            .get::<Visibility>(hidden)
            .expect("dynamic hidden"),
        Visibility::Hidden
    );
}

#[test]
fn inactive_breakable_visual_stays_hidden_even_when_visible_to_camera() {
    let mut app = culling_app();
    let hidden = spawn_culled(
        &mut app,
        BreakableVisual {
            placement_index: 5,
            active: false,
        },
    );

    app.update();

    assert_eq!(
        *app.world().get::<Visibility>(hidden).expect("hidden"),
        Visibility::Hidden
    );
}
