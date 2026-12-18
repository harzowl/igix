//! Per-frame camera tracking and sky, cloud and terrain uniform updates.

use bevy::prelude::{
    Assets, Camera3d, Component, GlobalTransform, Handle, Projection, Quat, Query, Res, ResMut,
    Resource, Time, Transform, Vec3, With,
};

use crate::camera::CameraSnapshot;
use crate::material::{
    CloudMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainFogMaterial,
};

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

/// Updates camera basis values in shared terrain surface materials.
pub(crate) fn update_terrain_camera(
    tracking: Res<CameraTracking>,
    mut base_materials: ResMut<Assets<TerrainBaseMaterial>>,
    mut additive_materials: ResMut<Assets<TerrainAdditiveMaterial>>,
    mut fog_materials: ResMut<Assets<TerrainFogMaterial>>,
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

    for (_, material) in fog_materials.iter_mut() {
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
