//! Render-local transform math, direction types and axis-aligned bounds.

mod basis;

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

/// Engine-space direction such as a normalized vertex normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneNormal {
    /// Normal component along engine X.
    pub x: f32,

    /// Normal component along engine Y (up).
    pub y: f32,

    /// Normal component along engine Z.
    pub z: f32,
}

impl SceneNormal {
    /// Normalizes a direction vector, returning upward for a zero vector.
    #[must_use]
    pub fn normalized(self) -> Self {
        let (x, y, z) = normalize_vector(self.x, self.y, self.z, (0.0, 1.0, 0.0));

        Self { x, y, z }
    }
}

/// Engine-space direction used by directional lighting and fog rays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneDirection {
    /// Direction component along engine X.
    pub x: f32,

    /// Direction component along engine Y (up).
    pub y: f32,

    /// Direction component along engine Z.
    pub z: f32,
}

impl SceneDirection {
    /// Creates a horizontal direction with zero vertical component.
    pub const fn horizontal(x: f32, z: f32) -> Self {
        Self { x, y: 0.0, z }
    }

    /// Normalizes the vector while preserving an upward fallback for zero input.
    #[must_use]
    pub fn normalized(self) -> Self {
        let components = normalize_vector(self.x, self.y, self.z, (0.0, 0.0, 1.0));

        Self {
            x: components.0,
            y: components.1,
            z: components.2,
        }
    }
}

/// Normalizes a three-component vector, substituting one fallback for zero length.
fn normalize_vector(x: f32, y: f32, z: f32, fallback: (f32, f32, f32)) -> (f32, f32, f32) {
    let length_squared = x * x + y * y + z * z;

    if length_squared <= f32::EPSILON {
        return fallback;
    }

    let inverse = length_squared.sqrt().recip();

    (x * inverse, y * inverse, z * inverse)
}

/// Unit quaternion rotation in render-local engine space.
///
/// Quaternions are stored as `(x, y, z, w)` and composed with standard
/// Hamilton multiplication so renderers can convert them to their own matrix
/// representation without relying on Euler ordering at draw time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneRotation {
    /// X component of the quaternion vector part.
    pub x: f32,

    /// Y component of the quaternion vector part.
    pub y: f32,

    /// Z component of the quaternion vector part.
    pub z: f32,

    /// Scalar component of the quaternion.
    pub w: f32,
}

impl SceneRotation {
    /// Creates the identity rotation used for unrotated placements.
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        }
    }

    /// Converts raw z-up Euler angles into an engine Y-up rotation.
    ///
    /// The mapping follows the raw-to-engine axis conjugation of the terrain
    /// and rendering decisions: raw X maps to engine X, raw Y to engine -Z and
    /// raw Z to engine +Y, with raw rotation matrix `Rz * Ry * Rx` applying
    /// raw X first, then Y, then Z. Exact sign and angle-order confirmation
    /// stays provisional until playtest.
    #[must_use]
    pub(crate) fn from_raw_angles(angles: OrientationAngles) -> Self {
        let about_x = axis_angle_x(angles.first);
        let about_y = axis_angle_y(angles.third);
        let about_z = axis_angle_z(-angles.second);

        multiply(multiply(about_y, about_z), about_x).normalized()
    }

    /// Combines a world rotation with a local child rotation.
    #[must_use]
    pub(crate) fn combined(self, local: Self) -> Self {
        multiply(self, local).normalized()
    }

    /// Builds a quaternion from a row-major orthonormal rotation matrix.
    fn from_engine_matrix(matrix: [f32; 9]) -> Self {
        let trace = matrix[0] + matrix[4] + matrix[8];

        if trace > 0.0 {
            let scale = (trace + 1.0).sqrt() * 2.0;

            return Self {
                x: (matrix[7] - matrix[5]) / scale,
                y: (matrix[2] - matrix[6]) / scale,
                z: (matrix[3] - matrix[1]) / scale,
                w: 0.25 * scale,
            }
            .normalized();
        }

        Self::from_engine_matrix_unstable(matrix)
    }

    /// Handles rotation matrices whose trace is non-positive.
    fn from_engine_matrix_unstable(matrix: [f32; 9]) -> Self {
        if matrix[0] >= matrix[4] && matrix[0] >= matrix[8] {
            let scale = (1.0 + matrix[0] - matrix[4] - matrix[8]).sqrt() * 2.0;

            return Self {
                x: 0.25 * scale,
                y: (matrix[1] + matrix[3]) / scale,
                z: (matrix[2] + matrix[6]) / scale,
                w: (matrix[7] - matrix[5]) / scale,
            }
            .normalized();
        }

        if matrix[4] >= matrix[8] {
            let scale = (1.0 + matrix[4] - matrix[0] - matrix[8]).sqrt() * 2.0;

            return Self {
                x: (matrix[1] + matrix[3]) / scale,
                y: 0.25 * scale,
                z: (matrix[5] + matrix[7]) / scale,
                w: (matrix[2] - matrix[6]) / scale,
            }
            .normalized();
        }

        let scale = (1.0 + matrix[8] - matrix[0] - matrix[4]).sqrt() * 2.0;

        Self {
            x: (matrix[2] + matrix[6]) / scale,
            y: (matrix[5] + matrix[7]) / scale,
            z: 0.25 * scale,
            w: (matrix[3] - matrix[1]) / scale,
        }
        .normalized()
    }

    /// Rotates a render-local position vector about the world origin.
    #[must_use]
    pub fn rotate_position(self, point: RenderPosition) -> RenderPosition {
        let qx = self.x;
        let qy = self.y;
        let qz = self.z;
        let qw = self.w;
        let tx = 2.0 * (qy * point.z - qz * point.y);
        let ty = 2.0 * (qz * point.x - qx * point.z);
        let tz = 2.0 * (qx * point.y - qy * point.x);

        RenderPosition {
            x: point.x + qw * tx + (qy * tz - qz * ty),
            y: point.y + qw * ty + (qz * tx - qx * tz),
            z: point.z + qw * tz + (qx * ty - qy * tx),
        }
    }

    /// Rotates an engine-space direction without translating it.
    #[must_use]
    pub fn rotate_direction(self, direction: SceneDirection) -> SceneDirection {
        let rotated = self.rotate_position(RenderPosition {
            x: direction.x,
            y: direction.y,
            z: direction.z,
        });

        SceneDirection {
            x: rotated.x,
            y: rotated.y,
            z: rotated.z,
        }
    }

    /// Normalizes the quaternion after composition.
    fn normalized(self) -> Self {
        let length = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();

        if length <= f32::EPSILON {
            return Self::identity();
        }

        let inverse = length.recip();

        Self {
            x: self.x * inverse,
            y: self.y * inverse,
            z: self.z * inverse,
            w: self.w * inverse,
        }
    }
}

/// Axis-aligned bounds in render-local metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisAlignedBounds {
    /// Minimum corner along each engine axis.
    pub min: RenderPosition,

    /// Maximum corner along each engine axis.
    pub max: RenderPosition,
}

impl AxisAlignedBounds {
    /// Computes bounds covering a slice of positions, or `None` when empty.
    #[must_use]
    pub fn from_positions(positions: &[RenderPosition]) -> Option<Self> {
        let first = *positions.first()?;
        let mut bounds = Self {
            min: first,
            max: first,
        };

        for position in &positions[1..] {
            bounds.include(*position);
        }

        Some(bounds)
    }

    /// Returns the bounding box centre used for culling and fog inputs.
    #[must_use]
    pub fn center(&self) -> RenderPosition {
        RenderPosition {
            x: (self.min.x + self.max.x) * 0.5,
            y: (self.min.y + self.max.y) * 0.5,
            z: (self.min.z + self.max.z) * 0.5,
        }
    }

    /// Returns the half-size along each axis for frustum rejection inputs.
    #[must_use]
    pub fn half_extents(&self) -> RenderPosition {
        RenderPosition {
            x: (self.max.x - self.min.x) * 0.5,
            y: (self.max.y - self.min.y) * 0.5,
            z: (self.max.z - self.min.z) * 0.5,
        }
    }

    /// Expands this box to include one position.
    fn include(&mut self, position: RenderPosition) {
        self.min.x = self.min.x.min(position.x);
        self.min.y = self.min.y.min(position.y);
        self.min.z = self.min.z.min(position.z);
        self.max.x = self.max.x.max(position.x);
        self.max.y = self.max.y.max(position.y);
        self.max.z = self.max.z.max(position.z);
    }

    /// Transforms all eight corners by a rotation and translation.
    #[must_use]
    pub(crate) fn transformed(&self, rotation: SceneRotation, translation: RenderPosition) -> Self {
        let mut bounds = Self {
            min: RenderPosition {
                x: f32::INFINITY,
                y: f32::INFINITY,
                z: f32::INFINITY,
            },
            max: RenderPosition {
                x: f32::NEG_INFINITY,
                y: f32::NEG_INFINITY,
                z: f32::NEG_INFINITY,
            },
        };

        for corner in self.corners() {
            let point = rotation.rotate_position(corner);
            let translated = RenderPosition {
                x: point.x + translation.x,
                y: point.y + translation.y,
                z: point.z + translation.z,
            };

            bounds.include(translated);
        }

        bounds
    }

    /// Enumerates the eight box corners for exact rotation bounds.
    fn corners(&self) -> [RenderPosition; 8] {
        let xs = [self.min.x, self.max.x];
        let ys = [self.min.y, self.max.y];
        let zs = [self.min.z, self.max.z];
        let mut corners = [self.min; 8];
        let mut index = 0;

        for x in xs {
            for y in ys {
                for z in zs {
                    corners[index] = RenderPosition { x, y, z };
                    index += 1;
                }
            }
        }

        corners
    }
}

/// Rigid render-local placement transform applied to shared model meshes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneTransform {
    /// Render-local translation relative to the player spawn origin.
    pub translation: RenderPosition,

    /// Rotation applied to model-local coordinates before translation.
    pub rotation: SceneRotation,
}

impl SceneTransform {
    /// Creates a translation-only transform with identity rotation.
    #[must_use]
    pub const fn from_translation(translation: RenderPosition) -> Self {
        Self {
            translation,
            rotation: SceneRotation::identity(),
        }
    }

    /// Transforms a model-local point into render-local world space.
    #[must_use]
    pub fn transform_point(&self, point: RenderPosition) -> RenderPosition {
        let rotated = self.rotation.rotate_position(point);

        RenderPosition {
            x: rotated.x + self.translation.x,
            y: rotated.y + self.translation.y,
            z: rotated.z + self.translation.z,
        }
    }

    /// Transforms model-local bounds into an enclosing render-local box.
    #[must_use]
    pub(crate) fn transform_bounds(&self, bounds: &AxisAlignedBounds) -> AxisAlignedBounds {
        bounds.transformed(self.rotation, self.translation)
    }

    /// Appends one child transform expressed in this transform's local space.
    #[must_use]
    pub(crate) fn compose(&self, translation: RenderPosition, rotation: SceneRotation) -> Self {
        Self {
            translation: self.transform_point(translation),
            rotation: self.rotation.combined(rotation),
        }
    }
}

/// Converts one raw f32 task position into f64 raw coordinates.
pub(crate) fn raw_position(x: f32, y: f32, z: f32) -> RawPosition {
    RawPosition {
        x: f64::from(x),
        y: f64::from(y),
        z: f64::from(z),
    }
}

/// Rebases an engine position relative to the spawn origin anchor.
pub(crate) fn rebase_engine(position: EnginePosition, origin: EnginePosition) -> RenderPosition {
    position.rebase(origin)
}

/// Converts raw position minus a raw origin directly into render-local f32.
pub(crate) fn raw_to_local(position: RawPosition, origin: RawPosition) -> RenderPosition {
    let delta = RawPosition {
        x: position.x - origin.x,
        y: position.y - origin.y,
        z: position.z - origin.z,
    };

    delta.to_engine().rebase(EnginePosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    })
}

/// Normal marker recorded for provisional assembly assumptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionalMarker {
    /// Stable capability or behavior identifier.
    pub capability: &'static str,

    /// Short explanation of the unconfirmed assumption.
    pub note: &'static str,
}

/// Builds a unit quaternion rotating around the engine X axis.
fn axis_angle_x(angle: f32) -> SceneRotation {
    let (sin_half, cos_half) = (angle * 0.5).sin_cos();

    SceneRotation {
        x: sin_half,
        y: 0.0,
        z: 0.0,
        w: cos_half,
    }
}

/// Builds a unit quaternion rotating around the engine Y axis.
fn axis_angle_y(angle: f32) -> SceneRotation {
    let (sin_half, cos_half) = (angle * 0.5).sin_cos();

    SceneRotation {
        x: 0.0,
        y: sin_half,
        z: 0.0,
        w: cos_half,
    }
}

/// Builds a unit quaternion rotating around the engine Z axis.
fn axis_angle_z(angle: f32) -> SceneRotation {
    let (sin_half, cos_half) = (angle * 0.5).sin_cos();

    SceneRotation {
        x: 0.0,
        y: 0.0,
        z: sin_half,
        w: cos_half,
    }
}

/// Multiplies two quaternions using Hamilton product order.
fn multiply(left: SceneRotation, right: SceneRotation) -> SceneRotation {
    SceneRotation {
        x: left.w * right.x + left.x * right.w + left.y * right.z - left.z * right.y,
        y: left.w * right.y - left.x * right.z + left.y * right.w + left.z * right.x,
        z: left.w * right.z + left.x * right.y - left.y * right.x + left.z * right.w,
        w: left.w * right.w - left.x * right.x - left.y * right.y - left.z * right.z,
    }
}
