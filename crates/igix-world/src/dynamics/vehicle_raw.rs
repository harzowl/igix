//! Raw-coordinate vehicle task simulation matching the retail 30 Hz callbacks.

use igix_gameplay::player::{CollisionWorld, WorldVector};

use super::raw_rigid_body::{
    POSITION_SPEED_THRESHOLD, RAW_UNITS_PER_METRE, RawForceSource, RawPoint, RawRigidBody,
    RawRotation, RawVec3,
};
use super::vehicle_runtime::{
    VehicleDescriptor, VehicleKind, VehicleRotorConfig, VehicleWheel, VehicleWheelPhysicsConfig,
};

/// Retail gravity used by every aircraft physics step.
const RAW_GRAVITY: f32 = 44.600_887;

/// Retail gravity literal passed by the car physics callback.
const CAR_GRAVITY: f32 = 44.601;

/// Throttle fraction switching aircraft thrust ramps to the high step.
const AIRCRAFT_HIGH_THROTTLE: f32 = 0.8;

/// Threshold below which an idle throttle snaps to zero.
const IDLE_THROTTLE: f32 = 0.001;

/// Heli vertical control force factor.
const HELI_VERTICAL_FACTOR: f32 = -0.8;

/// Heli yaw control force factor.
const HELI_YAW_FACTOR: f32 = 0.08;

/// Heli banking angle scale.
const HELI_BANK_SCALE: f32 = 0.7;

/// Heli banking degree-to-radian half-step factor.
const HELI_BANK_RADIANS: f32 = 0.000_290_888_22;

/// Heli rotor secondary force scale.
const HELI_ROTOR_SECONDARY_FORCE: f32 = 2.5;

/// Heli rotor main force vertical application point in raw units.
const HELI_ROTOR_POINT_Y: f32 = 8192.0;

/// Heli vertical control force application point in raw units.
const HELI_VERTICAL_POINT_Z: f32 = 819.2;

/// Heli lateral control force application point in raw units.
const HELI_LATERAL_POINT_Z: f32 = 409.6;

/// Heli yaw control force application point in raw units.
const HELI_YAW_POINT_Y: f32 = 12_288.0;

/// Conversion from accumulated rotor spin to display blade angle.
const ROTOR_DISPLAY_ANGLE_SCALE: f32 = 21.362_831;

/// Rotor tilt contribution from vertical body velocity.
const ROTOR_TILT_VELOCITY_SCALE: f32 = 0.026_367_188;

/// Rotor tilt denominator scale from the owner physics header value.
const ROTOR_TILT_OWNER_SCALE: f32 = 0.4;

/// Lowest clamped rotor display throttle complement.
const ROTOR_TILT_MIN_COMPLEMENT: f32 = -0.1;

/// Highest clamped rotor display throttle complement.
const ROTOR_TILT_MAX_COMPLEMENT: f32 = 1.0;

/// Distributed force scale used by vehicle headers.
const DISTRIBUTED_FORCE_SCALE: f32 = 0.000_327;

/// Plane distributed force scale matching the retail constant.
const PLANE_DISTRIBUTED_SCALE: f32 = 0.000_327;

/// Plane initial speed factor from leading physics value.
const PLANE_INITIAL_SPEED_FACTOR: f32 = 30.340_74;

/// Plane speed-ratio conversion factor.
const PLANE_SPEED_RATIO_FACTOR: f32 = 37.925_926;

/// Plane control surface scale to radians.
const PLANE_CONTROL_RADIANS: f32 = 0.008_726_646;

/// Plane tilt limit degrees-to-radians factor.
const PLANE_ANGLE_FACTOR: f32 = 0.008_726_646;

/// Plane catapult force per model mass.
const PLANE_CATAPULT_FORCE: f32 = 6489.429;

/// Plane throttle force application point in raw units.
const PLANE_THRUST_POINT_Y: f32 = 40_960.0;

/// Plane air damping base.
const PLANE_DAMPING_BASE: f32 = 0.995;

/// Plane air damping speed slope.
const PLANE_DAMPING_SLOPE: f32 = 0.000_83;

/// Plane contact speed threshold enabling flight controls.
const PLANE_CONTACT_SPEED: f32 = 10.0;

/// Plane distributed-force speed threshold while grounded.
const PLANE_DRAG_SPEED: f32 = 1_137.777_8;

/// Plane grounded throttle reduction offset.
const PLANE_GROUNDED_THROTTLE_OFFSET: f32 = 0.6;

/// Car throttle/steering idle cutoff magnitude.
const CAR_THROTTLE_CUTOFF: f32 = 0.01;

/// Car brake throttle multiplier per contacting wheel.
const CAR_BRAKE_THROTTLE_SCALE: f32 = 0.95;

/// Car driven wheel count minimum divisor guard.
const CAR_CONTACT_FORCE_FACTOR: f32 = 0.1;

/// Car contact force slope used when tangential speed exceeds the threshold.
const CAR_CONTACT_NORMAL_FACTOR: f32 = 0.24;

/// Car contact transition speed multiplier.
const CAR_CONTACT_SPEED_FACTOR: f32 = 4.0;

/// Car contact depth smoothing factor.
const CAR_DEPTH_SMOOTHING: f32 = 0.95;

/// Car contact depth blend remainder.
const CAR_DEPTH_BLEND: f32 = 0.05;

/// Car hard contact depth force factor constant.
const CAR_HARD_CONTACT_FACTOR: f32 = 2.0;

/// Reciprocal raw units per metre used in contact normal falloff.
const CAR_RAW_RECIPROCAL: f32 = 0.000_244_140_63;

/// Car wheel suspension contact point z offset in raw units.
const CAR_WHEEL_CONTACT_OFFSET_Z: f32 = 1638.4;

/// Car contact depth update threshold.
const CAR_CONTACT_DEPTH_EPSILON: f32 = 0.001;

/// Raw probe start offset above each wheel anchor.
const CAR_PROBE_START_ABOVE: f64 = 4096.0;

/// Raw probe end offset below each wheel anchor.
const CAR_PROBE_END_BELOW: f64 = 2048.0;

/// Car velocity damping scale.
const CAR_VELOCITY_SCALE: f32 = 0.97;

/// Car angular damping scale.
const CAR_ANGULAR_SCALE: f32 = 0.9;

/// Heli-plane angular damping scale.
const AIRCRAFT_ANGULAR_SCALE: f32 = 0.92;

/// One loaded vehicle physics configuration in raw coordinates.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawVehicleConfig {
    /// Body shape, mass and spawned option latches.
    body: RawBodyConfig,

    /// Shared scaling, damping and ramp tuning.
    handling: RawHandlingConfig,

    /// Authored spawn pose, velocity and thrust.
    initial: RawInitialConfig,

    /// Distributed force sources in raw model-local coordinates.
    sources: Vec<RawForceSource>,

    /// Loaded rotor configurations.
    rotors: Vec<VehicleRotorConfig>,

    /// Loaded car wheel entries.
    wheels: Vec<RawWheelConfig>,

    /// Loaded wheel physics configurations.
    wheel_physics: Vec<VehicleWheelPhysicsConfig>,

    /// Car-specific drive steering flag.
    car: RawCarConfig,
}

/// Body dimensions, mass, leading tuning and authored option latches.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawBodyConfig {
    /// Authored box dimensions in raw units.
    dimensions: RawVec3,

    /// Authored body mass.
    mass: f32,

    /// Leading header value (helicopter health or plane speed factor).
    leading: f32,

    /// Whether Force Z physics clamping is active.
    force_z: bool,

    /// Whether initial plane gear is deployed.
    gear: bool,

    /// Whether initial plane canopy is open.
    canopy: bool,

    /// Whether body collision detection is enabled.
    collision_detection: bool,
}

/// Shared aircraft and car handling tuning loaded from physics data.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawHandlingConfig {
    /// First air/control scale.
    first_scale: f32,

    /// Second air/control scale.
    second_scale: f32,

    /// Third air/control scale.
    third_scale: f32,

    /// First control response damping.
    first_damping: f32,

    /// Second control response damping.
    second_damping: f32,

    /// Third control response damping.
    third_damping: f32,

    /// Car drive force tuning.
    drive_force: f32,

    /// Aircraft high-throttle ramp step.
    high_thrust: f32,

    /// Aircraft low-throttle ramp step.
    low_thrust: f32,

    /// Aircraft maximum speed ratio scale.
    speed_scale: f32,
}

/// Authored vehicle spawn pose, local velocity and original thrust.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawInitialConfig {
    /// Authored initial position in raw world coordinates.
    position: RawPoint,

    /// Authored initial rotation in raw coordinates.
    rotation: RawRotation,

    /// Authored initial velocity in raw local coordinates.
    speed: RawVec3,

    /// Authored original thrust value.
    original_thrust: f32,
}

/// Car-specific configuration bits consumed by wheel drive forces.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawCarConfig {
    /// Whether wheel steering scales drive force.
    steer_scales_drive: bool,
}

/// One decoded car wheel entry in raw vehicle coordinates.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawWheelConfig {
    /// Whether the wheel steers.
    steering: bool,

    /// Whether the wheel is driven.
    driven: bool,

    /// Maximum steering angle in degrees.
    max_steer_degrees: f32,

    /// Physics node/slot index.
    node_index: i32,

    /// Downward probe range in raw units.
    probe_range: f32,

    /// Contact support stiffness.
    support_stiffness: f32,

    /// Raw model-local wheel anchor.
    local_position: Option<RawVec3>,

    /// Primary longitudinal contact scale.
    primary_scale: f32,

    /// Secondary lateral contact scale.
    secondary_scale: f32,

    /// Attachment side flag for steering bias.
    attachment_side: i32,
}

impl RawVehicleConfig {
    /// Builds the raw runtime configuration from one loaded descriptor.
    fn from_descriptor(descriptor: &VehicleDescriptor) -> Self {
        let physics = &descriptor.physics;
        let details = &physics.details;
        let dims = details.dimensions;
        let fallback = 1.0_f32;
        let dimensions = RawVec3::new(
            positive_or(dims.x, fallback),
            positive_or(dims.y, fallback),
            positive_or(dims.z, fallback),
        );

        Self {
            body: RawBodyConfig {
                dimensions,
                mass: positive_or(physics.mass, 1.0),
                leading: details.tuning.leading_tuning,
                force_z: descriptor.options.force_z,
                gear: descriptor.options.gear,
                canopy: descriptor.options.canopy,
                collision_detection: descriptor.options.collision_detection,
            },
            handling: RawHandlingConfig {
                first_scale: details.aero.vertical_scale,
                second_scale: details.aero.lateral_scale,
                third_scale: details.aero.yaw_scale,
                first_damping: details.tuning.steering_damping,
                second_damping: details.tuning.control_damping_second,
                third_damping: details.tuning.control_damping_third,
                drive_force: physics.engine_force,
                high_thrust: physics.thrust_up,
                low_thrust: physics.thrust_down,
                speed_scale: details.aero.max_speed_raw,
            },
            initial: RawInitialConfig {
                position: RawPoint::from_render(descriptor.initial.translation),
                rotation: RawRotation::from_scene_rotation(descriptor.initial.rotation),
                speed: RawVec3::new(
                    descriptor.initial_speed.x,
                    descriptor.initial_speed.y,
                    descriptor.initial_speed.z,
                ),
                original_thrust: descriptor.original_thrust,
            },
            sources: decode_force_sources(&details.force_sources),
            rotors: details.rotors.clone(),
            wheels: decode_wheels(&details.wheels, details.car.suspension_offset_metres),
            wheel_physics: details.wheel_physics.clone(),
            car: RawCarConfig {
                steer_scales_drive: details.car.steer_scales_drive,
            },
        }
    }

    /// Builds the retail box inertia body for this configuration.
    fn new_body(&self) -> RawRigidBody {
        let scale = RAW_UNITS_PER_METRE as f32;

        RawRigidBody::vehicle_box(
            self.body.mass,
            self.body.dimensions.x * scale,
            self.body.dimensions.y * scale,
            self.body.dimensions.z * scale,
        )
    }
}

/// Returns a positive value or the supplied fallback.
fn positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Converts decoded force sources into raw runtime records.
fn decode_force_sources(
    sources: &[super::vehicle_runtime::VehicleForceSource],
) -> Vec<RawForceSource> {
    sources
        .iter()
        .map(|source| RawForceSource {
            strength: source.magnitude,
            direction: RawVec3::new(source.direction.x, source.direction.y, source.direction.z),
            position: RawVec3::new(source.position.x, source.position.y, source.position.z),
        })
        .collect()
}

/// Converts decoded wheels into raw runtime records.
fn decode_wheels(wheels: &[VehicleWheel], suspension_metres: f32) -> Vec<RawWheelConfig> {
    wheels
        .iter()
        .map(|wheel| RawWheelConfig {
            steering: wheel.steering,
            driven: wheel.driven,
            max_steer_degrees: wheel.max_steer_degrees,
            node_index: wheel.node_index,
            probe_range: wheel.probe_range_metres * RAW_UNITS_PER_METRE as f32,
            support_stiffness: wheel.support_stiffness,
            local_position: wheel.local_position.map(|anchor| {
                let raw = RawPoint::from_render(anchor);
                let offset = f64::from(suspension_metres) * RAW_UNITS_PER_METRE;

                RawVec3::new(raw.x as f32, raw.y as f32, (raw.z - offset) as f32)
            }),
            primary_scale: wheel.primary_scale,
            secondary_scale: wheel.secondary_scale,
            attachment_side: wheel.attachment_side,
        })
        .collect()
}

/// Smoothed aircraft control channels exposed to attached control surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct VehicleControlCurrent {
    /// First smoothed control channel.
    pub(super) first: f32,

    /// Second smoothed control channel.
    pub(super) second: f32,

    /// Third smoothed control channel.
    pub(super) third: f32,
}

/// Mutable raw state for one vehicle task.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct VehicleRawState {
    /// Immutable raw configuration built from the descriptor.
    config: RawVehicleConfig,

    /// Current and previous raw pose snapshots.
    pose: RawPose,

    /// Current rigid-body state.
    body: RawRigidBody,

    /// Smoothed throttle, control channels and active contact count.
    flight: RawFlightState,

    /// Per-rotor accumulated spin displacement.
    rotors: RawRotorState,

    /// Per-wheel accumulated display motion state.
    wheels: RawWheelState,

    /// Car steering and brake latches.
    car_control: RawCarControl,

    /// Car wheel probe and contact histories.
    car_contacts: RawCarContacts,

    /// Plane control and event latches.
    plane_controls: RawPlaneControls,

    /// Plane distributed force records and base strengths.
    plane_forces: RawPlaneForces,
}

/// Current and previous raw world poses for interpolation.
#[derive(Debug, Clone, PartialEq)]
struct RawPose {
    /// Current raw world position relative to the mission origin.
    position: RawPoint,

    /// Current raw orientation matrix.
    rotation: RawRotation,

    /// Previous tick raw position.
    previous_position: RawPoint,

    /// Previous tick raw orientation.
    previous_rotation: RawRotation,
}

/// Shared vehicle throttle, control smoothing and contact state.
#[derive(Debug, Clone, PartialEq)]
struct RawFlightState {
    /// Current smoothed throttle.
    throttle: f32,

    /// Held throttle target.
    target_throttle: f32,

    /// Current smoothed attitude/steering channels.
    control_current: RawVec3,

    /// Authored control targets.
    control_target: RawVec3,

    /// Active collision contact count used by aircraft control gating.
    active_contact_count: i32,
}

/// Per-rotor accumulated display spin state.
#[derive(Debug, Clone, PartialEq)]
struct RawRotorState {
    /// Accumulated spin displacement per loaded rotor entry.
    spins: Vec<f32>,
}

/// Per-wheel accumulated display rotation, speed, steering and suspension state.
#[derive(Debug, Clone, PartialEq, Default)]
struct RawWheelState {
    /// Accumulated rolling angle per loaded wheel entry in radians.
    angles: Vec<f32>,

    /// Smoothed angular rolling speed per wheel entry in radians per tick.
    speeds: Vec<f32>,

    /// Current steering angle per wheel entry in radians.
    steer_angles: Vec<f32>,

    /// Vertical suspension height offset per wheel entry in metres.
    heights: Vec<f32>,
}

impl RawWheelState {
    /// Builds zeroed wheel state for one loaded vehicle.
    fn for_count(count: usize) -> Self {
        Self {
            angles: vec![0.0; count],
            speeds: vec![0.0; count],
            steer_angles: vec![0.0; count],
            heights: vec![0.0; count],
        }
    }
}

/// Car current steering channels and brake latch.
#[derive(Debug, Clone, PartialEq)]
struct RawCarControl {
    /// Current smoothed steering channel.
    steering_current: f32,

    /// Authored steering target.
    steering_target: f32,

    /// Brake latch.
    brake: bool,
}

/// Car per-entry collision probe and contact state.
#[derive(Debug, Clone, PartialEq)]
struct RawCarContacts {
    /// Per-entry collision probe enabled flags.
    enabled: Vec<bool>,

    /// Per-entry collision contact flags.
    contact: Vec<bool>,

    /// Per-entry contact normal in raw coordinates.
    normal: Vec<RawVec3>,

    /// Per-entry contact point in raw local coordinates.
    point: Vec<RawVec3>,

    /// Per-slot contact depth smoothing history.
    slot_depth: Vec<f32>,

    /// Per-slot ground-contact flags.
    slot_grounded: Vec<bool>,
}

/// Plane canopy, gear, brake, catapult and Force Z event latches.
#[derive(Debug, Clone, PartialEq)]
struct RawPlaneControls {
    /// Canopy latch.
    canopy: bool,

    /// Gear latch.
    gear: bool,

    /// Brake latch.
    brake: bool,

    /// Catapult latch.
    catapult: bool,

    /// Plane Force Z event latch.
    force_z: bool,
}

/// Plane source records and saved base strengths.
#[derive(Debug, Clone, PartialEq)]
struct RawPlaneForces {
    /// Source array specialized by `InitializePlaneControlHandles`.
    sources: Vec<RawForceSource>,

    /// Base strength of source record one.
    rec1_strength: f32,

    /// Base strength of source record two.
    rec2_strength: f32,

    /// Initial strength of derived source record three.
    rec3_strength: f32,

    /// Initial strength of derived source record four.
    rec4_strength: f32,

    /// Base forced lift/control direction from record two.
    base_direction: RawVec3,
}

impl VehicleRawState {
    /// Builds initial raw state from one descriptor.
    pub(super) fn new(descriptor: &VehicleDescriptor) -> Self {
        let config = RawVehicleConfig::from_descriptor(descriptor);
        let position = config.initial.position;
        let rotation = config.initial.rotation;
        let wheel_count = config.wheels.len();
        let slot_count = config
            .wheels
            .iter()
            .filter(|wheel| wheel.node_index >= 0)
            .map(|wheel| wheel.node_index as usize + 1)
            .max()
            .unwrap_or(0);
        let plane_sources = build_plane_sources(&config.sources);
        let plane_base_direction = config
            .sources
            .get(2)
            .map(|source| source.direction)
            .unwrap_or_default();
        let body = config.new_body();
        let thrust = config.initial.original_thrust;

        Self {
            pose: RawPose {
                position,
                rotation,
                previous_position: position,
                previous_rotation: rotation,
            },
            body,
            flight: RawFlightState {
                throttle: thrust,
                target_throttle: thrust,
                control_current: RawVec3::ZERO,
                control_target: RawVec3::ZERO,
                active_contact_count: 0,
            },
            rotors: RawRotorState {
                spins: vec![0.0; config.rotors.len()],
            },
            wheels: RawWheelState::for_count(config.wheel_physics.len()),
            car_control: RawCarControl {
                steering_current: 0.0,
                steering_target: 0.0,
                brake: false,
            },
            car_contacts: RawCarContacts {
                enabled: (0..wheel_count)
                    .map(|index| config.wheels[index].node_index >= 0)
                    .collect(),
                contact: vec![false; wheel_count],
                normal: vec![RawVec3::ZERO; wheel_count],
                point: vec![RawVec3::ZERO; wheel_count],
                slot_depth: vec![0.0; slot_count],
                slot_grounded: vec![false; slot_count],
            },
            plane_controls: RawPlaneControls {
                canopy: config.body.canopy,
                gear: config.body.gear,
                brake: false,
                catapult: false,
                force_z: config.body.force_z,
            },
            plane_forces: RawPlaneForces {
                sources: plane_sources,
                rec1_strength: config.sources.get(1).map_or(0.0, |s| s.strength),
                rec2_strength: config.sources.get(2).map_or(0.0, |s| s.strength),
                rec3_strength: config.sources.get(2).map_or(0.0, |s| s.strength * 0.5),
                rec4_strength: config.sources.get(2).map_or(0.0, |s| s.strength * 0.5),
                base_direction: plane_base_direction,
            },
            config,
        }
    }

    /// Returns the current render-local position.
    pub(super) fn position(&self) -> igix_core::RenderPosition {
        self.pose.position.to_render()
    }

    /// Returns the current render-local rotation.
    pub(super) fn scene_rotation(&self) -> crate::geometry::SceneRotation {
        self.pose.rotation.to_scene_rotation()
    }

    /// Returns the previous render-local position.
    pub(super) fn previous_position(&self) -> igix_core::RenderPosition {
        self.pose.previous_position.to_render()
    }

    /// Returns the previous render-local rotation.
    pub(super) fn previous_scene_rotation(&self) -> crate::geometry::SceneRotation {
        self.pose.previous_rotation.to_scene_rotation()
    }

    /// Returns the accumulated display spin for one loaded rotor entry.
    #[cfg(test)]
    pub(super) fn rotor_spin(&self, rotor_index: usize) -> f32 {
        self.rotors.spins.get(rotor_index).copied().unwrap_or(0.0)
    }

    /// Returns the current smoothed throttle value.
    pub(super) fn throttle(&self) -> f32 {
        self.flight.throttle
    }

    /// Returns the held throttle target.
    pub(super) fn target_throttle(&self) -> f32 {
        self.flight.target_throttle
    }

    /// Returns linear speed converted to metres per second.
    pub(super) fn speed_metres_per_second(&self) -> f32 {
        self.body.speed * 30.0 / RAW_UNITS_PER_METRE as f32
    }

    /// Returns whether the car brake latch is active.
    pub(super) fn brake(&self) -> bool {
        self.car_control.brake
    }

    /// Returns the plane canopy latch.
    pub(super) fn canopy(&self) -> bool {
        self.plane_controls.canopy
    }

    /// Returns the plane gear latch.
    pub(super) fn gear(&self) -> bool {
        self.plane_controls.gear
    }

    /// Returns the plane catapult latch.
    pub(super) fn catapult(&self) -> bool {
        self.plane_controls.catapult
    }

    /// Returns the Force Z control latch.
    pub(super) fn force_z(&self) -> bool {
        self.plane_controls.force_z
    }

    /// Returns the current smoothed aircraft control channels.
    pub(super) fn control_current(&self) -> VehicleControlCurrent {
        VehicleControlCurrent {
            first: self.flight.control_current.x,
            second: self.flight.control_current.y,
            third: self.flight.control_current.z,
        }
    }

    /// Returns how many display copies one loaded rotor emits.
    pub(super) fn rotor_copy_count(&self, rotor_index: usize) -> usize {
        self.config.rotors.get(rotor_index).map_or(1, |rotor| {
            usize::try_from(rotor.blade_count.max(1)).unwrap_or(1)
        })
    }

    /// Computes one rotor display copy orientation from loaded retail state.
    pub(super) fn rotor_rotation(
        &self,
        rotor_index: usize,
        base_rotation: crate::geometry::SceneRotation,
        copy_index: usize,
    ) -> crate::geometry::SceneRotation {
        let Some(rotor) = self.config.rotors.get(rotor_index) else {
            return base_rotation;
        };
        let spin = self.rotors.spins.get(rotor_index).copied().unwrap_or(0.0);
        let complement = (1.0 - self.flight.throttle)
            .clamp(ROTOR_TILT_MIN_COMPLEMENT, ROTOR_TILT_MAX_COMPLEMENT);
        let up = self.pose.rotation.third_axis();
        let denominator = self.config.body.leading * ROTOR_TILT_OWNER_SCALE;
        let velocity_term = if denominator == 0.0 {
            0.0
        } else {
            up.dot(self.body.velocity) * ROTOR_TILT_VELOCITY_SCALE * rotor.tilt_limit / denominator
        };
        let tilt = (-(complement * rotor.tilt_limit) - velocity_term)
            .clamp(-rotor.tilt_limit, rotor.tilt_limit);
        let base_angle = spin * ROTOR_DISPLAY_ANGLE_SCALE
            + copy_index as f32 * rotor.blade_speed * self.flight.throttle;
        let base = RawRotation::from_scene_rotation(base_rotation);

        base.multiply(RawRotation::rotation_x(base_angle))
            .multiply(RawRotation::rotation_z(tilt))
            .to_scene_rotation()
    }

    /// Returns one wheel's current display height offset in metres.
    pub(super) fn wheel_height_offset_at(&self, wheel_index: usize) -> f32 {
        self.wheels.heights.get(wheel_index).copied().unwrap_or(0.0)
    }

    /// Returns one wheel's local spin and steering rotation.
    pub(super) fn wheel_local_rotation(
        &self,
        wheel_index: usize,
    ) -> crate::geometry::SceneRotation {
        let spin = self.wheels.angles.get(wheel_index).copied().unwrap_or(0.0);
        let steer = self
            .wheels
            .steer_angles
            .get(wheel_index)
            .copied()
            .unwrap_or(0.0);

        crate::geometry::SceneRotation::from_raw_angles(igix_mission::OrientationAngles {
            first: spin,
            second: 0.0,
            third: steer,
        })
    }

    /// Copies the current pose into the previous interpolation snapshot.
    pub(super) fn begin_tick(&mut self) {
        self.pose.previous_position = self.pose.position;
        self.pose.previous_rotation = self.pose.rotation;
    }

    /// Applies one AnimTask handler dispatch and returns whether physics stepped.
    pub(super) fn dispatch(
        &mut self,
        kind: VehicleKind,
        parameters: &[f32],
        dispatch_count: u64,
        collision: &CollisionWorld,
    ) -> bool {
        self.apply_channels(kind, parameters);

        if dispatch_count == 0 {
            self.reset_handler(kind);

            return false;
        }

        match kind {
            VehicleKind::Heli => self.step_heli(),
            VehicleKind::Car => self.step_car(collision),
            VehicleKind::Plane => self.step_plane(),
        }

        true
    }

    /// Applies handler-top parameter reads shared by every dispatch.
    fn apply_channels(&mut self, kind: VehicleKind, parameters: &[f32]) {
        let value = |slot: usize| parameters.get(slot).copied().unwrap_or(0.0);
        let throttle_slot = if kind == VehicleKind::Car { 1 } else { 3 };
        let throttle = value(throttle_slot);

        if throttle != -1.0 {
            self.flight.target_throttle = throttle;
        }

        match kind {
            VehicleKind::Heli => {
                self.flight.control_target = RawVec3::new(value(0), value(1), value(2));
            }
            VehicleKind::Car => {
                self.car_control.steering_target = value(0);
                self.car_control.brake = value(3) != -1.0;
            }
            VehicleKind::Plane => self.apply_plane_channels(&value),
        }
    }

    /// Applies plane-only toggle and latch parameter channels.
    fn apply_plane_channels(&mut self, value: &impl Fn(usize) -> f32) {
        self.flight.control_target = RawVec3::new(value(0), value(1), value(2));

        if value(5) != -1.0 && (value(5) as i32) & 1 != 0 {
            self.plane_controls.canopy = !self.plane_controls.canopy;
        }

        if value(6) != -1.0 && (value(6) as i32) & 1 != 0 {
            self.plane_controls.gear = !self.plane_controls.gear;
        }

        self.plane_controls.brake = value(7) != -1.0;
        self.plane_controls.catapult = value(8) != -1.0;

        if value(9) != -1.0 {
            self.plane_controls.force_z = !self.plane_controls.force_z;
        }
    }

    /// Resets the target task state on dispatch count zero.
    fn reset_handler(&mut self, kind: VehicleKind) {
        self.pose.position = self.config.initial.position;
        self.pose.rotation = self.config.initial.rotation;
        self.body = self.config.new_body();
        self.pose.previous_position = self.pose.position;
        self.pose.previous_rotation = self.pose.rotation;
        self.flight.active_contact_count = 0;
        self.flight.control_current = RawVec3::ZERO;
        self.flight.control_target = RawVec3::ZERO;
        self.rotors.spins.fill(0.0);
        self.wheels = RawWheelState::for_count(self.config.wheel_physics.len());

        match kind {
            VehicleKind::Heli => self.reset_heli(),
            VehicleKind::Car => self.reset_car(),
            VehicleKind::Plane => self.reset_plane(),
        }
    }

    /// Resets helicopter throttle, control targets and authored velocity.
    fn reset_heli(&mut self) {
        self.flight.throttle = self.config.initial.original_thrust;
        self.flight.target_throttle = self.config.initial.original_thrust;
        self.body.velocity = self.pose.rotation.mul_vec(self.config.initial.speed);
        self.body.update_velocity();
    }

    /// Resets car steering, throttle and per-wheel contact history.
    fn reset_car(&mut self) {
        self.flight.throttle = self.config.initial.original_thrust;
        self.flight.target_throttle = self.config.initial.original_thrust;
        self.car_control.steering_current = 0.0;
        self.car_control.steering_target = 0.0;
        self.car_contacts.contact.fill(false);
        self.car_contacts.normal.fill(RawVec3::ZERO);
        self.car_contacts.point.fill(RawVec3::ZERO);
        self.car_contacts.slot_depth.fill(0.0);
        self.car_contacts.slot_grounded.fill(false);
    }

    /// Resets plane state, thrust, control targets and initial speed.
    fn reset_plane(&mut self) {
        self.flight.throttle = self.config.initial.original_thrust;
        self.flight.target_throttle = self.config.initial.original_thrust;
        self.plane_controls.canopy = self.config.body.canopy;
        self.plane_controls.gear = self.config.body.gear;
        self.plane_controls.brake = false;
        self.plane_controls.catapult = false;
        self.plane_controls.force_z = false;
        self.plane_forces.sources = build_plane_sources(&self.config.sources);

        if self.config.initial.speed == RawVec3::ZERO {
            let value =
                self.flight.throttle * self.config.body.leading * PLANE_INITIAL_SPEED_FACTOR;
            let forward = self.pose.rotation.second_axis();

            self.body.velocity = forward.scale(value);
        } else {
            self.body.velocity = self.config.initial.speed;
        }

        self.body.update_velocity();
    }

    /// Runs one helicopter physics tick.
    fn step_heli(&mut self) {
        self.apply_rotor_forces();
        self.ramp_heli_throttle();
        self.smooth_air_controls(1.0);
        self.apply_heli_control_forces();
        self.apply_heli_banking();
        self.apply_heli_distributed_force();
        self.step_physics(RAW_GRAVITY, 1.0, AIRCRAFT_ANGULAR_SCALE, false);
    }

    /// Applies every loaded rotor force and advances rotor spin.
    fn apply_rotor_forces(&mut self) {
        let throttle = self.flight.throttle;
        let owner_mass = self.config.body.mass;
        let speed = owner_mass * throttle * RAW_GRAVITY;
        let rotation = self.pose.rotation;

        for (index, rotor) in self.config.rotors.iter().enumerate() {
            if rotor.main_force && speed != 0.0 {
                let direction = RawVec3::in_xy(rotation.first_row.y, rotation.second_row.y);
                let axis = rotation.third_axis();
                let angle = vector_angle(direction, axis);
                let steering = angle.cos() * speed;

                self.body
                    .append_force(RawVec3::in_yz(steering, speed), RawVec3::ZERO);
            }

            if throttle != 0.0
                && (rotor.tail_force || rotor.main_force)
                && self.flight.active_contact_count == 0
            {
                let force = if rotor.tail_force {
                    -owner_mass * throttle * HELI_ROTOR_SECONDARY_FORCE
                } else if rotor.main_force {
                    owner_mass * throttle * HELI_ROTOR_SECONDARY_FORCE
                } else {
                    0.0
                };

                self.body.append_force(
                    RawVec3::along_x(force),
                    RawVec3::along_y(HELI_ROTOR_POINT_Y),
                );
            }

            if let Some(spin) = self.rotors.spins.get_mut(index) {
                *spin += rotor.blade_count as f32 * rotor.blade_speed * throttle;
            }
        }
    }

    /// Ramps helicopter throttle toward its target.
    fn ramp_heli_throttle(&mut self) {
        let step = if self.flight.throttle >= AIRCRAFT_HIGH_THROTTLE {
            self.config.handling.high_thrust
        } else {
            self.config.handling.low_thrust
        };

        if self.flight.throttle < self.flight.target_throttle {
            self.flight.throttle = (self.flight.throttle + step).min(self.flight.target_throttle);
        } else if self.flight.throttle > self.flight.target_throttle {
            self.flight.throttle = (self.flight.throttle - step).max(self.flight.target_throttle);
        }

        if self.flight.throttle < IDLE_THROTTLE && self.flight.target_throttle == 0.0 {
            self.flight.throttle = 0.0;
        }
    }

    /// Smooths three aircraft control channels by one tick.
    fn smooth_air_controls(&mut self, scale: f32) {
        let first = self.config.handling.first_damping;
        let second = self.config.handling.second_damping;
        let third = self.config.handling.third_damping;
        let target = self.flight.control_target;

        self.flight.control_current = RawVec3::new(
            (first * self.flight.control_current.x + (1.0 - first) * target.x) * scale,
            (second * self.flight.control_current.y + (1.0 - second) * target.y) * scale,
            (third * self.flight.control_current.z + (1.0 - third) * target.z) * scale,
        );
    }

    /// Returns whether current flight controls may apply at the given ground speed.
    fn flight_controls_ready(&self, contact_speed_ok: bool) -> bool {
        self.flight.control_current != RawVec3::ZERO
            && (self.flight.active_contact_count == 0 || contact_speed_ok)
    }

    /// Queues helicopter control forces when the body is airborne or moving.
    fn apply_heli_control_forces(&mut self) {
        if !self.flight_controls_ready(self.body.speed > 2.0) {
            return;
        }

        let control = self.flight.control_current;

        let owner_scale = self.config.body.mass;
        let vertical =
            control.x * self.config.handling.first_scale * owner_scale * HELI_VERTICAL_FACTOR;
        let lateral = control.y * self.config.handling.second_scale * owner_scale;
        let yaw = control.z
            * self.config.handling.third_scale
            * self.flight.throttle
            * owner_scale
            * HELI_YAW_FACTOR;

        self.body.append_force(
            RawVec3::along_y(vertical),
            RawVec3::along_z(HELI_VERTICAL_POINT_Z),
        );
        self.body.append_force(
            RawVec3::along_x(lateral),
            RawVec3::along_z(HELI_LATERAL_POINT_Z),
        );
        self.body
            .append_force(RawVec3::along_x(yaw), RawVec3::along_y(HELI_YAW_POINT_Y));
    }

    /// Applies the retail helicopter banking transform when fast and airborne.
    fn apply_heli_banking(&mut self) {
        if self.flight.active_contact_count != 0 || self.body.speed <= 2.0 {
            return;
        }

        let rotation = self.pose.rotation;
        let first_row_x = rotation.first_row.x;
        let second_row_x = rotation.second_row.x;
        let angle = if first_row_x != 0.0 || second_row_x != 0.0 {
            let inverse = 1.0 / (first_row_x * first_row_x + second_row_x * second_row_x).sqrt();
            let dot = first_row_x * inverse * rotation.first_row.z
                + second_row_x * inverse * rotation.second_row.z;

            if rotation.third_row.z <= 0.0 {
                dot * HELI_BANK_SCALE
            } else {
                dot * -HELI_BANK_SCALE
            }
        } else {
            self.flight.control_current.y
                * self.config.handling.second_scale
                * self.config.body.mass
        };
        let radians = angle * self.config.handling.third_scale * HELI_BANK_RADIANS;
        let bank = RawRotation::rotation_x(radians);

        self.pose.rotation = rotation.multiply(bank);
    }

    /// Queues distributed drag forces for helicopter motion.
    fn apply_heli_distributed_force(&mut self) {
        apply_body_distributed_force(
            &mut self.body,
            self.pose.rotation,
            &self.config.sources,
            DISTRIBUTED_FORCE_SCALE,
        );
    }

    /// Runs one car physics tick.
    fn step_car(&mut self, collision: &CollisionWorld) {
        let throttle_damping = self.config.handling.high_thrust;
        let steering_damping = self.config.handling.third_damping;

        self.flight.throttle = throttle_damping * self.flight.throttle
            + (1.0 - throttle_damping) * self.flight.target_throttle;
        self.car_control.steering_current = self.car_control.steering_current * steering_damping
            + (1.0 - steering_damping) * self.car_control.steering_target;

        if self.flight.target_throttle == 0.0 && self.flight.throttle.abs() < CAR_THROTTLE_CUTOFF {
            self.flight.throttle = 0.0;
        }

        let previous_position = self.pose.position;

        self.resolve_car_contacts(collision);
        self.apply_car_distributed_force();
        self.step_physics(
            CAR_GRAVITY,
            CAR_VELOCITY_SCALE,
            CAR_ANGULAR_SCALE,
            self.config.body.force_z,
        );
        self.update_wheel_motion();
        self.resolve_car_world_collision(previous_position, collision);
    }

    /// Advances loaded wheel rolling, steering and suspension display state.
    fn update_wheel_motion(&mut self) {
        let count = self.config.wheel_physics.len();

        if count == 0 {
            return;
        }

        let driven_count = self
            .config
            .wheels
            .iter()
            .filter(|wheel| wheel.driven)
            .count()
            .max(1) as f32;
        let previous = self.wheels.clone();
        let mut next = RawWheelState::for_count(count);

        for index in 0..count {
            let physics = &self.config.wheel_physics[index];
            let wheel = self.config.wheels.get(index).cloned().unwrap_or_default();
            let travel = self.wheel_travel(index, &wheel, driven_count);
            let radius_raw = physics.spin_radius_metres.max(0.0) * RAW_UNITS_PER_METRE as f32;
            let target_speed = if radius_raw > 0.0 {
                travel / radius_raw
            } else {
                0.0
            };
            let mut speed = previous.speeds[index] * 0.7 + target_speed * 0.3;

            if self.car_control.brake {
                speed = 0.0;
            }

            next.speeds[index] = speed;
            next.angles[index] = previous.angles[index] - speed;
            next.steer_angles[index] = if wheel.steering {
                -(wheel.max_steer_degrees.to_radians() * self.car_control.steering_current)
            } else {
                0.0
            };
            next.heights[index] = self.wheel_height_offset(&wheel, physics);
        }

        self.wheels = next;
    }

    /// Computes one wheel's rolling travel in raw units per tick.
    fn wheel_travel(&self, index: usize, wheel: &RawWheelConfig, driven_count: f32) -> f32 {
        let mut travel = if self
            .car_contacts
            .contact
            .get(index)
            .copied()
            .unwrap_or(false)
        {
            let anchor = wheel.local_position.unwrap_or(RawVec3::ZERO);
            let offset = self.pose.rotation.mul_vec(anchor);
            let magnitude = self.body.point_velocity(offset).length();

            if magnitude < POSITION_SPEED_THRESHOLD {
                0.0
            } else {
                magnitude
            }
        } else if wheel.driven && self.flight.throttle != 0.0 {
            self.flight.throttle * RAW_GRAVITY * self.config.handling.drive_force / driven_count
                * 0.6
        } else {
            0.0
        };

        if self.config.car.steer_scales_drive {
            travel *= self.wheel_steer_scale(index as i32, wheel.attachment_side);
        }

        travel
    }

    /// Computes one wheel's vertical travel clamped by loaded ground-height extent.
    fn wheel_height_offset(
        &self,
        wheel: &RawWheelConfig,
        physics: &VehicleWheelPhysicsConfig,
    ) -> f32 {
        let slot = if wheel.node_index < 0 {
            -10 - wheel.node_index
        } else {
            wheel.node_index
        };

        if slot < 0
            || !self
                .car_contacts
                .slot_grounded
                .get(slot as usize)
                .copied()
                .unwrap_or(false)
        {
            return 0.0;
        }

        let depth = self
            .car_contacts
            .slot_depth
            .get(slot as usize)
            .copied()
            .unwrap_or(0.0)
            .max(0.0);
        let extent = physics.ground_height_extent_metres.max(0.0) * RAW_UNITS_PER_METRE as f32;

        depth.min(extent) / RAW_UNITS_PER_METRE as f32
    }

    /// Blocks car translation through vertical wall surfaces.
    fn resolve_car_world_collision(&mut self, previous: RawPoint, collision: &CollisionWorld) {
        if !self.config.body.collision_detection
            || collision.is_empty()
            || previous == self.pose.position
        {
            return;
        }

        let start = previous.to_render();
        let end = self.pose.position.to_render();
        let Some(hit) = collision.segment_hit(world_vector(start), world_vector(end)) else {
            return;
        };
        let length = world_vector(end).minus(world_vector(start)).length();

        if hit.distance <= 1.0e-9 || hit.distance >= length - 1.0e-4 {
            return;
        }

        if hit.normal.y.abs() < 0.5 {
            self.pose.position = previous;
            self.body.velocity = RawVec3::ZERO;
            self.body.update_velocity();
        }
    }

    /// Probes car wheels and applies suspension, drive and friction forces.
    fn resolve_car_contacts(&mut self, collision: &CollisionWorld) {
        let wheel_count = self.config.wheels.len();
        let mut had_hard_contact = false;

        for entry_index in 0..wheel_count {
            let wheel = self.config.wheels[entry_index].clone();
            let node_index = wheel.node_index;

            if node_index < 0 {
                continue;
            }

            let slot = node_index as usize;

            if slot >= self.car_contacts.slot_grounded.len()
                || !self.car_contacts.enabled[entry_index]
            {
                self.car_contacts.contact[entry_index] = false;
                continue;
            }

            self.car_contacts.slot_grounded[slot] = false;

            let Some(anchor) = wheel.local_position else {
                self.car_contacts.contact[entry_index] = false;
                continue;
            };

            let world = self.wheel_world_position(anchor);
            let probe_start = RawPoint::new(
                world.x,
                world.y,
                world.z + f64::from(wheel.probe_range) + CAR_PROBE_START_ABOVE,
            );
            let probe_end = RawPoint::new(world.x, world.y, world.z - CAR_PROBE_END_BELOW);
            let hit = probe_collision(collision, probe_start, probe_end);

            let contact = car_contact_depth(wheel.probe_range, hit.as_ref());

            if contact.in_contact {
                if contact.distance < 4096.0 {
                    had_hard_contact = true;
                }

                self.apply_suspension_force(&wheel, contact.depth, contact.distance, anchor);
                self.update_car_depth_history(slot, contact.depth);

                if let Some(hit) = hit {
                    let normal = raw_normal_from_engine(hit.normal);
                    self.register_car_contact(entry_index, slot, normal, anchor);
                    self.update_wheel_physics(entry_index, node_index);
                }
            } else {
                self.car_contacts.contact[entry_index] = false;
                self.car_contacts.slot_grounded[slot] = false;
                self.update_car_depth_history(slot, 0.0);
            }
        }

        let _ = had_hard_contact;
    }

    /// Returns world raw coordinates for one model-local wheel anchor.
    fn wheel_world_position(&self, anchor: RawVec3) -> RawPoint {
        let rotated = self.pose.rotation.mul_vec(anchor);

        RawPoint::new(
            self.pose.position.x + f64::from(rotated.x),
            self.pose.position.y + f64::from(rotated.y),
            self.pose.position.z + f64::from(rotated.z),
        )
    }

    /// Queues one wheel's vertical suspension force.
    fn apply_suspension_force(
        &mut self,
        wheel: &RawWheelConfig,
        contact_depth: f32,
        distance: f64,
        anchor: RawVec3,
    ) {
        if wheel.probe_range == 0.0 {
            return;
        }

        let mut vertical = (contact_depth / wheel.probe_range)
            * wheel.support_stiffness
            * self.config.body.mass
            * RAW_GRAVITY;

        if distance < 4096.0 {
            vertical *= CAR_HARD_CONTACT_FACTOR - (distance as f32) * CAR_RAW_RECIPROCAL;
        }

        if vertical != 0.0 {
            self.body.append_force(RawVec3::along_z(vertical), anchor);
        }
    }

    /// Updates the smoothed per-slot contact-depth history.
    fn update_car_depth_history(&mut self, slot: usize, contact_depth: f32) {
        let old_depth = self.car_contacts.slot_depth[slot];
        let difference = (old_depth - contact_depth).abs();

        if difference > CAR_CONTACT_DEPTH_EPSILON {
            let stored = if contact_depth <= old_depth {
                contact_depth * CAR_DEPTH_SMOOTHING + old_depth * CAR_DEPTH_BLEND
            } else {
                contact_depth
            };

            self.car_contacts.slot_depth[slot] = stored;
        }
    }

    /// Records per-entry normal and contact point for one wheel hit.
    fn register_car_contact(
        &mut self,
        entry_index: usize,
        slot: usize,
        mut normal: RawVec3,
        anchor: RawVec3,
    ) {
        if normal != RawVec3::ZERO {
            normal = normal.normalized();
        }

        self.car_contacts.contact[entry_index] = true;
        self.car_contacts.normal[entry_index] = normal;
        self.car_contacts.point[entry_index] =
            RawVec3::new(anchor.x, anchor.y, anchor.z + CAR_WHEEL_CONTACT_OFFSET_Z);
        self.car_contacts.slot_grounded[slot] = true;
        self.flight.active_contact_count = 1;
    }

    /// Applies drive and friction forces for one contacting wheel entry.
    fn update_wheel_physics(&mut self, entry_index: usize, wheel_index: i32) {
        let wheel = self.config.wheels[entry_index].clone();
        let steer_angle = wheel.max_steer_degrees.to_radians() * self.car_control.steering_current;

        if wheel.driven
            && ((self.car_contacts.contact[entry_index] && self.flight.throttle != 0.0)
                || self.config.body.force_z)
        {
            self.apply_car_drive_force(entry_index, &wheel, wheel_index, steer_angle);
        }

        if self.car_contacts.contact[entry_index] && wheel_index >= 0 {
            let damping = if wheel.steering { steer_angle } else { 0.0 };
            let primary = wheel.primary_scale;
            let mut secondary = wheel.secondary_scale;

            if self.car_control.brake {
                self.flight.throttle *= CAR_BRAKE_THROTTLE_SCALE;
                secondary = primary;
            }

            self.apply_wheel_contact_force(entry_index, damping, primary, secondary);
        }
    }

    /// Queues the wheel drive force in local raw coordinates.
    fn apply_car_drive_force(
        &mut self,
        entry_index: usize,
        wheel: &RawWheelConfig,
        wheel_index: i32,
        steer_angle: f32,
    ) {
        let driven_count = self
            .config
            .wheels
            .iter()
            .filter(|entry| entry.driven)
            .count()
            .max(1) as f32;
        let contact_point = self.car_contacts.point[entry_index];
        let normal = self.car_contacts.normal[entry_index];
        let speed = self.body.speed;
        let mut acceleration =
            self.config.handling.drive_force * self.flight.throttle * RAW_GRAVITY / driven_count;

        if self.config.car.steer_scales_drive {
            acceleration *= self.wheel_steer_scale(wheel_index, wheel.attachment_side);
        }

        acceleration -= speed;

        let forward = self.pose.rotation.second_axis();
        let drive_direction = project_direction(forward, normal);
        let world_force = drive_direction.scale(acceleration);
        let local_force = self.pose.rotation.transpose_mul(world_force);
        let steered = rotate_z(local_force, -steer_angle);

        self.body.append_force(steered, contact_point);
    }

    /// Computes the retail differential drive steering scale for one wheel.
    fn wheel_steer_scale(&self, wheel_index: i32, attachment_side: i32) -> f32 {
        if wheel_index < 0 {
            return 0.0;
        }

        let value = self.car_control.steering_current;

        if value <= 0.01 {
            if value < -0.01 && attachment_side == 0 {
                return value * 2.0 + 1.0;
            }
        } else if attachment_side == 1 {
            return 1.0 - value * 2.0;
        }

        0.0
    }

    /// Queues the anisotropic wheel friction force against the contact point.
    fn apply_wheel_contact_force(
        &mut self,
        entry_index: usize,
        damping: f32,
        primary_scale: f32,
        secondary_scale: f32,
    ) {
        let normal = self.car_contacts.normal[entry_index];
        let point = self.car_contacts.point[entry_index];

        if point == RawVec3::ZERO || normal == RawVec3::ZERO {
            return;
        }

        let offset = self.pose.rotation.mul_vec(point);
        let point_velocity = self.body.point_velocity(offset);
        let dot = point_velocity.dot(normal);
        let tangent = normal.scale(dot).sub(point_velocity);
        let tangent_length = tangent.length();
        let tangent_unit = tangent.normalized();
        let local_tangent = self.pose.rotation.transpose_mul(tangent_unit);
        let rotated = rotate_z(local_tangent, damping);
        let scaled = RawVec3::new(
            rotated.x * primary_scale,
            rotated.y * secondary_scale,
            rotated.z,
        );
        let drive_force = rotate_z(scaled, -damping);
        let normal_speed = self.config.body.mass * RAW_GRAVITY * normal.z;
        let force_magnitude = if self.config.body.mass != 0.0
            && tangent_length <= normal_speed * CAR_CONTACT_SPEED_FACTOR / self.config.body.mass
        {
            tangent_length * self.config.body.mass * CAR_CONTACT_FORCE_FACTOR
        } else {
            normal_speed * CAR_CONTACT_NORMAL_FACTOR
        };

        self.body
            .append_force(drive_force.scale(force_magnitude), point);
    }

    /// Queues car distributed drag forces from loaded sources.
    fn apply_car_distributed_force(&mut self) {
        apply_body_distributed_force(
            &mut self.body,
            self.pose.rotation,
            &self.config.sources,
            DISTRIBUTED_FORCE_SCALE,
        );
    }

    /// Runs one plane physics tick.
    fn step_plane(&mut self) {
        let speed_ratio = if self.config.handling.speed_scale > 0.0 {
            (self.body.speed / (self.config.handling.speed_scale * PLANE_SPEED_RATIO_FACTOR))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let damping_scale = PLANE_DAMPING_BASE - speed_ratio * PLANE_DAMPING_SLOPE;

        self.ramp_plane_throttle();
        self.smooth_air_controls(damping_scale);
        self.apply_plane_control_surfaces();
        self.apply_plane_gear_and_brake();
        self.apply_plane_catapult_force();
        self.apply_plane_thrust_force();
        self.apply_plane_distributed_force(speed_ratio);
        self.step_physics(
            RAW_GRAVITY,
            1.0,
            AIRCRAFT_ANGULAR_SCALE,
            self.config.body.force_z,
        );
    }

    /// Ramps plane throttle with its grounded target offset.
    fn ramp_plane_throttle(&mut self) {
        let step = if self.flight.throttle >= AIRCRAFT_HIGH_THROTTLE {
            self.config.handling.high_thrust
        } else {
            self.config.handling.low_thrust
        };
        let target = if self.flight.active_contact_count == 0 || self.flight.target_throttle >= 1.0
        {
            self.flight.target_throttle
        } else {
            self.flight.target_throttle - PLANE_GROUNDED_THROTTLE_OFFSET
        };

        if self.flight.throttle < target {
            self.flight.throttle = (self.flight.throttle + step).min(target);
        } else if self.flight.throttle > target {
            self.flight.throttle = (self.flight.throttle - step).max(target);
        }

        if self.flight.throttle < IDLE_THROTTLE {
            self.flight.throttle = 0.0;
        }
    }

    /// Rotates the plane's two lift/control force-source directions.
    fn apply_plane_control_surfaces(&mut self) {
        if !self.flight_controls_ready(self.body.speed >= PLANE_CONTACT_SPEED) {
            return;
        }

        let control = self.flight.control_current;

        let pitch = control.x * self.config.handling.first_scale * PLANE_CONTROL_RADIANS;
        let roll = control.y * self.config.handling.second_scale * PLANE_CONTROL_RADIANS;
        let limit = self.config.handling.first_scale;

        if self.plane_forces.sources.len() < 5 {
            return;
        }

        let lift_angle = clamp_plane_angle(-(roll + pitch), limit);
        let roll_angle = clamp_plane_angle(roll - pitch, limit);

        self.plane_forces.sources[3].direction =
            rotate_x_vector(self.plane_forces.base_direction, lift_angle);
        self.plane_forces.sources[4].direction =
            rotate_x_vector(self.plane_forces.base_direction, roll_angle);
    }

    /// Restores plane source strengths altered by the gear/brake latch.
    fn apply_plane_gear_and_brake(&mut self) {
        if self.plane_forces.sources.len() < 5 {
            return;
        }

        if self.plane_controls.brake {
            self.plane_forces.sources[1].strength = self.plane_forces.rec1_strength * 3.0;
            self.plane_forces.sources[3].strength = self.plane_forces.rec2_strength * 0.375;
            self.plane_forces.sources[4].strength = self.plane_forces.rec2_strength * 0.375;
            self.plane_forces.sources[2].strength = self.plane_forces.rec2_strength * 0.75;
        } else {
            self.plane_forces.sources[1].strength = self.plane_forces.rec1_strength;
            self.plane_forces.sources[3].strength = self.plane_forces.rec3_strength;
            self.plane_forces.sources[4].strength = self.plane_forces.rec4_strength;
            self.plane_forces.sources[2].strength = self.plane_forces.rec2_strength;
        }

        let _ = self.plane_controls.gear;
    }

    /// Queues the plane catapult force while active.
    fn apply_plane_catapult_force(&mut self) {
        if !self.plane_controls.catapult {
            return;
        }

        let force = RawVec3::along_y(self.config.body.mass * PLANE_CATAPULT_FORCE);

        self.body.append_force(force, RawVec3::ZERO);
    }

    /// Queues the plane throttle thrust force, angled by yaw control.
    fn apply_plane_thrust_force(&mut self) {
        if self.flight.throttle == 0.0 {
            return;
        }

        let speed = self.config.body.mass * self.flight.throttle * RAW_GRAVITY;
        let mut force = RawVec3::along_y(speed);

        if self.flight.active_contact_count == 0 {
            let angle = self.config.handling.third_scale
                * self.flight.control_current.z
                * PLANE_ANGLE_FACTOR;
            let rotation = RawRotation::rotation_z(angle);

            force = rotation.mul_vec(force);
        }

        self.body
            .append_force(force, RawVec3::along_y(PLANE_THRUST_POINT_Y));
    }

    /// Applies distributed plane forces after updating force strengths.
    fn apply_plane_distributed_force(&mut self, _speed_ratio: f32) {
        if self.flight.active_contact_count != 0 && self.body.speed <= PLANE_DRAG_SPEED {
            return;
        }

        apply_body_distributed_force(
            &mut self.body,
            self.pose.rotation,
            &self.plane_forces.sources,
            PLANE_DISTRIBUTED_SCALE,
        );
    }

    /// Runs the shared raw physics step and optional Force Z orientation lock.
    fn step_physics(
        &mut self,
        linear_scale: f32,
        velocity_scale: f32,
        angular_scale: f32,
        force_z: bool,
    ) {
        let previous_rotation = self.pose.rotation;

        if force_z {
            self.body.velocity.z = 0.0;
            self.body.update_velocity();
        }

        self.body.step(
            &mut self.pose.position,
            &mut self.pose.rotation,
            linear_scale,
            velocity_scale,
            angular_scale,
        );

        if force_z {
            self.level_force_z_rotation(previous_rotation);
        }
    }

    /// Applies the retail Force Z orientation reassembly after motion.
    fn level_force_z_rotation(&mut self, previous: RawRotation) {
        let c = previous.third_row.x;
        let b = previous.third_row.y;
        let a = previous.third_row.z;
        let r = &mut self.pose.rotation;

        r.first_row.x = a * r.second_row.y - b * r.second_row.z;
        r.first_row.y = -(a * r.second_row.x - c * r.second_row.z);
        r.first_row.z = b * r.second_row.x - c * r.second_row.y;
        r.second_row.x = b * r.first_row.z - a * r.first_row.y;
        r.second_row.y = -(c * r.first_row.z - a * r.first_row.x);
        r.second_row.z = c * r.first_row.y - b * r.first_row.x;
        r.third_row = RawVec3::new(c, b, a);
    }
}

/// Queues velocity-opposing forces from one source array into a body.
fn apply_body_distributed_force(
    body: &mut RawRigidBody,
    rotation: RawRotation,
    sources: &[RawForceSource],
    scale: f32,
) {
    if sources.is_empty() {
        return;
    }

    let axis = body.velocity.scale(-1.0);

    body.apply_distributed_force(sources, scale, rotation, axis);
}

/// Returns the plane source array after `InitializePlaneControlHandles`.
fn build_plane_sources(sources: &[RawForceSource]) -> Vec<RawForceSource> {
    let mut output = sources.to_vec();

    if output.len() < 5 {
        return output;
    }

    let middle_record = output[2];
    let base = middle_record.strength * 0.5;
    let direction = middle_record.direction;
    let position = middle_record.position;

    output[3] = RawForceSource {
        strength: base,
        direction,
        position: RawVec3::new(16384.0, -position.y, position.z),
    };
    output[4] = RawForceSource {
        strength: base,
        direction,
        position: RawVec3::new(-16384.0, -position.y, position.z),
    };

    output
}

/// Computes the angle between two vectors with retail clamping.
fn vector_angle(first: RawVec3, second: RawVec3) -> f32 {
    let denominator = first.length() * second.length();

    if denominator == 0.0 {
        return 0.0;
    }

    (first.dot(second) / denominator).clamp(-1.0, 1.0).acos()
}

/// Rotates one vector around raw Z.
fn rotate_z(value: RawVec3, angle: f32) -> RawVec3 {
    RawRotation::rotation_z(angle).mul_vec(value)
}

/// Rotates one vector around raw X.
fn rotate_x_vector(value: RawVec3, angle: f32) -> RawVec3 {
    RawRotation::rotation_x(angle).mul_vec(value)
}

/// Clamps a plane control surface angle to the loaded upper limit.
fn clamp_plane_angle(angle: f32, limit: f32) -> f32 {
    if limit <= angle { limit } else { angle }
}

/// Projects one direction onto the plane orthogonal to a normal.
fn project_direction(direction: RawVec3, normal: RawVec3) -> RawVec3 {
    if normal == direction {
        return RawVec3::ZERO;
    }

    let cross = RawVec3::new(
        direction.z * normal.y - direction.y * normal.z,
        -(direction.z * normal.x - direction.x * normal.z),
        direction.y * normal.x - direction.x * normal.y,
    );

    RawVec3::new(
        cross.y * normal.z - cross.z * normal.y,
        -(cross.x * normal.z - cross.z * normal.x),
        cross.x * normal.y - cross.y * normal.x,
    )
}

/// Converts an engine-space hit normal into raw coordinates.
fn raw_normal_from_engine(normal: WorldVector) -> RawVec3 {
    RawVec3::new(normal.x as f32, -normal.z as f32, normal.y as f32)
}

/// Probes one raw segment against render-local collision geometry.
fn probe_collision(
    collision: &CollisionWorld,
    start: RawPoint,
    end: RawPoint,
) -> Option<igix_gameplay::player::SurfaceHit> {
    if collision.is_empty() {
        return None;
    }

    let start_render = start.to_render();
    let end_render = end.to_render();

    collision.segment_hit(world_vector(start_render), world_vector(end_render))
}

/// Converts one render-local position into gameplay world coordinates.
fn world_vector(point: igix_core::RenderPosition) -> WorldVector {
    WorldVector::new(f64::from(point.x), f64::from(point.y), f64::from(point.z))
}

/// One car wheel probe's contact classification and depth.
#[derive(Debug, Clone, Copy, PartialEq)]
struct WheelContact {
    /// Whether the probe reached a surface within support range.
    in_contact: bool,

    /// Compression depth used by the suspension force.
    depth: f32,

    /// Hit distance converted to raw units.
    distance: f64,
}

/// Computes wheel contact state and depth from one probe hit.
fn car_contact_depth(range: f32, hit: Option<&igix_gameplay::player::SurfaceHit>) -> WheelContact {
    let Some(hit) = hit else {
        return WheelContact {
            in_contact: false,
            depth: 0.0,
            distance: 0.0,
        };
    };
    let distance = hit.distance * RAW_UNITS_PER_METRE;

    if distance < 4096.0 {
        WheelContact {
            in_contact: true,
            depth: range,
            distance,
        }
    } else if distance > 4096.0 && f64::from(range) + 4096.0 > distance {
        WheelContact {
            in_contact: true,
            depth: range + 4096.0 - distance as f32,
            distance,
        }
    } else {
        WheelContact {
            in_contact: false,
            depth: 0.0,
            distance,
        }
    }
}
