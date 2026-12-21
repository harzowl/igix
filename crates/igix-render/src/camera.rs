//! Baseline camera projection, spawn pose and camera snapshot math.

use bevy::math::{Mat3, Quat, Vec3};
use bevy::prelude::{GlobalTransform, PerspectiveProjection, Projection, Transform};
use igix_core::RenderPosition;
use igix_world::{PlayerSpawn, SceneDirection};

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

/// Approximate forward and up camera axes used to construct a Bevy transform.
///
/// The axes need not be unit length or exactly orthogonal; the transform builder
/// normalizes forward, projects up perpendicular to it and falls back when either
/// axis is degenerate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraBasis {
    /// Requested camera view direction in render-local space.
    ///
    /// Zero length falls back to engine +Z, matching the yaw-zero convention.
    pub forward: SceneDirection,

    /// Up reference in render-local space projected perpendicular to forward.
    ///
    /// A reference collinear with forward falls back to an axis chosen from the
    /// forward direction.
    pub up: SceneDirection,
}

/// Render-local position adapter for constructing Bevy camera transforms.
pub trait RenderPositionExt {
    /// Converts this render-local position and yaw/pitch pose into a Bevy transform.
    ///
    /// Yaw zero looks along engine +Z, matching the recovered camera basis with
    /// `forward = (sin yaw * cos pitch, sin pitch, cos yaw * cos pitch)`.
    #[must_use]
    fn to_bevy_transform(self, yaw: f32, pitch: f32) -> Transform;

    /// Converts this render-local position and approximate forward/up pair into a Bevy transform.
    ///
    /// Degenerate forward and up references fall back to the same axes used by
    /// yaw/pitch camera construction.
    #[must_use]
    fn to_bevy_transform_with_basis(self, basis: CameraBasis) -> Transform;
}

impl RenderPositionExt for RenderPosition {
    fn to_bevy_transform(self, yaw: f32, pitch: f32) -> Transform {
        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        let (sin_pitch, cos_pitch) = pitch.sin_cos();
        let forward = Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch);
        let right = crate::vectors::vec3_horizontal(-cos_yaw, sin_yaw);
        let up = Vec3::new(-sin_pitch * sin_yaw, cos_pitch, -sin_pitch * cos_yaw);

        transform_from_camera_axes(self, right, up, forward)
    }

    fn to_bevy_transform_with_basis(self, basis: CameraBasis) -> Transform {
        let mut forward =
            Vec3::new(basis.forward.x, basis.forward.y, basis.forward.z).normalize_or_zero();

        if forward.length_squared() <= f32::EPSILON {
            forward = Vec3::Z;
        }

        let mut up = Vec3::new(basis.up.x, basis.up.y, basis.up.z);

        up = (up - forward * up.dot(forward)).normalize_or_zero();

        if up.length_squared() <= f32::EPSILON {
            let reference = if forward.y.abs() > 0.99 {
                Vec3::X
            } else {
                Vec3::Y
            };

            up = (reference - forward * reference.dot(forward)).normalize_or_zero();
        }

        let right = forward.cross(up);

        transform_from_camera_axes(self, right, up, forward)
    }
}

/// Player-spawn adapter for constructing the anchored camera transform.
pub trait PlayerSpawnCameraExt {
    /// Returns the camera transform for the mission spawn pose.
    #[must_use]
    fn camera_transform(&self) -> Transform;
}

impl PlayerSpawnCameraExt for PlayerSpawn {
    fn camera_transform(&self) -> Transform {
        self.render_position
            .to_bevy_transform(self.camera_yaw, self.camera_pitch)
    }
}

/// Builds one Bevy camera transform from position and orthonormal world axes.
fn transform_from_camera_axes(
    position: RenderPosition,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
) -> Transform {
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, -forward));

    Transform::from_translation(Vec3::new(position.x, position.y, position.z))
        .with_rotation(rotation)
}
