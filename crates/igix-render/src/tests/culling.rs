use bevy::math::Vec3;

use bevy::prelude::{App, Update, Visibility};

use igix_world::{DetailMeshCategory, LodScene, ModelLodEntry, ModelLodLevel, ModelLodThresholds};

use crate::camera::CameraSnapshot;
use crate::dynamic::DynamicSectionLink;
use crate::object_override::DynamicObjectOverrides;
use crate::systems::{
    CameraTracking, LodRuntime, LodVariant, ObjectCullBound, PresentationVariant,
    cull_model_objects,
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

/// Builds a two-level explicit-distance LOD scene for runtime selection tests.
fn explicit_lod_scene() -> LodScene {
    let mut scene = LodScene::default();
    let entry = ModelLodEntry {
        model_name: "300_01_1".to_owned(),
        thresholds: Some(ModelLodThresholds {
            lod1: 7.0,
            lod2: 17.0,
            lod3: 30.0,
            lod4: 35.0,
            cutoff: 50.0,
        }),
        levels: vec![
            ModelLodLevel {
                model_name: "300_01_1".to_owned(),
                mesh_index: 0,
                complexity: 100,
            },
            ModelLodLevel {
                model_name: "300_01_2".to_owned(),
                mesh_index: 1,
                complexity: 50,
            },
        ],
    };

    scene.entries.insert("300_01_1".to_owned(), entry);

    scene
}

/// Spawns one LOD level entity for the runtime selection test.
fn spawn_lod_level(
    app: &mut App,
    level_index: usize,
    visibility: Visibility,
) -> bevy::prelude::Entity {
    app.world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 3.0),
            visibility,
            LodVariant {
                raw_task_index: 4,
                model_name: "300_01_1".to_owned(),
                category: DetailMeshCategory::Rigid,
                level_index,
            },
        ))
        .id()
}

/// Moves the active camera to one z coordinate and updates culling systems.
fn set_camera_z(app: &mut App, z: f32) {
    app.world_mut().resource_mut::<CameraTracking>().snapshot =
        camera(Vec3::new(0.0, 0.0, z), Vec3::NEG_Z);
    app.update();
}

/// Asserts both spawned LOD level entities have the expected visibility.
fn assert_lod_visibility(
    app: &App,
    level_zero: bevy::prelude::Entity,
    level_one: bevy::prelude::Entity,
    expected_zero: Visibility,
    expected_one: Visibility,
) {
    assert_eq!(
        *app.world().get::<Visibility>(level_zero).expect("level 0"),
        expected_zero
    );
    assert_eq!(
        *app.world().get::<Visibility>(level_one).expect("level 1"),
        expected_one
    );
}

#[test]
fn runtime_lod_selection_switches_levels_and_applies_loaded_cutoff() {
    let mut app = culling_app();

    app.insert_resource(LodRuntime {
        scene: explicit_lod_scene(),
    });

    let level_zero = spawn_lod_level(&mut app, 0, Visibility::Visible);
    let level_one = spawn_lod_level(&mut app, 1, Visibility::Visible);

    set_camera_z(&mut app, -5.0);
    assert_lod_visibility(
        &app,
        level_zero,
        level_one,
        Visibility::Visible,
        Visibility::Hidden,
    );

    set_camera_z(&mut app, 5.0);
    assert_lod_visibility(
        &app,
        level_zero,
        level_one,
        Visibility::Hidden,
        Visibility::Visible,
    );

    set_camera_z(&mut app, 45.0);
    assert_lod_visibility(
        &app,
        level_zero,
        level_one,
        Visibility::Hidden,
        Visibility::Hidden,
    );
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
    let hidden = app
        .world_mut()
        .spawn((
            bound((0.0, 0.0, -10.0), 1.0),
            Visibility::Visible,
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
                level_index: 0,
            },
        ))
        .id();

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
