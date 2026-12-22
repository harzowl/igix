//! Raw-coordinate rigid-body dynamics matching the retail 30 Hz integrator.

use igix_core::RenderPosition;

use crate::geometry::{RawVector, RotationMatrix, SceneRotation};

/// Raw units stored in one metre of engine-space placement data.
pub(super) const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Box inertia denominator matching the retail solid-box formula.
const BOX_INERTIA_FACTOR: f32 = 1.0 / 12.0;

/// Multiplier applied to the inverse inertia after loading a vehicle model.
const INVERSE_INERTIA_SCALE: f32 = 1.01;

/// Retail raw speed threshold below which a body does not translate.
pub(super) const POSITION_SPEED_THRESHOLD: f32 = 40.96;

/// One raw-coordinate three-component value.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct RawVec3 {
    /// Component along raw X.
    pub x: f32,

    /// Component along raw Y.
    pub y: f32,

    /// Component along raw Z.
    pub z: f32,
}

impl RawVec3 {
    /// Zero displacement in raw model axes.
    pub(super) const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit positive raw X axis.
    pub(super) const X_AXIS: Self = Self {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit positive raw Y axis.
    pub(super) const Y_AXIS: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Unit positive raw Z axis.
    pub(super) const Z_AXIS: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };

    /// Builds a vector from three components.
    pub(super) const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Builds a vector with only its raw X component nonzero.
    pub(super) const fn along_x(x: f32) -> Self {
        Self::new(x, 0.0, 0.0)
    }

    /// Builds a vector with only its raw Y component nonzero.
    pub(super) const fn along_y(y: f32) -> Self {
        Self::new(0.0, y, 0.0)
    }

    /// Builds a vector with only its raw Z component nonzero.
    pub(super) const fn along_z(z: f32) -> Self {
        Self::new(0.0, 0.0, z)
    }

    /// Builds a vector in the raw XY plane with zero Z.
    pub(super) const fn in_xy(x: f32, y: f32) -> Self {
        Self::new(x, y, 0.0)
    }

    /// Builds a vector in the raw XZ plane with zero Y.
    #[cfg(test)]
    pub(super) const fn in_xz(x: f32, z: f32) -> Self {
        Self::new(x, 0.0, z)
    }

    /// Builds a vector in the raw YZ plane with zero X.
    pub(super) const fn in_yz(y: f32, z: f32) -> Self {
        Self::new(0.0, y, z)
    }

    /// Adds two vectors componentwise.
    pub(super) fn add(self, right: Self) -> Self {
        Self::new(self.x + right.x, self.y + right.y, self.z + right.z)
    }

    /// Subtracts one vector from another.
    pub(super) fn sub(self, right: Self) -> Self {
        Self::new(self.x - right.x, self.y - right.y, self.z - right.z)
    }

    /// Scales all components by one scalar.
    pub(super) fn scale(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    /// Computes the dot product of two vectors.
    pub(super) fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Returns the Euclidean length of the vector.
    pub(super) fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Returns the exact unit vector when nonzero, otherwise zero.
    pub(super) fn normalized(self) -> Self {
        let length = self.length();

        if length <= 0.0 {
            return Self::ZERO;
        }

        self.scale(1.0 / length)
    }

    /// Returns the retail approximate velocity magnitude.
    pub(super) fn approximate_length(self) -> f64 {
        let Self { x, y, z } = self;
        let mut values = [x.abs(), y.abs(), z.abs()];

        values.sort_by(|left, right| right.total_cmp(left));

        f64::from(values[0])
            + 0.414_213_567_972_183_2 * f64::from(values[1])
            + 0.317_837_238_311_767_6 * f64::from(values[2])
    }
}

/// Raw-coordinate absolute point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct RawPoint {
    /// Coordinate along raw X.
    pub x: f64,

    /// Coordinate along raw Y.
    pub y: f64,

    /// Coordinate along raw Z.
    pub z: f64,
}

impl RawPoint {
    /// Builds a point from three raw coordinates.
    pub(super) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Converts a render-local position into raw simulation coordinates.
    pub(super) fn from_render(position: RenderPosition) -> Self {
        let RenderPosition { x, y, z } = position;

        Self::new(
            f64::from(x) * RAW_UNITS_PER_METRE,
            -f64::from(z) * RAW_UNITS_PER_METRE,
            f64::from(y) * RAW_UNITS_PER_METRE,
        )
    }

    /// Converts this raw point back into render-local metres.
    pub(super) fn to_render(self) -> RenderPosition {
        let Self { x, y, z } = self;

        RenderPosition {
            x: (x / RAW_UNITS_PER_METRE) as f32,
            y: (z / RAW_UNITS_PER_METRE) as f32,
            z: (-y / RAW_UNITS_PER_METRE) as f32,
        }
    }

    /// Adds one raw velocity step to the point.
    pub(super) fn add_vec(self, velocity: RawVec3) -> Self {
        Self::new(
            self.x + f64::from(velocity.x),
            self.y + f64::from(velocity.y),
            self.z + f64::from(velocity.z),
        )
    }
}

/// Row-major raw rotation matrix stored as three named rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RawRotation {
    /// First matrix row mapping raw model axes into the X world component.
    pub first_row: RawVec3,

    /// Second matrix row mapping raw model axes into the Y world component.
    pub second_row: RawVec3,

    /// Third matrix row mapping raw model axes into the Z world component.
    pub third_row: RawVec3,
}

impl Default for RawRotation {
    fn default() -> Self {
        Self::identity()
    }
}

impl RawRotation {
    /// Identity orientation whose rows span raw model axes in order.
    pub(super) const fn identity() -> Self {
        Self {
            first_row: RawVec3::X_AXIS,
            second_row: RawVec3::Y_AXIS,
            third_row: RawVec3::Z_AXIS,
        }
    }

    /// Builds a raw rotation from retail `Rz * Ry * Rx` orientation angles.
    #[cfg(test)]
    pub(super) fn from_angles(first: f32, second: f32, third: f32) -> Self {
        Self::rotation_z(third)
            .multiply(around_y(second))
            .multiply(Self::rotation_x(first))
    }

    /// Builds a raw rotation matrix from an engine-space quaternion.
    pub(super) fn from_scene_rotation(rotation: SceneRotation) -> Self {
        let engine = engine_matrix(rotation);
        let to_engine = conjugation_matrix();
        let to_raw = conjugation_transpose();

        to_raw.multiply(engine).multiply(to_engine)
    }

    /// Converts this raw rotation into an engine-space quaternion.
    pub(super) fn to_scene_rotation(self) -> SceneRotation {
        let engine = conjugation_matrix()
            .multiply(self)
            .multiply(conjugation_transpose());
        let rows = RotationMatrix {
            first_row: RawVector {
                x: engine.first_row.x,
                y: engine.first_row.y,
                z: engine.first_row.z,
            },
            second_row: RawVector {
                x: engine.second_row.x,
                y: engine.second_row.y,
                z: engine.second_row.z,
            },
            third_row: RawVector {
                x: engine.third_row.x,
                y: engine.third_row.y,
                z: engine.third_row.z,
            },
        };

        SceneRotation::from_engine_matrix(rows)
    }

    /// Returns the world direction of the raw local Y axis.
    pub(super) fn second_axis(self) -> RawVec3 {
        RawVec3::new(self.first_row.y, self.second_row.y, self.third_row.y)
    }

    /// Returns the world direction of the raw local Z axis.
    pub(super) fn third_axis(self) -> RawVec3 {
        RawVec3::new(self.first_row.z, self.second_row.z, self.third_row.z)
    }

    /// Builds a raw rotation matrix around X matching the retail helper.
    pub(super) fn rotation_x(angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();

        Self {
            first_row: RawVec3::X_AXIS,
            second_row: RawVec3::in_yz(cos, -sin),
            third_row: RawVec3::in_yz(sin, cos),
        }
    }

    /// Builds a raw rotation matrix around Z matching the retail helper.
    pub(super) fn rotation_z(angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();

        Self {
            first_row: RawVec3::in_xy(cos, -sin),
            second_row: RawVec3::in_xy(sin, cos),
            third_row: RawVec3::Z_AXIS,
        }
    }

    /// Multiplies this matrix by one column vector.
    pub(super) fn mul_vec(self, value: RawVec3) -> RawVec3 {
        RawVec3::new(
            self.first_row.dot(value),
            self.second_row.dot(value),
            self.third_row.dot(value),
        )
    }

    /// Multiplies the transpose of this matrix by one column vector.
    pub(super) fn transpose_mul(self, value: RawVec3) -> RawVec3 {
        RawVec3::new(
            self.first_row.x * value.x + self.second_row.x * value.y + self.third_row.x * value.z,
            self.first_row.y * value.x + self.second_row.y * value.y + self.third_row.y * value.z,
            self.first_row.z * value.x + self.second_row.z * value.y + self.third_row.z * value.z,
        )
    }

    /// Multiplies this matrix by another raw matrix.
    pub(super) fn multiply(self, other: Self) -> Self {
        Self {
            first_row: row_vector(self.first_row, other),
            second_row: row_vector(self.second_row, other),
            third_row: row_vector(self.third_row, other),
        }
    }
}

/// Named quaternion in raw integration storage order.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RawQuaternion {
    /// Vector component along raw X.
    x: f32,

    /// Vector component along raw Y.
    y: f32,

    /// Vector component along raw Z.
    z: f32,

    /// Scalar component.
    w: f32,
}

/// One queued raw force and application point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct RawForceEntry {
    /// Force vector in model-local raw coordinates.
    pub force: RawVec3,

    /// Application point in model-local raw coordinates.
    pub position: RawVec3,
}

/// One decoded distributed force source in model-local raw coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct RawForceSource {
    /// Scalar force strength.
    pub strength: f32,

    /// Unit force direction.
    pub direction: RawVec3,

    /// Application point in raw model coordinates.
    pub position: RawVec3,
}

/// Mutable raw rigid-body state following the retail physics layout.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct RawRigidBody {
    /// Body mass in retail physics units.
    pub mass: f32,

    /// Reciprocal mass.
    pub inverse_mass: f32,

    /// Approximate speed in raw units per tick.
    pub speed: f32,

    /// Reciprocal X moment of inertia.
    pub inverse_inertia_x: f32,

    /// Reciprocal Y moment of inertia.
    pub inverse_inertia_y: f32,

    /// Reciprocal Z moment of inertia.
    pub inverse_inertia_z: f32,

    /// Linear velocity in raw world units per tick.
    pub velocity: RawVec3,

    /// Normalized linear velocity.
    pub normalized_velocity: RawVec3,

    /// Accumulated angular impulse.
    pub angular_impulse: RawVec3,

    /// Last integrated linear impulse.
    pub linear_impulse: RawVec3,

    /// Angular velocity in raw radians per tick.
    pub angular_velocity: RawVec3,

    /// Queued force entries for the next integration.
    pub entries: Vec<RawForceEntry>,
}

impl RawRigidBody {
    /// Builds one vehicle rigid body with retail box inertia and 1.01 scaling.
    pub(super) fn vehicle_box(mass: f32, size_x: f32, size_y: f32, size_z: f32) -> Self {
        let inertia_x = (size_z * size_z + size_y * size_y) * mass * BOX_INERTIA_FACTOR;
        let inertia_y = (size_z * size_z + size_x * size_x) * mass * BOX_INERTIA_FACTOR;
        let inertia_z = (size_y * size_y + size_x * size_x) * mass * BOX_INERTIA_FACTOR;
        let mut body = Self {
            mass,
            inverse_mass: 1.0 / mass,
            speed: 0.0,
            inverse_inertia_x: 1.0 / inertia_x,
            inverse_inertia_y: 1.0 / inertia_y,
            inverse_inertia_z: 1.0 / inertia_z,
            velocity: RawVec3::ZERO,
            normalized_velocity: RawVec3::ZERO,
            angular_impulse: RawVec3::ZERO,
            linear_impulse: RawVec3::ZERO,
            angular_velocity: RawVec3::ZERO,
            entries: Vec::new(),
        };

        body.inverse_inertia_x *= INVERSE_INERTIA_SCALE;
        body.inverse_inertia_y *= INVERSE_INERTIA_SCALE;
        body.inverse_inertia_z *= INVERSE_INERTIA_SCALE;

        body
    }

    /// Queues one force and application point for the next integration.
    pub(super) fn append_force(&mut self, force: RawVec3, position: RawVec3) {
        self.entries.push(RawForceEntry { force, position });
    }

    /// Applies distributed force sources exactly as the retail helper does.
    pub(super) fn apply_distributed_force(
        &mut self,
        sources: &[RawForceSource],
        scale: f32,
        rotation: RawRotation,
        axis: RawVec3,
    ) {
        let local_axis = rotation.transpose_mul(axis);
        let magnitude = local_axis.approximate_length();
        let length_squared = magnitude * magnitude * f64::from(scale);

        if length_squared <= 0.0 {
            return;
        }

        let unit = if local_axis.x != 0.0 || local_axis.y != 0.0 || local_axis.z != 0.0 {
            local_axis.normalized()
        } else {
            RawVec3::ZERO
        };

        for source in sources {
            if source.strength <= 0.0 {
                continue;
            }

            let dot = unit.dot(source.direction);
            let factor = dot * source.strength * length_squared as f32;

            self.append_force(source.direction.scale(factor), source.position);
        }
    }

    /// Integrates queued forces and orientation following the retail formulas.
    pub(super) fn integrate(&mut self, rotation: &mut RawRotation) -> bool {
        let mut quaternion = quaternion_from_raw_matrix(*rotation);
        let mut updated_orientation = false;

        self.accumulate_entries(rotation);

        if self.angular_impulse.x != 0.0
            || self.angular_impulse.y != 0.0
            || self.angular_impulse.z != 0.0
        {
            self.integrate_orientation(&mut quaternion, rotation);
            updated_orientation = true;
        }

        self.update_velocity();

        updated_orientation
    }

    /// Drains queued force entries into linear velocity and angular impulse.
    fn accumulate_entries(&mut self, rotation: &RawRotation) {
        if self.entries.is_empty() {
            return;
        }

        let mut linear_sum = RawVec3::ZERO;
        let mut torque_sum = RawVec3::ZERO;

        for entry in &self.entries {
            linear_sum = linear_sum.add(entry.force);

            if entry.position != RawVec3::ZERO && entry.force != RawVec3::ZERO {
                let torque = RawVec3::new(
                    entry.position.y * entry.force.z - entry.position.z * entry.force.y,
                    entry.position.z * entry.force.x - entry.position.x * entry.force.z,
                    entry.position.x * entry.force.y - entry.position.y * entry.force.x,
                );

                torque_sum = torque_sum.add(torque);
            }
        }

        self.linear_impulse = linear_sum;

        let scaled = linear_sum.scale(self.inverse_mass);

        self.velocity = self.velocity.add(rotation.mul_vec(scaled));
        self.angular_impulse = self.angular_impulse.add(torque_sum);
        self.entries.clear();
    }

    /// Updates angular velocity and integrates the body quaternion once.
    fn integrate_orientation(
        &mut self,
        quaternion: &mut RawQuaternion,
        rotation: &mut RawRotation,
    ) {
        let diagonal = RawVec3::new(
            self.inverse_inertia_x * self.angular_impulse.x,
            self.inverse_inertia_y * self.angular_impulse.y,
            self.inverse_inertia_z * self.angular_impulse.z,
        );
        let angular = rotation.mul_vec(diagonal);

        self.angular_velocity = angular;

        let integrated = integrate_quaternion(*quaternion, angular.scale(0.5));

        *quaternion = integrated;
        *rotation = raw_matrix_from_quaternion(*quaternion);
    }

    /// Refreshes speed and normalized velocity from the linear velocity vector.
    pub(super) fn update_velocity(&mut self) {
        let magnitude = self.velocity.approximate_length();

        self.speed = magnitude as f32;

        let velocity_length = self.velocity.length();

        self.normalized_velocity = if magnitude <= 0.0 || velocity_length <= 0.0 {
            RawVec3::ZERO
        } else {
            self.velocity.scale(1.0 / velocity_length)
        };
    }

    /// Returns the world velocity of a point offset from the body origin.
    pub(super) fn point_velocity(&self, offset: RawVec3) -> RawVec3 {
        let angular = self.angular_velocity;

        RawVec3::new(
            offset.z * angular.y - angular.z * offset.y + self.velocity.x,
            -(offset.z * angular.x - angular.z * offset.x) + self.velocity.y,
            angular.x * offset.y - offset.x * angular.y + self.velocity.z,
        )
    }

    /// Advances position and orientation with retail gravity and damping.
    pub(super) fn step(
        &mut self,
        position: &mut RawPoint,
        rotation: &mut RawRotation,
        linear_scale: f32,
        velocity_scale: f32,
        angular_scale: f32,
    ) {
        let amplitude = -(linear_scale * self.mass);
        let local_gravity = rotation.third_row.scale(amplitude);

        self.append_force(local_gravity, RawVec3::ZERO);
        self.integrate(rotation);
        self.angular_impulse = self.angular_impulse.scale(angular_scale);
        self.velocity = self.velocity.scale(velocity_scale);
        self.update_velocity();

        if self.speed > POSITION_SPEED_THRESHOLD {
            *position = position.add_vec(self.velocity);
        }
    }
}

/// Builds the raw-to-engine conjugation matrix used at coordinate boundaries.
fn conjugation_matrix() -> RawRotation {
    RawRotation {
        first_row: RawVec3::X_AXIS,
        second_row: RawVec3::Z_AXIS,
        third_row: RawVec3::along_y(-1.0),
    }
}

/// Builds the transpose of the raw-to-engine conjugation matrix.
fn conjugation_transpose() -> RawRotation {
    RawRotation {
        first_row: RawVec3::X_AXIS,
        second_row: RawVec3::along_z(-1.0),
        third_row: RawVec3::Y_AXIS,
    }
}

/// Multiplies one row vector by a matrix.
fn row_vector(row: RawVec3, matrix: RawRotation) -> RawVec3 {
    RawVec3::new(
        row.x * matrix.first_row.x + row.y * matrix.second_row.x + row.z * matrix.third_row.x,
        row.x * matrix.first_row.y + row.y * matrix.second_row.y + row.z * matrix.third_row.y,
        row.x * matrix.first_row.z + row.y * matrix.second_row.z + row.z * matrix.third_row.z,
    )
}

/// Builds the retail Y-axis rotation used by orientation helpers.
#[cfg(test)]
fn around_y(angle: f32) -> RawRotation {
    let (sin, cos) = angle.sin_cos();

    RawRotation {
        first_row: RawVec3::in_xz(cos, sin),
        second_row: RawVec3::Y_AXIS,
        third_row: RawVec3::in_xz(-sin, cos),
    }
}

/// Converts an engine-space quaternion into its row-major rotation matrix.
fn engine_matrix(rotation: SceneRotation) -> RawRotation {
    let doubled_x = 2.0 * rotation.x;
    let doubled_y = 2.0 * rotation.y;
    let doubled_z = 2.0 * rotation.z;

    RawRotation {
        first_row: RawVec3::new(
            1.0 - doubled_y * rotation.y - doubled_z * rotation.z,
            doubled_x * rotation.y - doubled_z * rotation.w,
            doubled_x * rotation.z + doubled_y * rotation.w,
        ),
        second_row: RawVec3::new(
            doubled_x * rotation.y + doubled_z * rotation.w,
            1.0 - doubled_x * rotation.x - doubled_z * rotation.z,
            doubled_y * rotation.z - doubled_x * rotation.w,
        ),
        third_row: RawVec3::new(
            doubled_x * rotation.z - doubled_y * rotation.w,
            doubled_y * rotation.z + doubled_x * rotation.w,
            1.0 - doubled_x * rotation.x - doubled_y * rotation.y,
        ),
    }
}

/// Converts a raw row-major matrix into a quaternion using retail indexing.
fn quaternion_from_raw_matrix(matrix: RawRotation) -> RawQuaternion {
    let trace = matrix.first_row.x + matrix.second_row.y + matrix.third_row.z;

    if trace <= 0.0 {
        let diagonal = RawVec3::new(matrix.first_row.x, matrix.second_row.y, matrix.third_row.z);

        return quaternion_from_raw_unstable(matrix, diagonal);
    }

    let scale = (f64::from(trace) + 1.0).sqrt() as f32;
    let w = scale * 0.5;
    let inverse_scale = 0.5 / scale;

    RawQuaternion {
        x: -((matrix.second_row.z - matrix.third_row.y) * inverse_scale),
        y: -((matrix.third_row.x - matrix.first_row.z) * inverse_scale),
        z: -((matrix.first_row.y - matrix.second_row.x) * inverse_scale),
        w,
    }
}

/// Handles non-positive-trace branch of raw matrix quaternion conversion.
fn quaternion_from_raw_unstable(matrix: RawRotation, diagonal: RawVec3) -> RawQuaternion {
    let matrix_values = [
        matrix.first_row.x,
        matrix.first_row.y,
        matrix.first_row.z,
        matrix.second_row.x,
        matrix.second_row.y,
        matrix.second_row.z,
        matrix.third_row.x,
        matrix.third_row.y,
        matrix.third_row.z,
    ];
    let diagonal_values = [diagonal.x, diagonal.y, diagonal.z];
    let next_axis = [1_usize, 2, 0];

    let mut axis = usize::from(matrix.first_row.x >= matrix.second_row.y);

    if matrix_values[axis * 4] < matrix.third_row.z {
        axis = 2;
    }

    let next = next_axis[axis];
    let third = next_axis[next];
    let mut components = [0.0_f32; 4];
    let mut scale =
        (f64::from(diagonal_values[axis] - diagonal_values[next] - diagonal_values[third]) + 1.0)
            .sqrt() as f32;

    components[axis] = scale * 0.5;

    if scale != 0.0 {
        scale = 0.5 / scale;
    }

    components[next] = (matrix_values[next * 3 + axis] + matrix_values[axis * 3 + next]) * scale;
    components[third] = (matrix_values[axis + third * 3] + matrix_values[axis * 3 + third]) * scale;
    components[3] = -((matrix_values[next * 3 + third] - matrix_values[third * 3 + next]) * scale);

    RawQuaternion {
        x: components[0],
        y: components[1],
        z: components[2],
        w: components[3],
    }
}

/// Integrates one quaternion by half angular velocity using retail arithmetic.
fn integrate_quaternion(quaternion: RawQuaternion, half_angular: RawVec3) -> RawQuaternion {
    let qx = quaternion.x;
    let qy = quaternion.y;
    let qz = quaternion.z;
    let qw = quaternion.w;
    let hx = half_angular.x;
    let hy = half_angular.y;
    let hz = half_angular.z;
    let third_term = (qy + qx) * (hz + hx);
    let second_term = hy * (qw - qz);
    let first_term = -hy * (qz + qw);
    let common = first_term + second_term + third_term;
    let shared = ((qx - qy) * (hz - hx) + common) * 0.5;
    let next_y = (shared + -hx * (qz + qy)) - first_term;
    let next_z = (shared + (qw - qx) * (hz + hy)) - second_term;
    let next_w = (shared + (qy - qz) * (hz - hy)) - third_term;
    let mut result = [
        ((hx * (qx + qw) + shared) - common) + qx,
        next_y + qy,
        next_z + qz,
        next_w + qw,
    ];

    for _ in 0..2 {
        let magnitude = (result[3] * result[3]
            + result[0] * result[0]
            + result[1] * result[1]
            + result[2] * result[2])
            .sqrt();
        let inverse = 1.0 / magnitude;

        for component in &mut result {
            *component *= inverse;
        }
    }

    RawQuaternion {
        x: result[0],
        y: result[1],
        z: result[2],
        w: result[3],
    }
}

/// Rebuilds a raw row-major matrix from a normalized quaternion.
fn raw_matrix_from_quaternion(quaternion: RawQuaternion) -> RawRotation {
    let qx = quaternion.x;
    let qy = quaternion.y;
    let qz = quaternion.z;
    let qw = quaternion.w;
    let xx = qx * qx + qx * qx;
    let xy = qy * qx + qy * qx;
    let xz = qz * qx + qz * qx;
    let xw = qx * qw + qx * qw;
    let yy = qy * qy + qy * qy;
    let yz = qz * qy + qz * qy;
    let yw = qy * qw + qy * qw;
    let zz = qz * qz + qz * qz;
    let zw = qw * qz + qw * qz;

    RawRotation {
        first_row: RawVec3::new((1.0 - yy) - zz, xy - zw, yw + xz),
        second_row: RawVec3::new(zw + xy, (1.0 - xx) - zz, yz - xw),
        third_row: RawVec3::new(xz - yw, yz + xw, (1.0 - xx) - yy),
    }
}

#[cfg(test)]
mod tests;
