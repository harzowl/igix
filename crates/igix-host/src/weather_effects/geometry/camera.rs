//! Viewport weather camera basis and frustum helpers.

use bevy::math::Vec3;
use bevy::prelude::{Projection, Transform};

/// Deterministic camera basis for viewport weather.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeatherCamera {
    /// Shared camera position, basis and projection snapshot.
    pub(crate) snapshot: igix_render::CameraSnapshot,
}

impl WeatherCamera {
    /// Builds one weather camera basis from a Bevy transform and perspective projection.
    ///
    /// Weather projection fails closed when the active camera has no perspective
    /// projection instead of substituting a synthetic field of view.
    #[must_use]
    pub(crate) fn from_view(
        transform: &Transform,
        projection: Option<&Projection>,
    ) -> Option<Self> {
        let rotation = transform.rotation;
        let shape = projection_shape(projection?)?;

        Some(Self {
            snapshot: igix_render::CameraSnapshot {
                position: transform.translation,
                forward: rotation * Vec3::NEG_Z,
                right: rotation * Vec3::X,
                up: rotation * Vec3::Y,
                aspect: shape.aspect,
                tan_half_fov_y: shape.tan_half_fov_y,
            },
        })
    }

    /// Builds one weather camera basis with an explicit test perspective projection.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn from_transform(transform: &Transform) -> Self {
        let projection = Projection::Perspective(bevy::camera::PerspectiveProjection {
            fov: std::f32::consts::FRAC_PI_2,
            aspect_ratio: 1.0,
            ..Default::default()
        });

        Self::from_view(transform, Some(&projection)).expect("test perspective projection")
    }

    /// Reports whether one axis-aligned box intersects the vertical perspective frustum.
    #[must_use]
    pub(crate) fn volume_visible(&self, center: Vec3, half_extents: Vec3) -> bool {
        let relative = center - self.snapshot.position;
        let tan_width = self.snapshot.tan_half_fov_y * self.snapshot.aspect;
        let planes = [
            -self.snapshot.forward,
            self.snapshot.right - self.snapshot.forward * tan_width,
            -self.snapshot.right - self.snapshot.forward * tan_width,
            self.snapshot.up - self.snapshot.forward * self.snapshot.tan_half_fov_y,
            -self.snapshot.up - self.snapshot.forward * self.snapshot.tan_half_fov_y,
        ];

        for normal in planes {
            let distance = relative.dot(normal);
            let radius = half_extents.x * normal.x.abs()
                + half_extents.y * normal.y.abs()
                + half_extents.z * normal.z.abs();

            if distance - radius > 0.0 {
                return false;
            }
        }

        true
    }

    /// Reports whether one world point lies inside the vertical perspective frustum.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn point_visible(&self, point: Vec3) -> bool {
        let relative = point - self.snapshot.position;
        let forward = relative.dot(self.snapshot.forward);

        if forward <= f32::EPSILON {
            return false;
        }

        let half_height = forward * self.snapshot.tan_half_fov_y;
        let half_width = half_height * self.snapshot.aspect;

        relative.dot(self.snapshot.right).abs() <= half_width
            && relative.dot(self.snapshot.up).abs() <= half_height
    }

    /// Maps one camera-local metre offset to world space.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn world_point(&self, depth: f32, lateral: f32, vertical: f32) -> Vec3 {
        self.snapshot.position
            + self.snapshot.forward * depth
            + self.snapshot.right * lateral
            + self.snapshot.up * vertical
    }
}

/// Viewport aspect ratio and half vertical field tangent used for weather culling.
struct ProjectionShape {
    /// Horizontal viewport aspect ratio clamped to at least 0.01.
    aspect: f32,

    /// Tangent of half the vertical perspective field of view, clamped positive.
    tan_half_fov_y: f32,
}

/// Resolves viewport aspect and half vertical field tangent from one perspective projection.
fn projection_shape(projection: &Projection) -> Option<ProjectionShape> {
    let Projection::Perspective(perspective) = projection else {
        return None;
    };

    if !perspective.aspect_ratio.is_finite() || !perspective.fov.is_finite() {
        return None;
    }

    let aspect = perspective.aspect_ratio.max(0.01);
    let tan_half_fov_y = (perspective.fov * 0.5).tan();

    if !tan_half_fov_y.is_finite() || tan_half_fov_y <= 0.01 {
        return None;
    }

    Some(ProjectionShape {
        aspect,
        tan_half_fov_y,
    })
}
