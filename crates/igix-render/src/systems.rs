//! Per-frame camera tracking, fog updates and sky/cloud updates.

use bevy::prelude::{
    Assets, Camera3d, Component, GlobalTransform, Handle, Projection, Quat, Query, Res, ResMut,
    Resource, Time, Transform, Vec3, With,
};

use crate::camera::CameraSnapshot;
use crate::fog::{FogRange, object_fog_range};
use crate::material::{CloudMaterial, ModelMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial};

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

/// Per-placement fog inputs and the unique material handles they drive.
#[derive(Component, Debug, Clone)]
pub(crate) struct ObjectFog {
    /// Placement bounds centre in render-local metres.
    pub center: Vec3,

    /// Placement bounding radius in metres.
    pub radius: f32,

    /// Object category fog density from the world scene.
    pub density: f32,

    /// Fog range last uploaded to the material assets.
    pub last_range: FogRange,

    /// Unique placement material handles sharing this fog range.
    pub materials: Vec<Handle<ModelMaterial>>,
}

/// Marker for the single sky dome entity following camera translation.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct SkyDomeTarget;

/// Refreshes camera snapshot values from the active perspective camera.
pub(crate) fn update_camera_tracking(
    mut tracking: ResMut<CameraTracking>,
    cameras: Query<(&GlobalTransform, &Projection), With<Camera3d>>,
) {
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

/// Recomputes per-placement linear fog ranges when the camera moved.
pub(crate) fn update_object_fog(
    tracking: Res<CameraTracking>,
    mut fogs: Query<&mut ObjectFog>,
    mut materials: ResMut<Assets<ModelMaterial>>,
) {
    if !tracking.changed {
        return;
    }

    let camera = tracking.snapshot;

    for mut fog in &mut fogs {
        let range = object_fog_range(
            camera.position,
            camera.forward,
            fog.center,
            fog.radius,
            fog.density,
        );

        if range == fog.last_range {
            continue;
        }

        fog.last_range = range;

        let target = fog_uniform(range);

        for handle in &fog.materials {
            update_model_fog(&mut materials, handle, target);
        }
    }
}

/// Updates one model material fog uniform only when its value differs.
fn update_model_fog(
    materials: &mut Assets<ModelMaterial>,
    handle: &Handle<ModelMaterial>,
    target: bevy::math::Vec4,
) {
    if materials
        .get(handle)
        .is_some_and(|material| material.fog_range() == target)
    {
        return;
    }

    if let Some(mut material) = materials.get_mut(handle) {
        material.set_fog_range(target);
    }
}

/// Packs a fog range into the model shader uniform vector.
fn fog_uniform(range: FogRange) -> bevy::math::Vec4 {
    bevy::math::Vec4::new(
        range.start,
        range.end,
        if range.enabled { 1.0 } else { 0.0 },
        0.0,
    )
}

/// Updates camera basis values in shared terrain surface materials.
pub(crate) fn update_terrain_camera(
    tracking: Res<CameraTracking>,
    mut base_materials: ResMut<Assets<TerrainBaseMaterial>>,
    mut additive_materials: ResMut<Assets<TerrainAdditiveMaterial>>,
) {
    if !tracking.changed {
        return;
    }

    let camera = tracking.snapshot;

    for (_, material) in base_materials.iter_mut() {
        material.set_camera(camera.position, camera.forward);
    }

    for (_, material) in additive_materials.iter_mut() {
        material.set_camera(camera.position, camera.forward);
    }
}

/// Moves the sky dome to the camera translation each time the camera moves.
pub(crate) fn update_sky_dome(
    tracking: Res<CameraTracking>,
    mut domes: Query<&mut Transform, With<SkyDomeTarget>>,
) {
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
