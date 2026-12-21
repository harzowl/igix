//! Per-frame camera tracking and sky, cloud and terrain uniform updates.

use bevy::prelude::{
    Assets, Camera3d, Component, GlobalTransform, Handle, Projection, Quat, Query, Res, ResMut,
    Resource, Time, Transform, Vec3, Visibility, With,
};

use crate::camera::CameraSnapshot;
use crate::dynamic::DynamicSectionLink;
use crate::material::CloudMaterial;
use crate::object_override::DynamicObjectOverrides;

/// Tracks the active perspective camera snapshot for material and sky updates.
#[derive(Resource, Debug, Clone)]
pub(crate) struct CameraTracking {
    /// Most recent camera position, basis, aspect and vertical field.
    pub snapshot: CameraSnapshot,

    /// Whether the snapshot changed since the previous update pass.
    pub changed: bool,
}

impl Default for CameraTracking {
    fn default() -> Self {
        Self {
            snapshot: CameraSnapshot {
                position: Vec3::ZERO,
                forward: Vec3::NEG_Z,
                right: Vec3::X,
                up: Vec3::Y,
                aspect: 1.0,
                tan_half_fov_y: 0.75,
            },
            changed: false,
        }
    }
}

/// Handles to all spawned cloud layer materials for scroll updates.
#[derive(Resource, Debug, Default)]
pub(crate) struct CloudMaterialHandles {
    /// Cloud material handles in layer task order.
    pub handles: Vec<Handle<CloudMaterial>>,
}

/// Marker for the single sky dome entity following camera translation.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct SkyDomeTarget;

/// Marker for camera-relative first-person hand and weapon mesh batches.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ViewModelTarget;

/// Selectable first-person hand and weapon variant entity toggled by gameplay.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ViewModelWeapon {
    /// Authored weapon id displayed by this variant.
    pub weapon_id: i32,

    /// Whether gameplay currently selects this weapon variant.
    pub active: bool,
}

/// Selectable model variant entity toggled by gameplay object state.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct PresentationVariant {
    /// Raw task index owning the presentation object.
    pub raw_task_index: usize,

    /// Authored model stem displayed by this variant.
    pub model_name: String,

    /// Whether gameplay currently selects this model variant.
    pub active: bool,
}

/// Render-local bounding sphere used to cull one model placement root.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ObjectCullBound {
    /// Bounding-sphere centre in render-local metres.
    pub(crate) center: Vec3,

    /// Bounding-sphere radius in metres.
    pub(crate) radius: f32,
}

/// Minimum projected bounding-sphere radius as a fraction of half the view height.
const MIN_OBJECT_SCREEN_RADIUS_FRACTION: f32 = 0.025;

/// Culls model placement roots outside the frustum or below the minimum screen size.
pub(crate) fn cull_model_objects(
    tracking: Res<CameraTracking>,
    hidden: Res<DynamicObjectOverrides>,
    mut objects: Query<(
        &ObjectCullBound,
        Option<&PresentationVariant>,
        Option<&DynamicSectionLink>,
        &mut Visibility,
    )>,
) {
    let _span = tracing::trace_span!("render_cull_objects").entered();
    let camera = &tracking.snapshot;

    for (bound, variant, section, mut visibility) in &mut objects {
        let selected = variant.is_none_or(|variant| {
            variant.active && !hidden.hidden_tasks().contains(&variant.raw_task_index)
        }) && section
            .is_none_or(|section| !hidden.hidden_tasks().contains(&section.raw_task_index));
        let target = if selected && object_is_visible(bound, camera) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        if *visibility != target {
            *visibility = target;
        }
    }
}

/// Reports whether one placement bounding sphere survives object culling.
pub(crate) fn object_is_visible(bound: &ObjectCullBound, camera: &CameraSnapshot) -> bool {
    let offset = bound.center - camera.position;
    let depth = offset.dot(camera.forward);

    if depth + bound.radius <= 0.0 {
        return false;
    }

    let tan_half_fov_y = camera.tan_half_fov_y.max(0.001);
    let tan_half_fov_x = tan_half_fov_y * camera.aspect.max(0.01);
    let depth = depth.max(0.0);

    if offset.dot(camera.right).abs() - bound.radius > depth * tan_half_fov_x {
        return false;
    }

    if offset.dot(camera.up).abs() - bound.radius > depth * tan_half_fov_y {
        return false;
    }

    let distance = offset.length();

    if distance <= bound.radius {
        return true;
    }

    bound.radius / (distance * tan_half_fov_y) >= MIN_OBJECT_SCREEN_RADIUS_FRACTION
}

/// Refreshes camera snapshot values from the active perspective camera.
pub(crate) fn update_camera_tracking(
    mut tracking: ResMut<CameraTracking>,
    cameras: Query<(&GlobalTransform, &Projection), With<Camera3d>>,
) {
    let _span = tracing::trace_span!("render_camera_tracking").entered();
    let snapshot = cameras
        .iter()
        .find_map(|(transform, projection)| CameraSnapshot::from_camera(transform, projection));

    let Some(snapshot) = snapshot else {
        tracking.changed = false;

        return;
    };

    if tracking.snapshot == snapshot {
        tracking.changed = false;

        return;
    }

    tracking.snapshot = snapshot;
    tracking.changed = true;
}

/// Copies the active root camera transform onto camera-relative view-model batches
/// before transform propagation so the view model moves in the same frame.
pub(crate) fn update_view_model_transform(
    cameras: Query<&Transform, (With<Camera3d>, bevy::prelude::Without<ViewModelTarget>)>,
    mut models: Query<&mut Transform, (With<ViewModelTarget>, bevy::prelude::Without<Camera3d>)>,
) {
    let _span = tracing::trace_span!("render_view_model_transform").entered();
    let Some(camera) = cameras.iter().next() else {
        return;
    };

    for mut model in &mut models {
        *model = *camera;
    }
}

/// Moves the sky dome to the camera translation each time the camera moves.
pub(crate) fn update_sky_dome(
    tracking: Res<CameraTracking>,
    mut domes: Query<&mut Transform, With<SkyDomeTarget>>,
) {
    let _span = tracing::trace_span!("render_sky_dome").entered();

    if !tracking.changed {
        return;
    }

    for mut transform in &mut domes {
        transform.translation = tracking.snapshot.position;
        transform.rotation = Quat::IDENTITY;
    }
}

/// Advances cloud scroll offsets and refreshes cloud camera uniforms.
pub(crate) fn update_clouds(
    tracking: Res<CameraTracking>,
    time: Res<Time>,
    handles: Res<CloudMaterialHandles>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let _span = tracing::trace_span!("render_clouds").entered();
    let delta_secs = time.delta_secs();

    for handle in &handles.handles {
        let Some(material) = materials.get(handle) else {
            continue;
        };
        let update_camera = tracking.changed;
        let update_scroll = delta_secs.is_finite() && delta_secs > 0.0 && material.scrolls();

        if !update_camera && !update_scroll {
            continue;
        }

        if let Some(mut material) = materials.get_mut(handle) {
            if update_camera {
                let camera = tracking.snapshot;

                material.set_camera(
                    camera.forward,
                    camera.right,
                    camera.up,
                    camera.aspect,
                    camera.tan_half_fov_y,
                );
            }

            if update_scroll {
                material.advance_scroll(delta_secs);
            }
        }
    }
}
