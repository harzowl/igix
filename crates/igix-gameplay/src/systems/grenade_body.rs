//! Recovered PhysicsObj rigid-body stepping for thrown grenade bodies.
//!
//! The contact solver follows the recovered 30 Hz rigid-body step: an
//! oriented box with per-contact magic-vertex points, gravity integrated into
//! velocity, angular momentum/orientation integration, contact-point velocity
//! rays, closest-contact impulse with authored point restitution and friction,
//! footprint penetration clearing and the grenade air/spin damping factors.

use crate::player::{CollisionWorld, WorldVector};

use super::ai_grenade::{GrenadePhysics, InverseInertia};

/// Engine raw units per render metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Engine simulation ticks per second.
const TICKS_PER_SECOND: f64 = 30.0;

/// Raw speed units per tick per metre per second.
const RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND: f64 = RAW_UNITS_PER_METRE / TICKS_PER_SECOND;

/// Recovered grenade air drag kept while no contact point touches a surface.
const GRENADE_AIR_DRAG: f32 = 0.985;

/// Recovered grenade angular momentum damping per step.
const GRENADE_SPIN_DRAG: f32 = 0.92;

/// Recovered rigid-body speed threshold below which position is not advanced.
const MOVE_SPEED_THRESHOLD_RAW_PER_TICK: f32 = 40.96;

/// Recovered contact approach threshold (raw units per tick).
const CONTACT_APPROACH_THRESHOLD: f32 = 1.0;

/// Recovered ray acceptance slack (raw units, 0.01 m).
const CONTACT_RAY_SLACK_RAW: f32 = 40.96;

/// Recovered upward penetration probe length (raw units, 5 m).
const CLEAR_PROBE_RAW: f64 = 20480.0;

/// Minimum upward probe hit distance treated as buried rather than touching.
const MIN_CLEAR_HIT_DISTANCE: f64 = 1.0e-5;

/// One body centre in engine raw coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BodyPosition {
    /// Raw X coordinate.
    x: f64,

    /// Raw Y coordinate.
    y: f64,

    /// Raw Z coordinate.
    z: f64,
}

/// One linear velocity in raw units per tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct LinearVelocity {
    /// Raw X velocity.
    x: f32,

    /// Raw Y velocity.
    y: f32,

    /// Raw Z velocity.
    z: f32,
}

/// One angular velocity in the world frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct AngularVelocity {
    /// World X component.
    x: f32,

    /// World Y component.
    y: f32,

    /// World Z component.
    z: f32,
}

/// One body-frame angular momentum.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct AngularMomentum {
    /// Body X component.
    x: f32,

    /// Body Y component.
    y: f32,

    /// Body Z component.
    z: f32,
}

/// One model-local contact offset in raw units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BodyOffset {
    /// Model-local X offset.
    x: f32,

    /// Model-local Y offset.
    y: f32,

    /// Model-local Z offset.
    z: f32,
}

/// One world-space offset from the body centre in raw units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct WorldOffset {
    /// World X offset.
    x: f32,

    /// World Y offset.
    y: f32,

    /// World Z offset.
    z: f32,
}

/// One unit surface normal in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct SurfaceNormal {
    /// World X component.
    x: f32,

    /// World Y component.
    y: f32,

    /// World Z component.
    z: f32,
}

/// One unit velocity direction in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct VelocityDirection {
    /// World X component.
    x: f32,

    /// World Y component.
    y: f32,

    /// World Z component.
    z: f32,
}

/// One orientation axis in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BasisAxis {
    /// World X component.
    x: f32,

    /// World Y component.
    y: f32,

    /// World Z component.
    z: f32,
}

/// One body-to-world orientation basis.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BodyBasis {
    /// World image of the model-local X axis.
    x_axis: BasisAxis,

    /// World image of the model-local Y axis.
    y_axis: BasisAxis,

    /// World image of the model-local Z axis.
    z_axis: BasisAxis,
}

impl Default for BodyBasis {
    /// Builds the identity orientation.
    fn default() -> Self {
        Self::identity()
    }
}

impl BodyBasis {
    /// Builds the identity orientation.
    const fn identity() -> Self {
        Self {
            x_axis: BasisAxis {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            y_axis: BasisAxis {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            z_axis: BasisAxis {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        }
    }

    /// Transforms one model-local offset into world coordinates.
    fn transform(self, local: BodyOffset) -> WorldOffset {
        WorldOffset {
            x: local.x * self.x_axis.x + local.y * self.y_axis.x + local.z * self.z_axis.x,
            y: local.x * self.x_axis.y + local.y * self.y_axis.y + local.z * self.z_axis.y,
            z: local.x * self.x_axis.z + local.y * self.y_axis.z + local.z * self.z_axis.z,
        }
    }

    /// Transforms one world vector into model-local coordinates.
    fn transpose(self, world: WorldOffset) -> BodyOffset {
        BodyOffset {
            x: world.x * self.x_axis.x + world.y * self.x_axis.y + world.z * self.x_axis.z,
            y: world.x * self.y_axis.x + world.y * self.y_axis.y + world.z * self.y_axis.z,
            z: world.x * self.z_axis.x + world.y * self.z_axis.y + world.z * self.z_axis.z,
        }
    }

    /// Transforms one model-local vector into a world velocity.
    fn rotate_velocity(self, local: BodyOffset) -> LinearVelocity {
        let world = self.transform(local);

        LinearVelocity {
            x: world.x,
            y: world.y,
            z: world.z,
        }
    }
}

/// One orientation quaternion with scalar last.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BodyQuaternion {
    /// X component.
    x: f32,

    /// Y component.
    y: f32,

    /// Z component.
    z: f32,

    /// Scalar component.
    w: f32,
}

/// One recovered contact query hit in raw units.
struct RawSegmentHit {
    /// Hit distance in raw units.
    distance_raw: f32,

    /// World-space unit normal.
    normal: SurfaceNormal,
}

/// One persistent thrown-grenade PhysicsObj state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct GrenadeBodyState {
    /// Body centre in engine raw coordinates.
    position: BodyPosition,

    /// Linear velocity in engine raw units per tick.
    velocity: LinearVelocity,

    /// Body-to-world orientation basis.
    orientation: BodyBasis,

    /// Body-frame angular momentum.
    momentum: AngularMomentum,

    /// World-frame angular velocity.
    angular_velocity: AngularVelocity,

    /// Approximate body speed in raw units per tick.
    speed: f32,

    /// Normalized velocity direction, or zero at rest.
    direction: VelocityDirection,

    /// Number of contacts reported by the latest step.
    contact_count: u32,

    /// Accepted contact impulses accumulated since launch.
    bounces: u32,

    /// Unconsumed fraction of the fixed 30 Hz physics tick.
    tick_remainder: f32,
}

impl GrenadeBodyState {
    /// Builds one body at a render-local position and velocity.
    pub(crate) fn new(position: WorldVector, velocity: WorldVector) -> Self {
        let orientation = if velocity.length() > f64::EPSILON {
            launch_orientation(velocity)
        } else {
            BodyBasis::identity()
        };
        let mut body = Self {
            position: BodyPosition {
                x: position.x * RAW_UNITS_PER_METRE,
                y: position.y * RAW_UNITS_PER_METRE,
                z: position.z * RAW_UNITS_PER_METRE,
            },
            velocity: LinearVelocity {
                x: (velocity.x * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
                y: (velocity.y * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
                z: (velocity.z * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
            },
            orientation,
            momentum: AngularMomentum::default(),
            angular_velocity: AngularVelocity::default(),
            speed: 0.0,
            direction: VelocityDirection::default(),
            contact_count: 0,
            bounces: 0,
            tick_remainder: 0.0,
        };

        body.update_speed();

        body
    }

    /// Returns the current render-local body position.
    pub(crate) fn position(&self) -> WorldVector {
        WorldVector::new(
            self.position.x / RAW_UNITS_PER_METRE,
            self.position.y / RAW_UNITS_PER_METRE,
            self.position.z / RAW_UNITS_PER_METRE,
        )
    }

    /// Returns the current render-local linear velocity in metres per second.
    pub(crate) fn velocity(&self) -> WorldVector {
        WorldVector::new(
            f64::from(self.velocity.x) / RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND,
            f64::from(self.velocity.y) / RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND,
            f64::from(self.velocity.z) / RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND,
        )
    }

    /// Returns accepted contact impulse count accumulated since launch.
    pub(crate) fn bounces(&self) -> u32 {
        self.bounces
    }

    /// Advances by one variable timestep through fixed 30 Hz physics ticks.
    pub(crate) fn advance(
        &mut self,
        dt_seconds: f64,
        world: &CollisionWorld,
        physics: &GrenadePhysics,
    ) -> Result<(), crate::GameplayError> {
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return Ok(());
        }

        self.tick_remainder += dt_seconds as f32;

        while self.tick_remainder + 1.0e-6 >= 1.0 / 30.0 {
            self.tick_remainder -= 1.0 / 30.0;

            if !physics.has_rigid_body_geometry() {
                step_point_mass_fallback(self, world, physics)?;
            } else {
                self.step_tick(world, physics)?;
            }
        }

        if self.tick_remainder < 0.0 {
            self.tick_remainder = 0.0;
        }

        Ok(())
    }

    /// Steps one recovered 30 Hz PhysicsObj tick against world surfaces.
    fn step_tick(
        &mut self,
        world: &CollisionWorld,
        physics: &GrenadePhysics,
    ) -> Result<(), crate::GameplayError> {
        if self.may_rest(physics) {
            return Ok(());
        }

        let start_position = self.position;
        let start_orientation = self.orientation;
        let gravity_raw = (physics.gravity
            * (RAW_UNITS_PER_METRE / (TICKS_PER_SECOND * TICKS_PER_SECOND)))
            as f32;
        let inverse_inertia = physics.box_inverse_inertia();
        let inverse_mass = physics.inverse_mass();

        // Gravity acts through the centre of mass: integrate it directly into
        // the world-frame linear velocity, then turn the orientation by the
        // stored angular momentum before applying the recovered damping.
        self.velocity.y -= gravity_raw;
        self.integrate_orientation(inverse_inertia);
        self.momentum = scale_momentum(self.momentum, GRENADE_SPIN_DRAG);
        self.update_speed();
        self.collide(world, physics, gravity_raw, inverse_inertia, inverse_mass);

        if self.speed > MOVE_SPEED_THRESHOLD_RAW_PER_TICK {
            self.position.x += f64::from(self.velocity.x);
            self.position.y += f64::from(self.velocity.y);
            self.position.z += f64::from(self.velocity.z);
        }

        if !self.clear(world, physics) {
            self.position = start_position;
            self.orientation = start_orientation;
        }

        if self.contact_count == 0 {
            self.velocity = scale_velocity(self.velocity, GRENADE_AIR_DRAG);
            self.update_speed();
        }

        Ok(())
    }

    /// Reports whether the recovered contact/rest thresholds allow sleep.
    fn may_rest(&self, physics: &GrenadePhysics) -> bool {
        if !physics.has_rest_thresholds() {
            return self.contact_count > 0 && self.speed <= f32::EPSILON;
        }

        if self.contact_count == 0 {
            return false;
        }

        let speed_ms = f64::from(self.speed) / RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND;
        let spin_squared = self.angular_velocity.x * self.angular_velocity.x
            + self.angular_velocity.y * self.angular_velocity.y
            + self.angular_velocity.z * self.angular_velocity.z;
        let rest_spin_squared = physics.rest_spin_speed_squared_raw();

        speed_ms < physics.rest_speed_threshold && spin_squared < rest_spin_squared
    }

    /// Applies angular momentum integration to orientation/momentum.
    fn integrate_orientation(&mut self, inverse_inertia: InverseInertia) {
        let momentum = self.momentum;

        if momentum.x == 0.0 && momentum.y == 0.0 && momentum.z == 0.0 {
            self.angular_velocity = AngularVelocity::default();

            return;
        }

        let body_spin = BodyOffset {
            x: inverse_inertia.x * momentum.x,
            y: inverse_inertia.y * momentum.y,
            z: inverse_inertia.z * momentum.z,
        };
        let world_spin = self.orientation.rotate_velocity(body_spin);

        self.angular_velocity = AngularVelocity {
            x: world_spin.x,
            y: world_spin.y,
            z: world_spin.z,
        };

        let quaternion = to_quaternion(self.orientation);
        let updated = advance_quaternion(quaternion, self.angular_velocity);

        self.orientation = to_basis(updated);
    }

    /// Runs the recovered multi-contact ray pass and applies the first contact.
    fn collide(
        &mut self,
        world: &CollisionWorld,
        physics: &GrenadePhysics,
        gravity_raw: f32,
        inverse_inertia: InverseInertia,
        inverse_mass: f32,
    ) {
        self.contact_count = 0;

        for point in &physics.contact_points {
            let arm = self.contact_offset(point);

            if !self.try_contact(
                world,
                point,
                arm,
                gravity_raw,
                inverse_inertia,
                inverse_mass,
            ) {
                continue;
            }

            return;
        }
    }

    /// Tests one contact point and applies its impulse when approaching.
    fn try_contact(
        &mut self,
        world: &CollisionWorld,
        point: &super::ai_grenade::GrenadeContactPoint,
        arm: WorldOffset,
        gravity_raw: f32,
        inverse_inertia: InverseInertia,
        inverse_mass: f32,
    ) -> bool {
        let point_velocity = point_velocity(self.velocity, self.angular_velocity, arm);
        let start = self.contact_start(arm);
        let end = BodyPosition {
            x: start.x + f64::from(point_velocity.x),
            y: start.y + f64::from(point_velocity.y),
            z: start.z + f64::from(point_velocity.z),
        };
        let Some(hit) = segment_hit_raw(world, start, end) else {
            return false;
        };
        let speed = (point_velocity.x * point_velocity.x
            + point_velocity.y * point_velocity.y
            + point_velocity.z * point_velocity.z)
            .sqrt();

        if !(speed + CONTACT_RAY_SLACK_RAW > hit.distance_raw) {
            return false;
        }

        let normal = normalise(hit.normal);
        let normal_speed =
            point_velocity.x * normal.x + point_velocity.y * normal.y + point_velocity.z * normal.z;

        if normal_speed > -CONTACT_APPROACH_THRESHOLD {
            return false;
        }

        self.contact_count += 1;
        self.bounces = self.bounces.saturating_add(1);
        self.apply_impulse(
            normal,
            arm,
            normal_speed,
            point.restitution,
            inverse_inertia,
            inverse_mass,
        );
        self.apply_contact_friction(normal, gravity_raw, point.friction);

        true
    }

    /// Returns one contact point's world-space start position.
    fn contact_start(&self, arm: WorldOffset) -> BodyPosition {
        BodyPosition {
            x: self.position.x + f64::from(arm.x),
            y: self.position.y + f64::from(arm.y),
            z: self.position.z + f64::from(arm.z),
        }
    }

    /// Returns one contact point's world-space arm from the body centre.
    fn contact_offset(&self, point: &super::ai_grenade::GrenadeContactPoint) -> WorldOffset {
        let local = BodyOffset {
            x: (point.local_position.x * RAW_UNITS_PER_METRE) as f32,
            y: (point.local_position.y * RAW_UNITS_PER_METRE) as f32,
            z: (point.local_position.z * RAW_UNITS_PER_METRE) as f32,
        };

        self.orientation.transform(local)
    }

    /// Applies one point contact impulse against a surface normal.
    fn apply_impulse(
        &mut self,
        normal: SurfaceNormal,
        arm: WorldOffset,
        normal_speed: f32,
        restitution: f32,
        inverse_inertia: InverseInertia,
        inverse_mass: f32,
    ) {
        let cross = [
            arm.y * normal.z - normal.y * arm.z,
            -(arm.x * normal.z - normal.x * arm.z),
            normal.y * arm.x - normal.x * arm.y,
        ];
        let body_cross = self.orientation.transpose(WorldOffset {
            x: cross[0],
            y: cross[1],
            z: cross[2],
        });
        let spin_unit = self.orientation.rotate_velocity(BodyOffset {
            x: inverse_inertia.x * body_cross.x,
            y: inverse_inertia.y * body_cross.y,
            z: inverse_inertia.z * body_cross.z,
        });
        let kx = spin_unit.y * arm.z - spin_unit.z * arm.y;
        let ky = -(spin_unit.x * arm.z - spin_unit.z * arm.x);
        let kz = spin_unit.x * arm.y - spin_unit.y * arm.x;
        let impulse = -((restitution + 1.0) * normal_speed);
        let denominator = kx * normal.x + ky * normal.y + kz * normal.z + inverse_mass;
        let j = impulse / denominator;
        let px = j * normal.x;
        let py = j * normal.y;
        let pz = j * normal.z;
        let tx = pz * arm.y - py * arm.z;
        let ty = -(pz * arm.x - px * arm.z);
        let tz = py * arm.x - px * arm.y;
        let body_torque = self.orientation.transpose(WorldOffset {
            x: tx,
            y: ty,
            z: tz,
        });

        self.momentum.x += body_torque.x;
        self.momentum.y += body_torque.y;
        self.momentum.z += body_torque.z;

        let spin = self.orientation.rotate_velocity(BodyOffset {
            x: inverse_inertia.x * self.momentum.x,
            y: inverse_inertia.y * self.momentum.y,
            z: inverse_inertia.z * self.momentum.z,
        });

        self.angular_velocity = AngularVelocity {
            x: spin.x,
            y: spin.y,
            z: spin.z,
        };
        self.velocity.x += px * inverse_mass;
        self.velocity.y += py * inverse_mass;
        self.velocity.z += pz * inverse_mass;
        self.update_speed();
    }

    /// Applies the recovered Coulomb tangential clamp after a contact.
    fn apply_contact_friction(&mut self, normal: SurfaceNormal, gravity_raw: f32, friction: f32) {
        let load = (gravity_raw * normal.y).abs();

        if load == 0.0 {
            return;
        }

        let load = load * friction;
        let direction = self.direction;
        let cross = [
            direction.y * normal.z - direction.z * normal.y,
            -(direction.x * normal.z - direction.z * normal.x),
            direction.x * normal.y - direction.y * normal.x,
        ];
        let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let mut tangent = [0.0_f32; 3];

        if !(length < 0.00001) {
            let mut unit = cross;

            if unit[0] != 0.0 || unit[1] != 0.0 || unit[2] != 0.0 {
                let inverse = 1.0 / length;

                unit[0] *= inverse;
                unit[1] *= inverse;
                unit[2] *= inverse;
            }

            tangent = [
                unit[1] * normal.z - unit[2] * normal.y,
                -(unit[0] * normal.z - unit[2] * normal.x),
                unit[0] * normal.y - unit[1] * normal.x,
            ];
        }

        let dot = tangent[0] * self.velocity.x
            + tangent[1] * self.velocity.y
            + tangent[2] * self.velocity.z;
        let correction = if load > dot.abs() { dot.abs() } else { load };

        self.velocity.x += tangent[0] * correction;
        self.velocity.y += tangent[1] * correction;
        self.velocity.z += tangent[2] * correction;
        self.update_speed();
        self.momentum = scale_momentum(self.momentum, GRENADE_SPIN_DRAG);
    }

    /// Probes upward from every contact point and reports no point is buried.
    fn clear(&mut self, world: &CollisionWorld, physics: &GrenadePhysics) -> bool {
        for point in &physics.contact_points {
            let arm = self.contact_offset(point);
            let start = self.contact_start(arm);
            let end = BodyPosition {
                x: start.x,
                y: start.y + CLEAR_PROBE_RAW,
                z: start.z,
            };

            if let Some(hit) = segment_hit_raw(world, start, end)
                && hit.distance_raw as f64 > MIN_CLEAR_HIT_DISTANCE
                && hit.normal.y > 0.0
            {
                self.contact_count += 1;

                return false;
            }
        }

        true
    }

    /// Updates approximate speed and normalized velocity direction.
    fn update_speed(&mut self) {
        self.speed = approx_length(self.velocity);

        if self.speed > 0.0 {
            let inverse = 1.0
                / (self.velocity.x * self.velocity.x
                    + self.velocity.y * self.velocity.y
                    + self.velocity.z * self.velocity.z)
                    .sqrt();

            self.direction = VelocityDirection {
                x: self.velocity.x * inverse,
                y: self.velocity.y * inverse,
                z: self.velocity.z * inverse,
            };
        } else {
            self.direction = VelocityDirection::default();
        }
    }
}

/// Scales one linear velocity by a recovered damping factor.
fn scale_velocity(velocity: LinearVelocity, scale: f32) -> LinearVelocity {
    LinearVelocity {
        x: velocity.x * scale,
        y: velocity.y * scale,
        z: velocity.z * scale,
    }
}

/// Scales one angular momentum by a recovered damping factor.
fn scale_momentum(momentum: AngularMomentum, scale: f32) -> AngularMomentum {
    AngularMomentum {
        x: momentum.x * scale,
        y: momentum.y * scale,
        z: momentum.z * scale,
    }
}

/// Casts one raw-space segment through the collision world.
fn segment_hit_raw(
    world: &CollisionWorld,
    start_raw: BodyPosition,
    end_raw: BodyPosition,
) -> Option<RawSegmentHit> {
    let start = WorldVector::new(
        start_raw.x / RAW_UNITS_PER_METRE,
        start_raw.y / RAW_UNITS_PER_METRE,
        start_raw.z / RAW_UNITS_PER_METRE,
    );
    let end = WorldVector::new(
        end_raw.x / RAW_UNITS_PER_METRE,
        end_raw.y / RAW_UNITS_PER_METRE,
        end_raw.z / RAW_UNITS_PER_METRE,
    );
    let hit = world.segment_hit(start, end)?;

    Some(RawSegmentHit {
        distance_raw: (hit.distance * RAW_UNITS_PER_METRE) as f32,
        normal: SurfaceNormal {
            x: hit.normal.x as f32,
            y: hit.normal.y as f32,
            z: hit.normal.z as f32,
        },
    })
}

/// Advances the body with the legacy point-mass fallback used only when no
/// loaded rigid-body contact geometry is available (synthetic test profiles).
fn step_point_mass_fallback(
    body: &mut GrenadeBodyState,
    world: &CollisionWorld,
    physics: &GrenadePhysics,
) -> Result<(), crate::GameplayError> {
    let position = body.position();
    let velocity = body.velocity();

    if physics.is_at_rest(velocity.length()) {
        return Ok(());
    }

    let gravity = WorldVector::vertical(-physics.gravity.max(0.0));
    let next_velocity = velocity.offset_by(gravity.scale(1.0 / TICKS_PER_SECOND));
    let next_position = position.offset_by(next_velocity.scale(1.0 / TICKS_PER_SECOND));

    if world.segment_hit(position, next_position).is_some() {
        return Err(crate::GameplayError::without_offset(
            crate::GameplayErrorKind::UnsupportedBehavior,
            "grenade contact",
            "grenade physics profile lacks loaded rigid-body contact geometry",
        ));
    }

    body.position = BodyPosition {
        x: next_position.x * RAW_UNITS_PER_METRE,
        y: next_position.y * RAW_UNITS_PER_METRE,
        z: next_position.z * RAW_UNITS_PER_METRE,
    };
    body.velocity = LinearVelocity {
        x: (next_velocity.x * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
        y: (next_velocity.y * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
        z: (next_velocity.z * RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND) as f32,
    };
    body.update_speed();

    Ok(())
}

/// Computes a point's world velocity from linear and angular velocity.
fn point_velocity(
    velocity: LinearVelocity,
    spin: AngularVelocity,
    arm: WorldOffset,
) -> LinearVelocity {
    LinearVelocity {
        x: velocity.x + (arm.z * spin.y - spin.z * arm.y),
        y: velocity.y + (-(arm.z * spin.x - spin.z * arm.x)),
        z: velocity.z + (spin.x * arm.y - arm.x * spin.y),
    }
}

/// Recovers the orientation frame about a launch direction.
fn launch_orientation(direction: WorldVector) -> BodyBasis {
    let length = direction.length();

    if length <= f64::EPSILON {
        return BodyBasis::identity();
    }

    let dir_x = (direction.x / length) as f32;
    let dir_y = (direction.y / length) as f32;
    let dir_z = (direction.z / length) as f32;

    // Convert the render-space launch direction into the recovered model's
    // original coordinate frame, apply the native launch basis helper and
    // rotate the resulting basis back into render-space axes.
    let raw = launch_orientation_raw(dir_x, -dir_z, dir_y);

    BodyBasis {
        x_axis: BasisAxis {
            x: raw.x_axis.x,
            y: raw.x_axis.z,
            z: -raw.x_axis.y,
        },
        y_axis: BasisAxis {
            x: raw.z_axis.x,
            y: raw.z_axis.z,
            z: -raw.z_axis.y,
        },
        z_axis: BasisAxis {
            x: -raw.y_axis.x,
            y: -raw.y_axis.z,
            z: raw.y_axis.y,
        },
    }
}

/// Native launch-basis helper in the recovered Z-up coordinates.
fn launch_orientation_raw(dx: f32, dy: f32, dz: f32) -> BodyBasis {
    if dz.abs() <= 0.95 {
        launch_basis_horizontal(dx, dy, dz)
    } else {
        launch_basis_vertical(dx, dy, dz)
    }
}

/// Builds the recovered launch basis from a non-vertical direction.
fn launch_basis_horizontal(dx: f32, dy: f32, dz: f32) -> BodyBasis {
    let mut local18 = dy;
    let mut local14 = -dx;
    let horizontal = (local14 * local14 + local18 * local18).sqrt();
    let mut f_var1 = 0.0_f32;

    if local18 != 0.0 || local14 != 0.0 {
        f_var1 = 1.0 / horizontal;
        local18 *= f_var1;
        local14 *= f_var1;
        f_var1 *= 0.0;
    }

    let mut local24 = dz * local14 - dy * f_var1;
    let mut local20 = -(dz * local18 - dx * f_var1);
    let mut local1c = dy * local18 - dx * local14;

    normalise_basis(&mut local24, &mut local20, &mut local1c);

    launch_basis_rows(
        local18, dx, local24, local14, dy, local20, f_var1, dz, local1c,
    )
}

/// Builds the recovered launch basis from a near-vertical direction.
fn launch_basis_vertical(dx: f32, dy: f32, dz: f32) -> BodyBasis {
    let local24 = 0.0_f32;
    let mut local20 = -dz;
    let mut local1c = dy;
    let horizontal = (local1c * local1c + local20 * local20).sqrt();

    if local20 != 0.0 || local1c != 0.0 {
        let inverse = 1.0 / horizontal;

        local20 *= inverse;
        local1c *= inverse;
    }

    let mut local18 = dy * local1c - dz * local20;
    let mut local14 = -(dx * local1c - dz * local24);
    let mut f_var1 = dx * local20 - dy * local24;

    normalise_basis(&mut local18, &mut local14, &mut f_var1);

    launch_basis_rows(
        local18, dx, local24, local14, dy, local20, f_var1, dz, local1c,
    )
}

/// Packs the recovered launch basis rows into an orientation basis.
fn launch_basis_rows(
    first_x: f32,
    first_y: f32,
    first_z: f32,
    second_x: f32,
    second_y: f32,
    second_z: f32,
    third_x: f32,
    third_y: f32,
    third_z: f32,
) -> BodyBasis {
    BodyBasis {
        x_axis: BasisAxis {
            x: first_x,
            y: second_x,
            z: third_x,
        },
        y_axis: BasisAxis {
            x: first_y,
            y: second_y,
            z: third_y,
        },
        z_axis: BasisAxis {
            x: first_z,
            y: second_z,
            z: third_z,
        },
    }
}

/// Normalises third row of the launch basis in place.
fn normalise_basis(x: &mut f32, y: &mut f32, z: &mut f32) {
    if *x == 0.0 && *y == 0.0 && *z == 0.0 {
        return;
    }

    let inverse = 1.0 / (*x * *x + *y * *y + *z * *z).sqrt();
    *x *= inverse;
    *y *= inverse;
    *z *= inverse;
}

/// Converts one orientation basis to a unit quaternion.
fn to_quaternion(basis: BodyBasis) -> BodyQuaternion {
    let trace = basis.x_axis.x + basis.y_axis.y + basis.z_axis.z;

    if trace > 0.0 {
        positive_trace_quaternion(basis, trace)
    } else {
        negative_trace_quaternion(basis)
    }
}

/// Converts a positive-trace orientation basis to its unit quaternion.
fn positive_trace_quaternion(basis: BodyBasis, trace: f32) -> BodyQuaternion {
    let scale = (trace + 1.0).sqrt();
    let w = scale * 0.5;
    let factor = 0.5 / scale;

    BodyQuaternion {
        x: -((basis.z_axis.y - basis.y_axis.z) * factor),
        y: -((basis.x_axis.z - basis.z_axis.x) * factor),
        z: -((basis.y_axis.x - basis.x_axis.y) * factor),
        w,
    }
}

/// Converts a non-positive-trace orientation basis to its unit quaternion.
fn negative_trace_quaternion(basis: BodyBasis) -> BodyQuaternion {
    let m = [
        basis.x_axis.x,
        basis.y_axis.x,
        basis.z_axis.x,
        basis.x_axis.y,
        basis.y_axis.y,
        basis.z_axis.y,
        basis.x_axis.z,
        basis.y_axis.z,
        basis.z_axis.z,
    ];
    let mut index = if m[4] > m[0] { 1 } else { 0 };

    if m[8] > m[4 * index] {
        index = 2;
    }

    let next_axis = [1_usize, 2, 0];
    let second = next_axis[index];
    let third = next_axis[second];
    let mut q = [0.0_f32; 3];
    let mut root = (m[4 * index] - m[4 * second] - m[4 * third] + 1.0).sqrt();

    q[index] = root * 0.5;

    if root != 0.0 {
        root = 0.5 / root;
    }

    q[second] = (m[3 * second + index] + m[3 * index + second]) * root;
    q[third] = (m[3 * third + index] + m[3 * index + third]) * root;

    let w = -((m[3 * second + third] - m[3 * third + second]) * root);

    BodyQuaternion {
        x: q[0],
        y: q[1],
        z: q[2],
        w,
    }
}

/// Advances one orientation quaternion by the recovered angular update.
fn advance_quaternion(quaternion: BodyQuaternion, spin: AngularVelocity) -> BodyQuaternion {
    let BodyQuaternion {
        mut x,
        mut y,
        mut z,
        w,
    } = quaternion;
    let a = spin.x * 0.5;
    let b = spin.y * 0.5;
    let c = spin.z * 0.5;
    let t1 = (c - b) * (y - z);
    let t2 = (z + y) * -a;
    let t3 = (c + b) * (w - x);
    let t4 = (c + a) * (y + x);
    let t5 = (w - z) * b;
    let t6 = (z + w) * -b;
    let sum = t6 + t5 + t4;
    let t7 = ((c - a) * (x - y) + sum) * 0.5;
    let dw = (x + w) * a + t7 - sum;
    let d1 = t7 + t2 - t6;
    let d2 = t7 + t3 - t5;
    let d3 = t7 + t1 - t4;

    x = dw + x;
    y = d1 + y;
    z = d2 + z;

    let mut next_w = d3 + w;

    normalise_quaternion(&mut x, &mut y, &mut z, &mut next_w);
    normalise_quaternion(&mut x, &mut y, &mut z, &mut next_w);

    BodyQuaternion { x, y, z, w: next_w }
}

/// Normalises one quaternion component set in place.
fn normalise_quaternion(x: &mut f32, y: &mut f32, z: &mut f32, w: &mut f32) {
    let length = (*z * *z + *y * *y + *x * *x + *w * *w).sqrt();
    let inverse = 1.0 / length;

    *x *= inverse;
    *y *= inverse;
    *z *= inverse;
    *w *= inverse;
}

/// Converts a unit quaternion into an orientation basis.
fn to_basis(quaternion: BodyQuaternion) -> BodyBasis {
    let BodyQuaternion { x, y, z, w } = quaternion;
    let xx = 2.0 * x * x;
    let xy = 2.0 * y * x;
    let xz = 2.0 * z * x;
    let xw = 2.0 * x * w;
    let yy = 2.0 * y * y;
    let yz = 2.0 * z * y;
    let yw = 2.0 * y * w;
    let zz = 2.0 * z * z;
    let zw = 2.0 * w * z;
    let one_less_xx = 1.0 - xx;

    BodyBasis {
        x_axis: BasisAxis {
            x: 1.0 - yy - zz,
            y: zw + xy,
            z: xz - yw,
        },
        y_axis: BasisAxis {
            x: xy - zw,
            y: one_less_xx - zz,
            z: yz + xw,
        },
        z_axis: BasisAxis {
            x: yw + xz,
            y: yz - xw,
            z: one_less_xx - yy,
        },
    }
}

/// Approximate vector length used by the recovered rigid body.
fn approx_length(v: LinearVelocity) -> f32 {
    let x = v.x.abs();
    let y = v.y.abs();
    let z = v.z.abs();
    let (hi, mid, lo) = if x > y && x > z {
        (x, y.max(z), y.min(z))
    } else if y > z {
        (y, x.max(z), x.min(z))
    } else {
        (z, x.max(y), x.min(y))
    };

    hi + lo * 0.317_837_24 + mid * 0.414_213_57
}

/// Normalises one surface normal or leaves zero unchanged.
fn normalise(v: SurfaceNormal) -> SurfaceNormal {
    if v.x == 0.0 && v.y == 0.0 && v.z == 0.0 {
        return v;
    }

    let inverse = 1.0 / (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();

    SurfaceNormal {
        x: v.x * inverse,
        y: v.y * inverse,
        z: v.z * inverse,
    }
}
