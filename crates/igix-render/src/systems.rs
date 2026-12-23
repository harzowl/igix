//! Per-frame camera tracking and sky, cloud and terrain uniform updates.

use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::prelude::{
    Assets, Camera3d, Component, GlobalTransform, Handle, Projection, Quat, Query, Res, ResMut,
    Resource, Time, Transform, Vec3, Visibility, With, Without,
};

use igix_world::{DetailMeshCategory, LodScene};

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

/// Camera-local first-person hand and weapon translation applied each frame.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewModelOffset {
    /// Lateral right-positive offset in metres.
    pub lateral: f32,

    /// Vertical up-positive offset in metres.
    pub vertical: f32,
}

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

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub attachment_path: Vec<usize>,

    /// Authored model stem displayed by this variant.
    pub model_name: String,

    /// Whether gameplay currently selects this model variant.
    pub active: bool,
}

/// Mission LOD selection inputs shared by spawned LOD variant entities.
#[derive(Resource, Debug, Clone, Default)]
pub(crate) struct LodRuntime {
    /// Mission LOD scales, explicit thresholds and resolved chains.
    pub scene: LodScene,
}

/// One spawned batch entity belonging to a selectable static LOD level.
#[derive(Component, Debug, Clone)]
pub(crate) struct LodVariant {
    /// Raw mission task index owning the placement.
    pub raw_task_index: usize,

    /// Model stem selecting the LOD registry entry.
    pub model_name: String,

    /// Mesh family selecting the global LOD scale category.
    pub category: DetailMeshCategory,

    /// Zero-based LOD level represented by this entity.
    pub level_index: usize,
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

/// ECS query data for model placement roots and their culling components.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct ModelCullQuery {
    /// Render-local bounding sphere tested against the active camera.
    bound: &'static ObjectCullBound,

    /// Optional presentation variant selecting model visibility.
    variant: Option<&'static PresentationVariant>,

    /// Optional dynamic section link carrying raw task visibility state.
    section: Option<&'static DynamicSectionLink>,

    /// Optional static model LOD variant selection.
    lod_variant: Option<&'static LodVariant>,

    /// Entity visibility updated from culling and hidden task overrides.
    visibility: &'static mut Visibility,
}

/// Culls model placement roots outside the frustum or below the minimum screen size.
pub(crate) fn cull_model_objects(
    tracking: Res<CameraTracking>,
    hidden: Res<DynamicObjectOverrides>,
    lod_runtime: Option<Res<LodRuntime>>,
    mut objects: Query<ModelCullQuery>,
) {
    let _span = tracing::trace_span!("render_cull_objects").entered();
    let camera = &tracking.snapshot;

    for mut object in &mut objects {
        let selected = object.variant.is_none_or(|variant| {
            variant.active && !hidden.hidden_tasks().contains(&variant.raw_task_index)
        }) && object.section.is_none_or(|section| {
            !hidden
                .hidden_tasks()
                .contains(&section.position.raw_task_index)
        }) && lod_variant_visible(
            object.lod_variant,
            lod_runtime.as_deref(),
            hidden.hidden_tasks(),
            &object.bound,
            camera,
        );
        let target = if selected && object.bound.is_visible(camera) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        if *object.visibility != target {
            *object.visibility = target;
        }
    }
}

/// Reports whether one static LOD batch entity matches the selected level.
fn lod_variant_visible(
    variant: Option<&LodVariant>,
    runtime: Option<&LodRuntime>,
    hidden_tasks: &[usize],
    bound: &ObjectCullBound,
    camera: &CameraSnapshot,
) -> bool {
    let Some(variant) = variant else {
        return true;
    };

    if hidden_tasks.contains(&variant.raw_task_index) {
        return false;
    }

    let Some(runtime) = runtime else {
        return true;
    };
    let depth = (bound.center - camera.position).dot(camera.forward);
    let projection = (camera.tan_half_fov_y * camera.aspect).max(0.001);
    let selected = runtime.scene.select_level(
        &variant.model_name,
        variant.category,
        depth,
        bound.radius,
        projection,
    );

    selected == Some(variant.level_index)
}

impl ObjectCullBound {
    /// Reports whether this placement bounding sphere survives object culling.
    pub(crate) fn is_visible(&self, camera: &CameraSnapshot) -> bool {
        let offset = self.center - camera.position;
        let depth = offset.dot(camera.forward);

        if depth + self.radius <= 0.0 {
            return false;
        }

        let tan_half_fov_y = camera.tan_half_fov_y.max(0.001);
        let tan_half_fov_x = tan_half_fov_y * camera.aspect.max(0.01);
        let depth = depth.max(0.0);

        if offset.dot(camera.right).abs() - self.radius > depth * tan_half_fov_x {
            return false;
        }

        if offset.dot(camera.up).abs() - self.radius > depth * tan_half_fov_y {
            return false;
        }

        let distance = offset.length();

        if distance <= self.radius {
            return true;
        }

        self.radius / (distance * tan_half_fov_y) >= MIN_OBJECT_SCREEN_RADIUS_FRACTION
    }
}

/// ECS query data for the active camera transform and projection pair.
#[derive(QueryData)]
pub(crate) struct CameraProjectionQuery {
    /// Camera transform providing world position and rotation basis.
    transform: &'static GlobalTransform,

    /// Camera projection checked for perspective parameters.
    projection: &'static Projection,
}

/// Refreshes camera snapshot values from the active perspective camera.
pub(crate) fn update_camera_tracking(
    mut tracking: ResMut<CameraTracking>,
    cameras: Query<CameraProjectionQuery, With<Camera3d>>,
) {
    let _span = tracing::trace_span!("render_camera_tracking").entered();
    let snapshot = cameras
        .iter()
        .find_map(|camera| CameraSnapshot::from_camera(camera.transform, camera.projection));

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

/// Selects active render cameras while excluding view-model entities.
#[derive(QueryFilter)]
pub(crate) struct RenderCameraFilter {
    /// Requires the active Bevy 3D camera marker.
    camera: With<Camera3d>,

    /// Excludes camera-relative view-model entities.
    view_model: Without<ViewModelTarget>,
}

/// Selects view-model entities while excluding active render cameras.
#[derive(QueryFilter)]
pub(crate) struct ViewModelFilter {
    /// Requires the view-model marker component.
    view_model: With<ViewModelTarget>,

    /// Excludes active Bevy 3D cameras.
    camera: Without<Camera3d>,
}

/// Copies the active root camera transform onto camera-relative view-model batches
/// before transform propagation so the view model moves in the same frame.
pub(crate) fn update_view_model_transform(
    cameras: Query<&Transform, RenderCameraFilter>,
    offset: Option<Res<ViewModelOffset>>,
    mut models: Query<&mut Transform, ViewModelFilter>,
) {
    let _span = tracing::trace_span!("render_view_model_transform").entered();
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let local_offset = offset.map_or(Vec3::ZERO, |offset| {
        Vec3::new(offset.lateral, offset.vertical, 0.0)
    });
    let translation = camera.translation + camera.rotation * local_offset;

    for mut model in &mut models {
        model.translation = translation;
        model.rotation = camera.rotation;
        model.scale = camera.scale;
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
