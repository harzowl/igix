//! Baseline camera projection, spawn pose and camera snapshot math.

use bevy::math::{Mat3, Quat, Vec3};
use bevy::prelude::{GlobalTransform, PerspectiveProjection, Projection, Transform};
use igix_core::RenderPosition;
use igix_world::{PlayerSpawn, SceneRotation, SceneTransform};

/// Reads camera position, basis, aspect and vertical half-angle tangent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CameraSnapshot {
    /// Render-local camera translation in metres.
    pub position: Vec3,

    /// Unit forward vector aligned with the camera view direction.
    pub forward: Vec3,

    /// Unit right vector in the camera image plane.
    pub right: Vec3,

    /// Unit up vector in the camera image plane.
    pub up: Vec3,

    /// Viewport width divided by height.
    pub aspect: f32,

    /// Tangent of half the vertical field of view.
    pub tan_half_fov_y: f32,
}

impl CameraSnapshot {
    /// Builds a snapshot from a camera transform and initialized aspect ratio.
    pub(crate) fn from_transform(transform: &Transform, aspect: f32) -> Self {
        Self::from_basis(
            transform.translation,
            transform.rotation,
            aspect,
            baseline_tan_half_fov_y(),
        )
    }

    /// Builds a snapshot from a live camera transform and perspective projection.
    pub(crate) fn from_camera(
        transform: &GlobalTransform,
        projection: &Projection,
    ) -> Option<Self> {
        let Projection::Perspective(perspective) = projection else {
            return None;
        };

        Some(Self::from_basis(
            transform.translation(),
            transform.rotation(),
            perspective.aspect_ratio,
            (perspective.fov * 0.5).tan(),
        ))
    }

    /// Derives camera basis vectors and projection fields from pose values.
    fn from_basis(position: Vec3, rotation: Quat, aspect: f32, tan_half_fov_y: f32) -> Self {
        Self {
            position,
            forward: (rotation * Vec3::NEG_Z).normalize_or_zero(),
            right: (rotation * Vec3::X).normalize_or_zero(),
            up: (rotation * Vec3::Y).normalize_or_zero(),
            aspect: aspect.max(0.01),
            tan_half_fov_y,
        }
    }
}

/// Returns the vertical field of view derived from the retail 90-degree 4:3 field.
///
/// The modern viewer keeps this vertical field fixed so wider windows expand
/// horizontal visibility instead of stretching the 4:3 image.
#[must_use]
pub fn baseline_fov_y_radians() -> f32 {
    2.0 * 0.75_f32.atan()
}

/// Returns the tangent of half the baseline vertical field of view.
pub(crate) fn baseline_tan_half_fov_y() -> f32 {
    (baseline_fov_y_radians() * 0.5).tan()
}

/// Baseline perspective projection matching the 73.74-degree vertical field.
#[must_use]
pub fn baseline_projection() -> Projection {
    Projection::Perspective(PerspectiveProjection {
        fov: baseline_fov_y_radians(),
        aspect_ratio: 1.0,
        near: 0.1,
        far: 1_000_000.0,
        ..Default::default()
    })
}

/// Converts a render-local position and yaw/pitch pose into a Bevy transform.
///
/// Yaw zero looks along engine +Z, matching the recovered camera basis with
/// `forward = (sin yaw * cos pitch, sin pitch, cos yaw * cos pitch)`.
#[must_use]
pub fn camera_transform(position: RenderPosition, yaw: f32, pitch: f32) -> Transform {
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    let forward = Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch);
    let right = Vec3::new(-cos_yaw, 0.0, sin_yaw);
    let up = Vec3::new(-sin_pitch * sin_yaw, cos_pitch, -sin_pitch * cos_yaw);
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, -forward));

    Transform::from_translation(Vec3::new(position.x, position.y, position.z))
        .with_rotation(rotation)
}

/// Returns the camera transform for the anchored mission spawn pose.
#[must_use]
pub fn spawn_camera_transform(spawn: &PlayerSpawn) -> Transform {
    camera_transform(spawn.render_position, spawn.camera_yaw, spawn.camera_pitch)
}

/// Converts one scene placement transform into a Bevy transform.
#[must_use]
pub(crate) fn placement_transform(transform: &SceneTransform) -> Transform {
    let translation = transform.translation;

    Transform::from_translation(Vec3::new(translation.x, translation.y, translation.z))
        .with_rotation(scene_rotation(transform.rotation))
}

/// Converts a world quaternion into Bevy's quaternion type.
pub(crate) fn scene_rotation(rotation: SceneRotation) -> Quat {
    Quat::from_xyzw(rotation.x, rotation.y, rotation.z, rotation.w)
}
