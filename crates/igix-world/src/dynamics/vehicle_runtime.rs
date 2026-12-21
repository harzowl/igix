//! Fixed 30 Hz data-driven vehicle and train runtime.

use std::collections::HashMap;

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_gameplay::DataValue;
use igix_gameplay::definitions::{GameplayDefinitions, PhysicsObjectDefinition};
use igix_gameplay::flow::AnimTaskDrive;
use igix_gameplay::player::{CollisionWorld, WorldVector};
use igix_mission::{
    PatrolPathCommandRecord, StaticModelKind, StaticModelMotion, TaskTree, VehicleOptions,
};

use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};
use crate::model::ModelMesh;
use crate::static_objects::{TrainConsistPlan, TrainTravelState};

use super::attachment::RelativeChildTransform;
use super::{DynamicPlacementUpdate, PlacementBehavior, SceneDynamics};

/// Fixed vehicle simulation tick rate in hertz.
const SIMULATION_HZ: f32 = 30.0;

/// Step duration in seconds for one fixed simulation tick.
const FIXED_STEP: f32 = 1.0 / SIMULATION_HZ;

/// Standard gravity used to convert authored force/mass into acceleration.
const GRAVITY: f32 = 9.81;

/// Per-tick air/ground drag fallback when a model omits an explicit coefficient.
const DEFAULT_DRAG: f32 = 0.95;

/// Maximum simulation ticks processed in one real frame update.
const MAX_TICKS_PER_UPDATE: usize = 8;

/// Minimum segment hit distance treated as an obstacle instead of a start-contact hit.
const MIN_BLOCKING_HIT: f64 = 1.0e-9;

/// Throttle fraction above which aircraft use the high ramp step.
const HIGH_THROTTLE_THRESHOLD: f32 = 0.8;

/// Throttle fraction below which engine idle snaps to zero.
const IDLE_THROTTLE_THRESHOLD: f32 = 0.001;

/// Surface normal vertical threshold used to classify a wheel probe hit.
const WHEEL_SURFACE_NORMAL_MIN: f64 = 0.2;

/// Distance in metres at which a CarAI vehicle reaches a route node.
const CAR_AI_NODE_RADIUS: f32 = 3.0;

/// Engine-selected lead train loop sound definition name.
const TRAIN_LEAD_LOOP_SOUND: &str = "train_loop_1";

/// Engine-selected trailing train loop sound definition name.
const TRAIN_TRAILER_LOOP_SOUND: &str = "train_loop_2";

/// Additional forward acceleration applied while the plane catapult channel is active.
const CATAPULT_ACCELERATION: f32 = 20.0;

/// Project raw coordinate units per metre used by authored physics tuning.
const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Authored aircraft speed factor converting raw task speed to per-tick distance.
const AIRCRAFT_SPEED_FACTOR: f32 = 37.925_926;

/// Authored gravity scale used by the retail rigid-body integrator.
const RIGID_BODY_GRAVITY_SCALE: f32 = 44.600_887;

/// Maximum force-source records decoded from one physics header.
const MAX_FORCE_SOURCES: usize = 8;

/// Minimum train loop gain factor derived from throttle.
const TRAIN_LOOP_MIN_GAIN: f32 = 0.8;

/// Throttle multiplier used for the train loop gain factor.
const TRAIN_LOOP_GAIN_SCALE: f32 = 5.0;

/// Throttle threshold above which a vehicle sound reports active.
const VEHICLE_SOUND_ACTIVE_THROTTLE: f32 = 0.01;

/// Decoded CarAI patrol command opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum CarAiCommandKind {
    /// Tick delay before advancing.
    Delay = 1,

    /// Drive to the parameter graph node.
    Drive = 2,

    /// Alternate drive-to-node command.
    DriveAlternate = 3,

    /// Halt the vehicle.
    Halt = 6,

    /// Alternate halt command.
    HaltAlternate = 7,

    /// Select requested speed.
    Speed = 8,
}

impl CarAiCommandKind {
    /// Converts one raw authored command code when supported by CarAI.
    fn from_code(code: i32) -> Option<Self> {
        match code {
            1 => Some(Self::Delay),
            2 => Some(Self::Drive),
            3 => Some(Self::DriveAlternate),
            6 => Some(Self::Halt),
            7 => Some(Self::HaltAlternate),
            8 => Some(Self::Speed),
            _ => None,
        }
    }
}

/// CarAI heading-error deadzone in radians (ten degrees).
const CAR_AI_STEER_DEADZONE: f32 = 0.174_532_94;

/// Vehicle family simulated by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    /// Wheeled car or truck.
    Car,

    /// Helicopter.
    Heli,

    /// Fixed-wing plane.
    Plane,
}

/// Loaded physics parameters consumed by one vehicle state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehiclePhysics {
    /// Authored body mass tuning value.
    pub mass: f32,

    /// Authored engine or thrust force.
    pub engine_force: f32,

    /// Authored per-tick velocity retention factor.
    pub drag: f32,

    /// Authored first-axis control response damping.
    pub control_damping: f32,

    /// Authored maximum steering angle in degrees.
    pub max_steer_degrees: f32,

    /// Authored throttle ramp step above the high-throttle threshold.
    pub thrust_up: f32,

    /// Authored throttle ramp step below the high-throttle threshold.
    pub thrust_down: f32,

    /// Authored wheel entry count.
    pub wheel_count: usize,

    /// Whether at least one authored wheel entry is driven.
    pub driven_wheel: bool,

    /// Additional decoded handling, wheel, force and effect data.
    pub details: VehiclePhysicsDetails,
}

/// Additional loaded vehicle physics data grouped outside the compatibility fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehiclePhysicsDetails {
    /// Authored steering response damping.
    pub steering_damping: f32,

    /// Authored throttle response damping.
    pub throttle_damping: f32,

    /// Authored second-axis control response damping.
    pub control_damping_second: f32,

    /// Authored third-axis control response damping.
    pub control_damping_third: f32,

    /// Authored wheel entries in declaration order.
    pub wheels: Vec<VehicleWheel>,

    /// Authored source positions and scales for distributed forces.
    pub force_sources: Vec<VehicleForceSource>,

    /// Authored lift, lateral, yaw and speed scales.
    pub aero: VehicleAero,

    /// Authored suspension offset in metres.
    pub suspension_offset_metres: f32,

    /// Authored part sound, explosion bone and smoke metadata.
    pub effects: VehicleEffects,

    /// Authored helicopter part/object bone indices.
    pub child_indices: Vec<i32>,

    /// Authored leading durability tuning value.
    pub max_health: f32,
}

/// One authored wheel entry in a car physics definition.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleWheel {
    /// Whether the wheel responds to steering input.
    pub steering: bool,

    /// Whether the wheel receives drive force.
    pub driven: bool,

    /// Authored maximum steering angle in degrees.
    pub max_steer_degrees: f32,

    /// Authored wheel node index.
    pub node_index: i32,

    /// Authored downward probe range in metres.
    pub probe_range_metres: f32,

    /// Authored contact support stiffness.
    pub support_stiffness: f32,

    /// Model-local wheel anchor copied from the loaded model attachment.
    pub local_position: Option<RenderPosition>,
}

/// One authored distributed force source from a physics definition.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleForceSource {
    /// Authored force scalar.
    pub magnitude: f32,

    /// Model-local application point in metres.
    pub position: RenderPosition,

    /// Authored force direction.
    pub direction: VehicleVector,
}

impl Default for VehicleForceSource {
    fn default() -> Self {
        Self {
            magnitude: 0.0,
            position: RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            direction: VehicleVector::default(),
        }
    }
}

/// Authored flight scales from a vehicle physics header.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleAero {
    /// Vertical control force scale.
    pub vertical_scale: f32,

    /// Lateral control force scale.
    pub lateral_scale: f32,

    /// Yaw control force scale.
    pub yaw_scale: f32,

    /// Authored speed scale in raw task units.
    pub max_speed_raw: f32,
}

/// Authored vehicle part effects decoded from a physics definition.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleEffects {
    /// Authored sound definition name, when present.
    pub sound_name: Option<String>,

    /// Authored model bone indices used for part explosion effects.
    pub explosion_bone_indices: Vec<i32>,

    /// Authored explosion or smoke model stem, when present.
    pub smoke_model: Option<String>,
}

/// Decoded leading physics header plus distributed force sources.
struct PhysicsHeader {
    /// Primary durability or tuning value.
    primary_health: f32,

    /// First control/force scale.
    first_scale: f32,

    /// First control response damping.
    first_damping: f32,

    /// Second control/force scale.
    second_scale: f32,

    /// Second control response damping.
    second_damping: f32,

    /// Third control/force scale and fallback steering angle.
    third_scale: f32,

    /// Third control response damping.
    third_damping: f32,

    /// Engine force for cars or maximum raw speed for aircraft.
    drive_tuning: f32,

    /// Throttle damping for cars or high-throttle ramp step for aircraft.
    high_thrust: f32,

    /// Per-tick drag for cars or low-throttle ramp step for aircraft.
    low_thrust: f32,

    /// Authored distributed force sources.
    force_sources: Vec<VehicleForceSource>,

    /// Payload cursor immediately after the header block.
    cursor: usize,
}

/// Decoded force sources and the payload cursor after them.
struct DecodedForceSources {
    /// Parsed force source records.
    sources: Vec<VehicleForceSource>,

    /// Payload cursor after force records and trailing scalars.
    cursor: usize,
}

/// Decoded local vehicle velocity components in metres per second.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct MotionVelocity {
    /// Forward component along the model's `-Z` axis.
    forward: f32,

    /// Right component along the model's `+X` axis.
    lateral: f32,

    /// Upward component along the model's `+Y` axis.
    vertical: f32,
}

/// Decoded car wheels and the payload cursor following them.
struct DecodedWheels {
    /// Parsed wheel entries in authored order.
    wheels: Vec<VehicleWheel>,

    /// Payload cursor after the final wheel entry.
    cursor: usize,
}

/// Decoded car suspension and effect metadata.
struct DecodedCarEffects {
    /// Authored suspension offset in metres.
    suspension_offset_metres: f32,

    /// Parsed sound, explosion bone and smoke metadata.
    effects: VehicleEffects,
}

/// Decoded trailing helicopter child and explosion index arrays.
struct HeliPayloadArrays {
    /// Authored part or object bone indices.
    child_indices: Vec<i32>,

    /// Authored explosion effect bone indices.
    explosion_bones: Vec<i32>,
}

/// Three-component authored vehicle vector.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VehicleVector {
    /// X component.
    pub x: f32,

    /// Y component.
    pub y: f32,

    /// Z component.
    pub z: f32,
}

/// Three-channel vehicle attitude/control targets.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct ControlAxes {
    /// First attitude/steering target.
    first: f32,

    /// Second attitude target.
    second: f32,

    /// Third attitude target.
    third: f32,
}

impl ControlAxes {
    /// Builds three control channels from authored parameter values.
    fn new(first: f32, second: f32, third: f32) -> Self {
        Self {
            first,
            second,
            third,
        }
    }
}

/// Build-time description of one non-train vehicle placement.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDescriptor {
    /// Raw mission task index owning the vehicle.
    pub raw_task_index: usize,

    /// Placement index of the vehicle root.
    pub placement_index: usize,

    /// Vehicle family.
    pub kind: VehicleKind,

    /// Authored initial placement transform.
    pub initial: SceneTransform,

    /// Authored original thrust fraction.
    pub original_thrust: f32,

    /// Authored initial speed vector.
    pub initial_speed: VehicleVector,

    /// Physics parameters decoded from the matching loaded definition.
    pub physics: VehiclePhysics,

    /// Authored CarAI route node positions in render-local space.
    pub route: Vec<RenderPosition>,

    /// Authored CarAI command sequence in declaration order.
    pub route_commands: Vec<CarAiRouteCommand>,

    /// Authored mission task options.
    pub options: VehicleOptions,
}

/// Owning collection of vehicle descriptors built during world assembly.
pub(super) struct VehicleDescriptors {
    /// Descriptors in mission record order.
    descriptors: Vec<VehicleDescriptor>,
}

impl VehicleDescriptors {
    /// Builds descriptors for mission Car/Heli/Plane records that have placements.
    pub(super) fn build(
        mission: &igix_mission::MissionData,
        placements: &[crate::model::ModelPlacement],
        model_meshes: &[ModelMesh],
        definitions: Option<&GameplayDefinitions>,
        origin_engine: EnginePosition,
    ) -> Self {
        let routes = build_car_ai_routes(mission, origin_engine);
        let wheel_models = wheel_model_names(definitions);
        let mut descriptors = Vec::new();

        for record in &mission.model_state.static_models {
            if let Some(descriptor) = build_descriptor(
                record,
                placements,
                model_meshes,
                &wheel_models,
                definitions,
                &routes,
            ) {
                descriptors.push(descriptor);
            }
        }

        Self { descriptors }
    }

    /// Consumes the collection into a descriptor vector.
    pub(super) fn into_vec(self) -> Vec<VehicleDescriptor> {
        self.descriptors
    }
}

/// Per-target control input supplied by gameplay AnimTask/CarAI state.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleControlInput {
    /// Raw target task index.
    pub raw_task_index: usize,

    /// Whether the controlling task is currently running.
    pub running: bool,

    /// Current authored AnimTask parameter block.
    pub parameters: Vec<f32>,
}

impl VehicleControlInput {
    /// Builds one runtime control snapshot from a linked AnimTask drive.
    #[must_use]
    pub fn from_anim_task_drive(drive: &AnimTaskDrive) -> Option<Self> {
        let raw_task_index = drive.target_raw_task_index?;

        Some(Self {
            raw_task_index,
            running: drive.running,
            parameters: drive.parameters.clone(),
        })
    }
}

/// One decoded CarAI patrol command in authored execution order.
#[derive(Debug, Clone, PartialEq)]
pub struct CarAiRouteCommand {
    /// Authored patrol command opcode consumed by CarAI, such as drive, delay or halt.
    pub command: i32,

    /// Command parameter: node id, tick count, delay or requested speed.
    pub parameter: i32,

    /// Render-local graph node position for drive commands.
    pub node: Option<RenderPosition>,
}

/// Runtime CarAI steering and drive status emitted for one vehicle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleCarAiStatus {
    /// Whether CarAI is currently supplying control.
    pub active: bool,

    /// Current CarAI opcode from the authored patrol command sequence.
    pub command: i32,

    /// Current command parameter.
    pub parameter: i32,

    /// Current normalized steering output.
    pub steering: f32,

    /// Current normalized throttle output.
    pub throttle: f32,

    /// Current requested speed scalar.
    pub requested_speed: f32,

    /// Whether the vehicle is halted by a halt command.
    pub halted: bool,

    /// Monotonic CarAI update counter.
    pub status_counter: u64,
}

/// One runtime vehicle or train sound source state for host playback.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleSoundState {
    /// Raw mission task index owning the sound source.
    pub raw_task_index: usize,

    /// Loaded sound definition name.
    pub sound_name: String,

    /// Render-local source position in metres.
    pub position: RenderPosition,

    /// Whether the source is actively running.
    pub active: bool,

    /// Parameter-table floats consumed by loaded graph and trigger definitions.
    pub parameters: Vec<f32>,
}

/// One attachment or character follower composed onto a runtime parent transform.
#[derive(Debug, Clone, PartialEq)]
struct AttachmentFollower {
    /// Parent root placement index.
    parent_index: usize,

    /// Attachment placement index.
    placement_index: usize,

    /// Attachment translation in parent-local space.
    local_translation: RenderPosition,

    /// Attachment rotation in parent-local space.
    local_rotation: SceneRotation,
}

/// Mutable motion state for one vehicle.
#[derive(Debug, Clone, PartialEq)]
struct VehicleMotionState {
    /// Current render-local position.
    position: RenderPosition,

    /// Current world rotation.
    rotation: SceneRotation,

    /// Previous tick position used for render interpolation.
    previous_position: RenderPosition,

    /// Previous tick rotation used for render interpolation.
    previous_rotation: SceneRotation,

    /// Current forward speed in metres per second.
    speed: f32,

    /// Current lateral speed in metres per second.
    lateral_speed: f32,

    /// Current vertical speed in metres per second.
    vertical_speed: f32,

    /// Current smoothed throttle fraction.
    throttle: f32,

    /// Held throttle target across sentinel keyframes.
    thrust_target: f32,

    /// Current smoothed steering fraction.
    steering: f32,

    /// Whether the brake channel is active.
    brake: bool,

    /// Whether vertical movement is suppressed.
    force_z: bool,
}

/// Mutable control and route state for one vehicle.
#[derive(Debug, Clone, PartialEq)]
struct VehicleControlState {
    /// Target attitude/steering channels.
    target: ControlAxes,

    /// Smoothed current control channels.
    current: ControlAxes,

    /// Next route command index for CarAI.
    route_index: usize,

    /// Delay command tick counter for CarAI.
    route_wait_counter: u32,

    /// CarAI requested speed scalar set by command 8.
    requested_speed: f32,

    /// Latest CarAI steering and drive status.
    car_ai_status: VehicleCarAiStatus,

    /// Whether car lights are enabled.
    lights: bool,

    /// Whether plane fire is active.
    fire: bool,

    /// Whether plane gear is toggled.
    gear: bool,

    /// Whether plane canopy/cockpit is toggled.
    canopy: bool,

    /// Whether plane catapult thrust is active.
    catapult: bool,
}

/// Mutable lifecycle state for one vehicle.
#[derive(Debug, Clone, PartialEq)]
struct VehicleLifeState {
    /// Accumulated authored damage.
    damage: f32,

    /// Whether a controller is currently running.
    running: bool,

    /// Previous tick controller running state.
    was_running: bool,

    /// Whether the explosion countdown started.
    exploded: bool,

    /// Remaining explosion countdown ticks.
    explosion_timer: Option<u32>,

    /// Whether the explosion countdown completed.
    destroyed: bool,
}

/// Mutable state for one non-train vehicle.
#[derive(Debug, Clone, PartialEq)]
struct VehicleState {
    /// Immutable build-time descriptor.
    descriptor: VehicleDescriptor,

    /// Motion and throttle state.
    motion: VehicleMotionState,

    /// Control targets and route cursor.
    controls: VehicleControlState,

    /// Damage, running and explosion state.
    life: VehicleLifeState,
}

/// Mutable state for one train consist.
#[derive(Debug, Clone, PartialEq)]
struct TrainState {
    /// Authored consist plan and travel rates.
    plan: TrainConsistPlan,

    /// Placement index for each authored train task.
    placement_indices: Vec<usize>,

    /// Current travel distance and direction state.
    travel: TrainTravelState,

    /// Whether the lead train task is currently running.
    running: bool,

    /// Whether the train detonation started.
    exploded: bool,

    /// Whether the train explosion lifecycle completed.
    destroyed: bool,

    /// Whether the train loop sound is active.
    sound_active: bool,

    /// Train loop sound gain factor in 0.5..=1.
    sound_factor: f32,
}

/// Bevy-free vehicle and train simulation owned by world dynamics.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleRuntime {
    /// Mutable car, helicopter and plane states.
    vehicles: Vec<VehicleState>,

    /// Mutable train consist states.
    trains: Vec<TrainState>,

    /// Attachment and character followers parented to vehicle placements.
    followers: Vec<AttachmentFollower>,

    /// Fixed-step time accumulator in seconds.
    accumulator: f32,
}

impl SceneDynamics {
    /// Builds a fresh mutable vehicle simulation from assembled world dynamics.
    #[must_use]
    pub fn vehicle_runtime(&self) -> VehicleRuntime {
        let vehicles = self
            .vehicles
            .iter()
            .cloned()
            .map(VehicleState::new)
            .collect::<Vec<_>>();
        let trains = self
            .trains
            .iter()
            .map(|binding| TrainState {
                travel: binding.plan.initial_travel_state(),
                plan: binding.plan.clone(),
                placement_indices: binding.placement_indices.clone(),
                running: false,
                exploded: false,
                destroyed: false,
                sound_active: false,
                sound_factor: 1.0,
            })
            .collect::<Vec<_>>();
        let mut owned = Vec::new();

        for state in &vehicles {
            owned.push(state.descriptor.placement_index);
        }

        for train in &trains {
            owned.extend(train.placement_indices.iter().copied());
        }

        let followers = self
            .placements
            .iter()
            .filter_map(|placement| match &placement.behavior {
                PlacementBehavior::Attachment {
                    parent_index,
                    local_translation,
                    local_rotation,
                } if owned.contains(parent_index) => Some(AttachmentFollower {
                    parent_index: *parent_index,
                    placement_index: placement.placement_index,
                    local_translation: *local_translation,
                    local_rotation: *local_rotation,
                }),
                PlacementBehavior::Character { behavior } => {
                    let parent_index = behavior.runtime_parent?;

                    if !owned.contains(&parent_index) {
                        return None;
                    }

                    let parent_initial = self
                        .placements
                        .iter()
                        .find(|candidate| candidate.placement_index == parent_index)?
                        .initial;
                    let local = RelativeChildTransform::from_parent_child(
                        parent_initial,
                        placement.initial,
                    );

                    Some(AttachmentFollower {
                        parent_index,
                        placement_index: placement.placement_index,
                        local_translation: local.translation,
                        local_rotation: local.rotation,
                    })
                }
                _ => None,
            })
            .collect();

        VehicleRuntime {
            vehicles,
            trains,
            followers,
            accumulator: 0.0,
        }
    }

    /// Returns whether one placement index is a runtime-simulated vehicle root.
    #[must_use]
    pub fn is_vehicle_root(&self, placement_index: usize) -> bool {
        self.vehicles
            .iter()
            .any(|vehicle| vehicle.placement_index == placement_index)
            || self
                .trains
                .iter()
                .any(|binding| binding.placement_indices.contains(&placement_index))
    }
}

/// Wheel contact summary gathered from one car's loaded wheel probes.
#[derive(Debug, Clone, Copy, Default)]
struct CarWheelContacts {
    /// Number of anchored wheels that hit a support surface.
    contacts: usize,

    /// Number of wheel entries with loaded model anchors.
    anchored: usize,

    /// Number of driven wheels that currently have contact.
    driven_contacts: usize,

    /// Number of driven wheel entries.
    driven_total: usize,

    /// Summed support stiffness across contacting wheels.
    stiffness_sum: f32,
}

impl VehicleState {
    /// Builds initial mutable state from one descriptor.
    fn new(descriptor: VehicleDescriptor) -> Self {
        let initial = descriptor.initial;
        let velocity = initial_motion_velocity(initial.rotation, descriptor.initial_speed);
        let throttle = descriptor.original_thrust;

        Self {
            descriptor,
            motion: VehicleMotionState {
                position: initial.translation,
                rotation: initial.rotation,
                previous_position: initial.translation,
                previous_rotation: initial.rotation,
                speed: velocity.forward,
                lateral_speed: velocity.lateral,
                vertical_speed: velocity.vertical,
                throttle,
                thrust_target: throttle,
                steering: 0.0,
                brake: false,
                force_z: false,
            },
            controls: VehicleControlState {
                target: ControlAxes::default(),
                current: ControlAxes::default(),
                route_index: 0,
                route_wait_counter: 0,
                requested_speed: 0.0,
                car_ai_status: VehicleCarAiStatus::default(),
                lights: false,
                fire: false,
                gear: false,
                canopy: false,
                catapult: false,
            },
            life: VehicleLifeState {
                damage: 0.0,
                running: false,
                was_running: false,
                exploded: false,
                explosion_timer: None,
                destroyed: false,
            },
        }
        .with_initial_options()
    }

    /// Applies authored initial option channels after construction.
    fn with_initial_options(mut self) -> Self {
        let options = self.descriptor.options.clone();
        self.motion.force_z = options.force_z;
        self.controls.gear = options.gear;
        self.controls.canopy = options.canopy;

        self
    }

    /// Resets authored position, orientation, throttle and initial speed.
    fn reset(&mut self) {
        let initial = self.descriptor.initial;
        let velocity = initial_motion_velocity(initial.rotation, self.descriptor.initial_speed);
        self.motion.position = initial.translation;
        self.motion.rotation = initial.rotation;
        self.motion.previous_position = initial.translation;
        self.motion.previous_rotation = initial.rotation;
        self.motion.throttle = self.descriptor.original_thrust;
        self.motion.thrust_target = self.descriptor.original_thrust;
        self.motion.steering = 0.0;
        self.motion.speed = velocity.forward;
        self.motion.lateral_speed = velocity.lateral;
        self.motion.vertical_speed = velocity.vertical;
        self.motion.brake = false;
        self.motion.force_z = self.descriptor.options.force_z;
        self.controls.target = ControlAxes::default();
        self.controls.current = ControlAxes::default();
        self.controls.route_index = 0;
        self.controls.route_wait_counter = 0;
        self.controls.requested_speed = 0.0;
        self.controls.car_ai_status = VehicleCarAiStatus::default();
        self.controls.lights = false;
        self.controls.fire = false;
        self.controls.gear = self.descriptor.options.gear;
        self.controls.canopy = self.descriptor.options.canopy;
        self.controls.catapult = false;
    }

    /// Applies one AnimTask/CarAI control snapshot.
    fn apply_control(&mut self, control: &VehicleControlInput) {
        let parameter = |slot: usize| control.parameters.get(slot).copied().unwrap_or(0.0);

        match self.descriptor.kind {
            VehicleKind::Car => self.apply_car_controls(&parameter),
            VehicleKind::Heli => self.apply_air_controls(&parameter),
            VehicleKind::Plane => self.apply_plane_controls(&parameter),
        }
    }

    /// Applies car steering, holdable thrust, brake and lights channels.
    fn apply_car_controls(&mut self, parameter: &impl Fn(usize) -> f32) {
        self.controls.target = ControlAxes::new(clamped_parameter(parameter, 0), 0.0, 0.0);
        self.hold_thrust(parameter(1));
        self.motion.brake = parameter(3) != -1.0;
        self.controls.lights = parameter(4) != -1.0;
    }

    /// Applies plane controls, holdable thrust, sentinel and XOR toggle channels.
    fn apply_plane_controls(&mut self, parameter: &impl Fn(usize) -> f32) {
        self.apply_air_controls(parameter);
        self.controls.fire = parameter(4) != 0.0;
        self.toggle_channel(|state| &mut state.controls.canopy, parameter(5));
        self.toggle_channel(|state| &mut state.controls.gear, parameter(6));
        self.motion.brake = parameter(7) != -1.0;
        self.controls.catapult = parameter(8) != -1.0;
        self.toggle_channel(|state| &mut state.motion.force_z, parameter(9));
    }

    /// XOR-toggles one boolean control channel when the authored value is not a hold sentinel.
    fn toggle_channel(&mut self, field: impl FnOnce(&mut Self) -> &mut bool, value: f32) {
        if value != -1.0 && (value as i32) != 0 {
            let slot = field(self);
            *slot = !*slot;
        }
    }

    /// Applies three attitude channels and the shared holdable thrust channel.
    fn apply_air_controls(&mut self, parameter: &impl Fn(usize) -> f32) {
        self.controls.target = ControlAxes::new(
            clamped_parameter(parameter, 0),
            clamped_parameter(parameter, 1),
            clamped_parameter(parameter, 2),
        );
        self.hold_thrust(parameter(3));
    }

    /// Updates the held thrust target unless the sentinel value requests a hold.
    fn hold_thrust(&mut self, authored: f32) {
        if authored != -1.0 {
            self.motion.thrust_target = authored.clamp(0.0, 2.0);
        }
    }

    /// Integrates one fixed 30 Hz tick.
    fn step(&mut self, collision: &CollisionWorld) {
        let dt = FIXED_STEP;

        match self.descriptor.kind {
            VehicleKind::Car => self.step_car(dt, collision),
            VehicleKind::Heli => self.step_heli(dt, collision),
            VehicleKind::Plane => self.step_plane(dt, collision),
        }
    }

    /// Integrates car throttle, steering, wheel support and body motion.
    fn step_car(&mut self, dt: f32, collision: &CollisionWorld) {
        let physics = self.descriptor.physics.clone();
        let handling = &physics.details;
        let throttle_damping = handling.throttle_damping.clamp(0.0, 1.0);
        let steering_damping = handling.steering_damping.clamp(0.0, 1.0);
        let mass = physics.mass.max(1.0);
        self.motion.throttle = throttle_damping * self.motion.throttle
            + (1.0 - throttle_damping) * self.motion.thrust_target;
        self.motion.steering = steering_damping * self.motion.steering
            + (1.0 - steering_damping) * self.controls.target.first;

        if self.motion.thrust_target == 0.0 && self.motion.throttle.abs() < 0.01 {
            self.motion.throttle = 0.0;
        }

        let wheel_contacts = self.car_wheel_contacts(collision);
        let has_anchors = wheel_contacts.anchored > 0;
        let probes_collision = has_anchors && !collision.is_empty();
        let supported = !probes_collision || wheel_contacts.contacts > 0;

        if self.motion.brake {
            self.motion.speed *= 0.85;
            self.motion.throttle *= 0.95;
        } else if supported {
            let traction = if probes_collision {
                let stiffness =
                    wheel_contacts.stiffness_sum / wheel_contacts.contacts.max(1) as f32;

                stiffness.clamp(0.0, 1.0)
            } else {
                1.0
            };
            let drive_ratio = if wheel_contacts.driven_total > 0 && probes_collision {
                wheel_contacts.driven_contacts as f32 / wheel_contacts.driven_total.max(1) as f32
            } else {
                1.0
            };

            if drive_ratio > 0.0 {
                let acceleration = self.motion.throttle * physics.engine_force / mass
                    * GRAVITY
                    * traction
                    * drive_ratio;
                self.motion.speed += acceleration * dt;
            }
        }

        self.motion.speed *= physics.drag.clamp(0.01, 1.0);

        if self.motion.thrust_target == 0.0 && self.motion.speed.abs() < 0.01 {
            self.motion.speed = 0.0;
        }

        let speed_factor = (self.motion.speed.abs() / 5.0).clamp(0.0, 1.0);
        let yaw_delta =
            self.motion.steering * physics.max_steer_degrees.to_radians() * speed_factor * dt * 2.0;
        self.motion.rotation = SceneRotation::around_up(yaw_delta).combined(self.motion.rotation);
        self.advance_forward(dt, 0.0, collision);
    }

    /// Probes every loaded wheel anchor against stage collision surfaces.
    fn car_wheel_contacts(&self, collision: &CollisionWorld) -> CarWheelContacts {
        let wheels = &self.descriptor.physics.details.wheels;
        let mut summary = CarWheelContacts::default();

        for wheel in wheels {
            if wheel.driven {
                summary.driven_total += 1;
            }

            let Some(local) = wheel.local_position else {
                continue;
            };

            summary.anchored += 1;

            if collision.is_empty() || self.wheel_probe(wheel, local, collision) {
                summary.contacts += 1;
                summary.stiffness_sum += wheel.support_stiffness;

                if wheel.driven {
                    summary.driven_contacts += 1;
                }
            }
        }

        summary
    }

    /// Probes one wheel anchor downward and reports a supporting surface hit.
    fn wheel_probe(
        &self,
        wheel: &VehicleWheel,
        local: RenderPosition,
        collision: &CollisionWorld,
    ) -> bool {
        let suspension = self.descriptor.physics.details.suspension_offset_metres;
        let local = RenderPosition {
            x: local.x,
            y: local.y - suspension,
            z: local.z,
        };
        let rotated = self.motion.rotation.rotate_position(local);
        let wheel_position = RenderPosition {
            x: self.motion.position.x + rotated.x,
            y: self.motion.position.y + rotated.y,
            z: self.motion.position.z + rotated.z,
        };
        let range = wheel.probe_range_metres.max(0.0);
        let start = world_vector(RenderPosition {
            x: wheel_position.x,
            y: wheel_position.y + range + 1.0,
            z: wheel_position.z,
        });
        let end = world_vector(RenderPosition {
            x: wheel_position.x,
            y: wheel_position.y - range - 0.5,
            z: wheel_position.z,
        });

        collision.segment_hit(start, end).is_some_and(|hit| {
            hit.distance > MIN_BLOCKING_HIT && hit.normal.y.abs() >= WHEEL_SURFACE_NORMAL_MIN
        })
    }

    /// Integrates helicopter throttle, lift, lateral, yaw and banking controls.
    fn step_heli(&mut self, dt: f32, collision: &CollisionWorld) {
        let physics = self.ramped_air_physics(1.0);
        let details = &physics.details;
        let mass = physics.mass.max(1.0);
        let thrust_acceleration = self.motion.throttle * physics.engine_force / mass * GRAVITY;
        let drag = physics.drag.clamp(0.01, 1.0);
        self.motion.speed = (self.motion.speed + thrust_acceleration * dt) * drag;

        let force_to_acceleration = GRAVITY / RIGID_BODY_GRAVITY_SCALE;
        let vertical_acceleration = -self.controls.current.first
            * details.aero.vertical_scale
            * force_to_acceleration
            * 0.8;
        let lateral_acceleration =
            self.controls.current.second * details.aero.lateral_scale * force_to_acceleration;
        self.motion.vertical_speed =
            (self.motion.vertical_speed + vertical_acceleration * dt) * drag;
        self.motion.lateral_speed = (self.motion.lateral_speed + lateral_acceleration * dt) * drag;

        self.apply_force_source_drag(dt);
        self.clamp_air_speed(&details.aero);

        if self.motion.force_z {
            self.motion.vertical_speed = 0.0;
        }

        let yaw_rate =
            self.controls.current.third * details.aero.yaw_scale * self.motion.throttle * 0.5;
        let bank_rate = -self.controls.current.second * details.aero.lateral_scale * 0.5;
        self.apply_local_attitude(dt, yaw_rate, 0.0, bank_rate);
        self.advance_with_lateral(dt, collision);
    }

    /// Integrates plane throttle, control surfaces, brake, catapult and force-Z.
    fn step_plane(&mut self, dt: f32, collision: &CollisionWorld) {
        let max_speed = max_speed_metres_per_second(&self.descriptor.physics.details.aero);
        let speed_ratio = if max_speed > 0.0 {
            (self.motion.speed.abs() / max_speed).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let physics = self.ramped_air_physics(0.995 - speed_ratio * 0.000_83);
        let details = &physics.details;
        let mass = physics.mass.max(1.0);

        if self.motion.brake {
            self.motion.speed *= 0.8;
            self.motion.throttle *= 0.95;
        } else {
            let acceleration = self.motion.throttle * physics.engine_force / mass * GRAVITY;
            self.motion.speed += acceleration * dt;
        }

        if self.controls.catapult {
            self.motion.speed += CATAPULT_ACCELERATION * dt;
        }

        self.motion.speed *= physics.drag.clamp(0.01, 1.0);
        self.apply_force_source_drag(dt);
        self.clamp_air_speed(&details.aero);
        self.motion.lateral_speed = 0.0;
        self.motion.vertical_speed = 0.0;

        let yaw_rate = self.controls.current.third * details.aero.yaw_scale * 0.5;
        let pitch_rate = self.controls.current.first * details.aero.vertical_scale * 30.0;
        let roll_rate = self.controls.current.second * details.aero.lateral_scale * 60.0;
        self.apply_local_attitude(dt, yaw_rate, pitch_rate, roll_rate);
        self.advance_forward(dt, 0.0, collision);
    }

    /// Clones physics, advances throttle ramping and smooths controls for one air tick.
    fn ramped_air_physics(&mut self, damping_scale: f32) -> VehiclePhysics {
        let physics = self.descriptor.physics.clone();
        let ramp = if self.motion.throttle >= HIGH_THROTTLE_THRESHOLD {
            physics.thrust_up
        } else {
            physics.thrust_down
        };

        self.ramp_throttle(ramp);
        self.smooth_air_controls(&physics, damping_scale);

        physics
    }

    /// Applies authored distributed force sources as velocity-opposing drag.
    fn apply_force_source_drag(&mut self, dt: f32) {
        let sources = &self.descriptor.physics.details.force_sources;

        if sources.is_empty() {
            return;
        }

        let forward = forward_direction(self.motion.rotation);
        let right = right_direction(self.motion.rotation);
        let up = self.motion.rotation.rotate_direction(SceneDirection::up());
        let vx = right.x * self.motion.lateral_speed
            + up.x * self.motion.vertical_speed
            + forward.x * self.motion.speed;
        let vy = right.y * self.motion.lateral_speed
            + up.y * self.motion.vertical_speed
            + forward.y * self.motion.speed;
        let vz = right.z * self.motion.lateral_speed
            + up.z * self.motion.vertical_speed
            + forward.z * self.motion.speed;
        let speed = (vx * vx + vy * vy + vz * vz).sqrt();

        if speed <= 1.0e-4 {
            return;
        }

        let unit = (vx / speed, vy / speed, vz / speed);
        let length_squared = speed * speed * 0.000_327;
        let (mut ax, mut ay, mut az) = (0.0_f32, 0.0_f32, 0.0_f32);

        for source in sources {
            if source.magnitude <= 0.0 {
                continue;
            }

            let direction = source.direction;
            let dot = -(unit.0 * direction.x + unit.1 * direction.y + unit.2 * direction.z);

            if dot > 0.0 {
                let factor = dot * source.magnitude * length_squared;
                ax += direction.x * factor;
                ay += direction.y * factor;
                az += direction.z * factor;
            }
        }

        self.motion.speed += (forward.x * ax + forward.y * ay + forward.z * az) * dt;
        self.motion.lateral_speed += (right.x * ax + right.y * ay + right.z * az) * dt;
        self.motion.vertical_speed += (up.x * ax + up.y * ay + up.z * az) * dt;
    }

    /// Clamps forward speed to the authored aircraft speed scale when present.
    fn clamp_air_speed(&mut self, aero: &VehicleAero) {
        let max_speed = max_speed_metres_per_second(aero);

        if max_speed > 0.0 {
            self.motion.speed = self.motion.speed.clamp(-max_speed, max_speed);
        }
    }

    /// Ramps smoothed throttle toward its held target by one per-tick step.
    fn ramp_throttle(&mut self, step: f32) {
        let step = step.max(0.0);

        if self.motion.throttle < self.motion.thrust_target {
            self.motion.throttle = (self.motion.throttle + step).min(self.motion.thrust_target);
        } else if self.motion.throttle > self.motion.thrust_target {
            self.motion.throttle = (self.motion.throttle - step).max(self.motion.thrust_target);
        }

        if self.motion.throttle < IDLE_THROTTLE_THRESHOLD && self.motion.thrust_target == 0.0 {
            self.motion.throttle = 0.0;
        }
    }

    /// Smooths three aircraft control channels with loaded damping and plane speed scaling.
    fn smooth_air_controls(&mut self, physics: &VehiclePhysics, damping_scale: f32) {
        let details = &physics.details;
        let first = (details.steering_damping * damping_scale).clamp(0.0, 1.0);
        let second = (details.control_damping_second * damping_scale).clamp(0.0, 1.0);
        let third = (details.control_damping_third * damping_scale).clamp(0.0, 1.0);
        self.smooth_control_axis(0, first);
        self.smooth_control_axis(1, second);
        self.smooth_control_axis(2, third);
    }

    /// Smooths one control axis toward its target using one retention factor.
    fn smooth_control_axis(&mut self, axis: usize, retention: f32) {
        let target = match axis {
            0 => self.controls.target.first,
            1 => self.controls.target.second,
            _ => self.controls.target.third,
        };

        match axis {
            0 => {
                self.controls.current.first =
                    self.controls.current.first * retention + target * (1.0 - retention);
            }
            1 => {
                self.controls.current.second =
                    self.controls.current.second * retention + target * (1.0 - retention);
            }
            _ => {
                self.controls.current.third =
                    self.controls.current.third * retention + target * (1.0 - retention);
            }
        }
    }

    /// Applies yaw and local pitch/roll attitude increments in degrees per second.
    fn apply_local_attitude(&mut self, dt: f32, yaw_rate: f32, pitch_rate: f32, roll_rate: f32) {
        let yaw = SceneRotation::around_up((yaw_rate * dt).to_radians());
        let local = SceneRotation::around_local_x((pitch_rate * dt).to_radians())
            .combined(SceneRotation::around_local_z((roll_rate * dt).to_radians()));
        self.motion.rotation = yaw.combined(self.motion.rotation).combined(local);
    }

    /// Translates along the current forward axis, applying collision and vertical offset.
    fn advance_forward(&mut self, dt: f32, vertical_offset: f32, collision: &CollisionWorld) {
        let forward = forward_direction(self.motion.rotation);
        let distance = self.motion.speed * dt;
        let vertical = if self.motion.force_z {
            0.0
        } else {
            forward.y * distance + self.motion.vertical_speed * dt
        };
        let target = RenderPosition {
            x: self.motion.position.x + forward.x * distance,
            y: self.motion.position.y + vertical + vertical_offset,
            z: self.motion.position.z + forward.z * distance,
        };

        self.apply_world_move(target, collision, !self.motion.force_z);
    }

    /// Translates forward and laterally while applying vertical velocity and collision.
    fn advance_with_lateral(&mut self, dt: f32, collision: &CollisionWorld) {
        let forward = forward_direction(self.motion.rotation);
        let right = right_direction(self.motion.rotation);
        let forward_distance = self.motion.speed * dt;
        let right_distance = self.motion.lateral_speed * dt;
        let vertical = if self.motion.force_z {
            0.0
        } else {
            forward.y * forward_distance + self.motion.vertical_speed * dt
        };
        let target = RenderPosition {
            x: self.motion.position.x + forward.x * forward_distance + right.x * right_distance,
            y: self.motion.position.y + vertical,
            z: self.motion.position.z + forward.z * forward_distance + right.z * right_distance,
        };

        self.apply_world_move(target, collision, !self.motion.force_z);
    }

    /// Moves toward one target position, sliding along loaded collision surfaces.
    fn apply_world_move(
        &mut self,
        target: RenderPosition,
        collision: &CollisionWorld,
        allow_y: bool,
    ) {
        let start = self.motion.position;
        let mut end = target;

        if !allow_y {
            end.y = start.y;
        }

        let start_vector = world_vector(start);
        let end_vector = world_vector(end);
        let delta = end_vector.minus(start_vector);

        if delta.length() <= f64::EPSILON {
            return;
        }

        if let Some(hit) = collision.segment_hit(start_vector, end_vector)
            && hit.distance > MIN_BLOCKING_HIT
            && hit.distance < delta.length() - 0.001
        {
            self.motion.speed *= 0.25;
            self.slide_against_surface(start, end, hit, collision);
        } else {
            self.motion.position = end;
        }
    }

    /// Projects attempted motion onto one collision surface normal.
    fn slide_against_surface(
        &mut self,
        start: RenderPosition,
        end: RenderPosition,
        hit: igix_gameplay::player::SurfaceHit,
        collision: &CollisionWorld,
    ) {
        let delta = world_vector(end).minus(world_vector(start));
        let normal = hit.normal;
        let normal_length =
            (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();

        if normal_length <= 1.0e-9 {
            return;
        }

        let normalized = WorldVector::new(
            normal.x / normal_length,
            normal.y / normal_length,
            normal.z / normal_length,
        );
        let projection = delta.x * normalized.x + delta.y * normalized.y + delta.z * normalized.z;
        let slide = WorldVector::new(
            delta.x - normalized.x * projection,
            delta.y - normalized.y * projection,
            delta.z - normalized.z * projection,
        );
        let slide_length = (slide.x * slide.x + slide.y * slide.y + slide.z * slide.z).sqrt();

        if slide_length <= 1.0e-6 {
            return;
        }

        let target = RenderPosition {
            x: start.x + slide.x as f32,
            y: start.y + slide.y as f32,
            z: start.z + slide.z as f32,
        };

        if collision
            .segment_hit(world_vector(start), world_vector(target))
            .is_none()
        {
            self.motion.position = target;
        }
    }

    /// Builds one CarAI-derived control snapshot from the authored command queue.
    fn car_ai_control(&mut self) -> Option<VehicleControlInput> {
        for _ in 0..64 {
            let step = self
                .descriptor
                .route_commands
                .get(self.controls.route_index)
                .cloned()?;

            self.controls.car_ai_status.active = true;
            self.controls.car_ai_status.command = step.command;
            self.controls.car_ai_status.parameter = step.parameter;
            self.controls.car_ai_status.status_counter =
                self.controls.car_ai_status.status_counter.wrapping_add(1);

            let Some(command_kind) = CarAiCommandKind::from_code(step.command) else {
                self.controls.route_index += 1;

                continue;
            };

            match command_kind {
                CarAiCommandKind::Speed => {
                    self.controls.requested_speed = step.parameter.max(0) as f32;
                    self.controls.car_ai_status.requested_speed = self.controls.requested_speed;
                    self.controls.route_index += 1;
                }
                CarAiCommandKind::Delay => {
                    self.controls.route_wait_counter += 1;

                    let wait = u32::try_from(step.parameter.max(0)).unwrap_or(0);

                    if self.controls.route_wait_counter > wait {
                        self.controls.route_wait_counter = 0;
                        self.controls.route_index += 1;

                        continue;
                    }

                    return Some(self.car_ai_stopped_control(1.0));
                }
                CarAiCommandKind::Halt | CarAiCommandKind::HaltAlternate => {
                    self.controls.car_ai_status.halted = true;
                    self.controls.car_ai_status.steering = 1.0;
                    self.controls.car_ai_status.throttle = 0.0;

                    return Some(self.car_ai_stopped_control(1.0));
                }
                CarAiCommandKind::Drive | CarAiCommandKind::DriveAlternate => {
                    let Some(target) = step.node else {
                        self.controls.route_index += 1;
                        continue;
                    };
                    let delta_x = target.x - self.motion.position.x;
                    let delta_y = target.y - self.motion.position.y;
                    let delta_z = target.z - self.motion.position.z;
                    let distance_squared =
                        delta_x * delta_x + delta_y * delta_y + delta_z * delta_z;

                    if distance_squared <= CAR_AI_NODE_RADIUS * CAR_AI_NODE_RADIUS {
                        self.controls.route_index += 1;
                        self.controls.route_wait_counter = 0;
                        continue;
                    }

                    let forward = forward_direction(self.motion.rotation);
                    let target_yaw = (-delta_x).atan2(-delta_z);
                    let current_yaw = (-forward.x).atan2(-forward.z);
                    let heading_error = wrap_heading(target_yaw - current_yaw);
                    let steering = (heading_error / CAR_AI_STEER_DEADZONE).clamp(-1.0, 1.0);
                    let speed = self.motion.speed.abs();
                    let difference = self.controls.requested_speed - speed;
                    let throttle = (difference * 0.01 + self.motion.throttle).clamp(0.0, 1.0);

                    self.controls.car_ai_status.halted = false;
                    self.controls.car_ai_status.steering = steering;
                    self.controls.car_ai_status.throttle = throttle;
                    self.controls.car_ai_status.requested_speed = self.controls.requested_speed;

                    let mut parameters = vec![0.0; 32];
                    parameters[0] = steering;
                    parameters[1] = throttle;
                    parameters[3] = -1.0;
                    parameters[4] = -1.0;

                    return Some(VehicleControlInput {
                        raw_task_index: self.descriptor.raw_task_index,
                        running: true,
                        parameters,
                    });
                }
            }
        }

        None
    }

    /// Builds one stopped CarAI control snapshot with full steering.
    fn car_ai_stopped_control(&mut self, steering: f32) -> VehicleControlInput {
        let mut parameters = vec![0.0; 32];
        parameters[0] = steering;
        parameters[1] = 0.0;
        parameters[3] = 1.0;
        parameters[4] = -1.0;

        VehicleControlInput {
            raw_task_index: self.descriptor.raw_task_index,
            running: true,
            parameters,
        }
    }

    /// Reports whether a CarAI route command remains to execute.
    fn has_active_car_ai_route(&self) -> bool {
        self.controls.route_index < self.descriptor.route_commands.len()
    }

    /// Applies damage and starts the explosion countdown when health is exhausted.
    fn apply_damage_amount(&mut self, amount: f32) {
        if self.life.exploded || !amount.is_finite() || amount <= 0.0 {
            return;
        }

        self.life.damage += amount;

        let health = self.descriptor.physics.details.max_health;
        let threshold = if health > 0.0 {
            health
        } else {
            self.descriptor.physics.mass.max(1.0) * 10.0
        };

        if self.life.damage >= threshold {
            self.detonate();
        }
    }

    /// Returns the current root transform.
    fn transform(&self) -> SceneTransform {
        SceneTransform {
            translation: self.motion.position,
            rotation: self.motion.rotation,
        }
    }

    /// Returns the interpolated root transform between the last two fixed ticks.
    fn sampled_transform(&self, alpha: f32) -> SceneTransform {
        let alpha = alpha.clamp(0.0, 1.0);
        let previous = self.motion.previous_position;
        let current = self.motion.position;

        SceneTransform {
            translation: RenderPosition {
                x: previous.x + (current.x - previous.x) * alpha,
                y: previous.y + (current.y - previous.y) * alpha,
                z: previous.z + (current.z - previous.z) * alpha,
            },
            rotation: interpolate_rotation(
                self.motion.previous_rotation,
                self.motion.rotation,
                alpha,
            ),
        }
    }

    /// Starts the explosion countdown for one vehicle.
    fn detonate(&mut self) {
        if self.life.exploded {
            return;
        }

        self.life.exploded = true;
        self.life.explosion_timer = Some(self.explosion_delay_ticks());
        self.motion.speed = 0.0;
        self.motion.lateral_speed = 0.0;
        self.motion.vertical_speed = 0.0;
    }

    /// Returns the loaded explosion countdown length in 30 Hz ticks.
    fn explosion_delay_ticks(&self) -> u32 {
        let has_parts = !self
            .descriptor
            .physics
            .details
            .effects
            .explosion_bone_indices
            .is_empty();

        match self.descriptor.kind {
            VehicleKind::Car if has_parts => 30,
            VehicleKind::Car => 10,
            VehicleKind::Heli => 30,
            VehicleKind::Plane => 10,
        }
    }

    /// Advances one explosion countdown tick and marks the vehicle destroyed at zero.
    fn advance_explosion(&mut self) {
        let Some(timer) = &mut self.life.explosion_timer else {
            return;
        };

        *timer = timer.saturating_sub(1);

        if *timer == 0 {
            self.life.destroyed = true;
        }
    }

    /// Builds one loaded sound state for this vehicle when a definition name exists.
    fn sound_state(&self) -> Option<VehicleSoundState> {
        let sound_name = self.descriptor.physics.details.effects.sound_name.clone()?;
        let throttle = self.motion.throttle.max(0.0);
        let active =
            !self.life.exploded && !self.life.destroyed && throttle > VEHICLE_SOUND_ACTIVE_THROTTLE;
        let speed_ratio = (self.motion.speed.abs() * 0.1).clamp(0.0, 1.0);

        Some(VehicleSoundState {
            raw_task_index: self.descriptor.raw_task_index,
            sound_name,
            position: self.motion.position,
            active,
            parameters: vec![throttle.min(1.0), f32::from(active), speed_ratio],
        })
    }
}

/// Reads one control channel clamped to the normalized `-1..=1` range.
fn clamped_parameter(parameter: &impl Fn(usize) -> f32, slot: usize) -> f32 {
    parameter(slot).clamp(-1.0, 1.0)
}

/// Returns the horizontal forward (-Z) direction of one vehicle rotation.
fn forward_direction(rotation: SceneRotation) -> SceneDirection {
    rotation.rotate_direction(SceneDirection::horizontal(0.0, -1.0))
}

/// Returns the horizontal right (+X) direction of one vehicle rotation.
fn right_direction(rotation: SceneRotation) -> SceneDirection {
    rotation.rotate_direction(SceneDirection::horizontal(1.0, 0.0))
}

/// Converts authored raw speed axes into local forward/right/up speed components.
fn initial_motion_velocity(rotation: SceneRotation, authored: VehicleVector) -> MotionVelocity {
    let velocity = SceneDirection {
        x: authored.x,
        y: authored.z,
        z: -authored.y,
    };
    let forward = forward_direction(rotation);
    let right = right_direction(rotation);
    let up = rotation.rotate_direction(SceneDirection::up());

    MotionVelocity {
        forward: velocity.x * forward.x + velocity.y * forward.y + velocity.z * forward.z,
        lateral: velocity.x * right.x + velocity.y * right.y + velocity.z * right.z,
        vertical: velocity.x * up.x + velocity.y * up.y + velocity.z * up.z,
    }
}

/// Converts authored aircraft speed scale into metres per second.
fn max_speed_metres_per_second(aero: &VehicleAero) -> f32 {
    if aero.max_speed_raw <= 0.0 {
        0.0
    } else {
        aero.max_speed_raw * AIRCRAFT_SPEED_FACTOR / RAW_UNITS_PER_METRE
    }
}

/// Wraps one heading error into the `-pi..=pi` interval.
fn wrap_heading(mut heading_error: f32) -> f32 {
    while heading_error > std::f32::consts::PI {
        heading_error -= std::f32::consts::TAU;
    }

    while heading_error < -std::f32::consts::PI {
        heading_error += std::f32::consts::TAU;
    }

    heading_error
}

/// Normalized linear quaternion interpolation between two rotations.
fn interpolate_rotation(start: SceneRotation, end: SceneRotation, alpha: f32) -> SceneRotation {
    let dot = start.x * end.x + start.y * end.y + start.z * end.z + start.w * end.w;
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let end = SceneRotation {
        x: end.x * sign,
        y: end.y * sign,
        z: end.z * sign,
        w: end.w * sign,
    };
    let x = start.x + (end.x - start.x) * alpha;
    let y = start.y + (end.y - start.y) * alpha;
    let z = start.z + (end.z - start.z) * alpha;
    let w = start.w + (end.w - start.w) * alpha;
    let length = (x * x + y * y + z * z + w * w).sqrt();

    if length <= f32::EPSILON {
        return SceneRotation::identity();
    }

    SceneRotation {
        x: x / length,
        y: y / length,
        z: z / length,
        w: w / length,
    }
}

impl VehicleRuntime {
    /// Advances the runtime by real elapsed seconds at fixed 30 Hz ticks.
    pub fn step(
        &mut self,
        delta_seconds: f32,
        controls: &[VehicleControlInput],
        collision: &CollisionWorld,
    ) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        self.accumulator += delta_seconds;

        let mut ticks = 0;

        while self.accumulator >= FIXED_STEP && ticks < MAX_TICKS_PER_UPDATE {
            self.accumulator -= FIXED_STEP;
            ticks += 1;
            self.step_tick(controls, collision);
        }

        if ticks == MAX_TICKS_PER_UPDATE {
            self.accumulator = 0.0;
        }
    }

    /// Returns the current fixed-step interpolation fraction in `0..=1`.
    #[must_use]
    pub fn interpolation_alpha(&self) -> f32 {
        (self.accumulator / FIXED_STEP).clamp(0.0, 1.0)
    }

    /// Advances every vehicle and train by exactly one 30 Hz tick.
    pub fn step_tick(&mut self, controls: &[VehicleControlInput], collision: &CollisionWorld) {
        let controls_by_task: HashMap<usize, &VehicleControlInput> = controls
            .iter()
            .map(|control| (control.raw_task_index, control))
            .collect();

        for state in &mut self.vehicles {
            state.motion.previous_position = state.motion.position;
            state.motion.previous_rotation = state.motion.rotation;

            if state.life.exploded {
                state.advance_explosion();

                continue;
            }

            let control = controls_by_task
                .get(&state.descriptor.raw_task_index)
                .copied();
            let direct_running = control.is_some_and(|control| control.running);
            let route_running = !direct_running && state.has_active_car_ai_route();
            let running = direct_running || route_running;
            let just_started = running && !state.life.was_running;

            state.life.running = running;

            if just_started {
                state.reset();
                state.life.was_running = running;

                continue;
            }

            state.life.was_running = running;

            if let Some(control) = control.filter(|control| control.running) {
                state.controls.car_ai_status.active = false;
                state.apply_control(control);
                state.step(collision);
            } else if route_running {
                if let Some(route_control) = state.car_ai_control() {
                    state.apply_control(&route_control);
                    state.step(collision);
                } else {
                    state.controls.car_ai_status.active = false;
                    state.life.running = false;
                    state.life.was_running = false;
                }
            } else {
                state.controls.car_ai_status.active = false;
            }
        }

        for train in &mut self.trains {
            let lead_task = train
                .plan
                .raw_task_indices()
                .first()
                .copied()
                .unwrap_or(usize::MAX);
            let control = controls_by_task.get(&lead_task).copied();
            let running = control.is_some_and(|control| control.running);
            let target = control.and_then(|control| {
                control
                    .parameters
                    .first()
                    .copied()
                    .filter(|value| *value != -1.0)
            });

            train.running = running;

            if train.exploded {
                train.plan.step_travel(&mut train.travel, false, None);
                train.sound_active = false;
                train.sound_factor = TRAIN_LOOP_MIN_GAIN;

                continue;
            }

            train.plan.step_travel(&mut train.travel, running, target);
            train.sound_active = running && train.travel.throttle > 0.001;
            train.sound_factor =
                (train.travel.throttle * TRAIN_LOOP_GAIN_SCALE).clamp(TRAIN_LOOP_MIN_GAIN, 1.0);
        }
    }

    /// Builds sampled placement updates at the latest fixed-tick poses.
    #[must_use]
    pub fn sample_updates(&self) -> Vec<DynamicPlacementUpdate> {
        self.sample_updates_interpolated(1.0)
    }

    /// Builds render-interpolated placement updates between the last two fixed ticks.
    #[must_use]
    pub fn sample_updates_interpolated(&self, alpha: f32) -> Vec<DynamicPlacementUpdate> {
        let alpha = alpha.clamp(0.0, 1.0);
        let mut transforms = HashMap::new();

        for state in &self.vehicles {
            let transform = if alpha >= 1.0 {
                state.transform()
            } else {
                state.sampled_transform(alpha)
            };
            transforms.insert(state.descriptor.placement_index, transform);
        }

        for train in &self.trains {
            for sample in train.plan.sample_state_interpolated(&train.travel, alpha) {
                let Some((&placement_index, _)) = train
                    .placement_indices
                    .iter()
                    .zip(train.plan.raw_task_indices())
                    .find(|(_, raw)| **raw == sample.raw_task_index)
                else {
                    continue;
                };
                transforms.insert(placement_index, sample.transform);
            }
        }

        let mut updates = transforms
            .iter()
            .map(|(&placement_index, &transform)| {
                DynamicPlacementUpdate::builder()
                    .placement_index(placement_index)
                    .transform(transform)
                    .build()
            })
            .collect::<Vec<_>>();

        for follower in &self.followers {
            let Some(&parent) = transforms.get(&follower.parent_index) else {
                continue;
            };
            updates.push(
                DynamicPlacementUpdate::builder()
                    .placement_index(follower.placement_index)
                    .transform(parent.compose(follower.local_translation, follower.local_rotation))
                    .build(),
            );
        }

        updates.sort_by_key(|update| update.placement_index);

        updates
    }

    /// Returns loaded vehicle and train sound source states.
    #[must_use]
    pub fn sound_states(&self) -> Vec<VehicleSoundState> {
        let mut states: Vec<VehicleSoundState> = self
            .vehicles
            .iter()
            .filter_map(VehicleState::sound_state)
            .collect();

        for train in &self.trains {
            let samples = train.plan.sample_state(&train.travel);
            let multiple_cars = train.plan.raw_task_indices().len() > 1;

            for (index, sample) in samples.into_iter().enumerate() {
                let sound_name = if index == 0 && multiple_cars {
                    TRAIN_LEAD_LOOP_SOUND
                } else {
                    TRAIN_TRAILER_LOOP_SOUND
                };

                states.push(VehicleSoundState {
                    raw_task_index: sample.raw_task_index,
                    sound_name: sound_name.to_owned(),
                    position: sample.transform.translation,
                    active: train.sound_active,
                    parameters: vec![train.sound_factor, f32::from(train.sound_active)],
                });
            }
        }

        states
    }

    /// Returns current CarAI status for one vehicle target.
    #[must_use]
    pub fn car_ai_status(&self, raw_task_index: usize) -> Option<&VehicleCarAiStatus> {
        self.vehicles
            .iter()
            .find(|state| state.descriptor.raw_task_index == raw_task_index)
            .map(|state| &state.controls.car_ai_status)
    }

    /// Returns decoded CarAI route commands for one vehicle target.
    #[must_use]
    pub fn car_ai_route_commands(&self, raw_task_index: usize) -> Option<&[CarAiRouteCommand]> {
        self.vehicles
            .iter()
            .find(|state| state.descriptor.raw_task_index == raw_task_index)
            .map(|state| state.descriptor.route_commands.as_slice())
    }

    /// Applies damage to one vehicle and triggers explosion when health is exhausted.
    pub fn apply_damage(&mut self, raw_task_index: usize, amount: f32) {
        for state in &mut self.vehicles {
            if state.descriptor.raw_task_index == raw_task_index {
                state.apply_damage_amount(amount);
            }
        }
    }

    /// Reports whether one vehicle target has started its explosion countdown.
    #[must_use]
    pub fn is_exploded(&self, raw_task_index: usize) -> bool {
        self.vehicles
            .iter()
            .any(|state| state.descriptor.raw_task_index == raw_task_index && state.life.exploded)
            || self.trains.iter().any(|train| {
                train.exploded && train.plan.raw_task_indices().contains(&raw_task_index)
            })
    }

    /// Reports whether one vehicle target completed its explosion countdown.
    #[must_use]
    pub fn is_destroyed(&self, raw_task_index: usize) -> bool {
        self.vehicles
            .iter()
            .any(|state| state.descriptor.raw_task_index == raw_task_index && state.life.destroyed)
            || self.trains.iter().any(|train| {
                train.destroyed && train.plan.raw_task_indices().contains(&raw_task_index)
            })
    }

    /// Detonates one vehicle or train target by raw mission task index.
    pub fn detonate(&mut self, raw_task_index: usize) {
        for state in &mut self.vehicles {
            if state.descriptor.raw_task_index == raw_task_index {
                state.detonate();
            }
        }

        for train in &mut self.trains {
            if train.plan.raw_task_indices().contains(&raw_task_index) {
                train.exploded = true;
                train.sound_active = false;
            }
        }
    }
}

/// Converts one render-local position into gameplay world coordinates.
fn world_vector(point: RenderPosition) -> WorldVector {
    let RenderPosition { x, y, z } = point;

    WorldVector::new(f64::from(x), f64::from(y), f64::from(z))
}

/// Builds one vehicle descriptor from a static model record and placement.
fn build_descriptor(
    record: &igix_mission::StaticModelRecord,
    placements: &[crate::model::ModelPlacement],
    model_meshes: &[ModelMesh],
    wheel_models: &[String],
    definitions: Option<&GameplayDefinitions>,
    routes: &HashMap<i32, CarAiSchedule>,
) -> Option<VehicleDescriptor> {
    let kind = match record.kind {
        StaticModelKind::Car => VehicleKind::Car,
        StaticModelKind::Heli => VehicleKind::Heli,
        StaticModelKind::Plane => VehicleKind::Plane,
        _ => return None,
    };
    let StaticModelMotion::Vehicle { motion } = &record.motion else {
        return None;
    };
    let placement_index = find_vehicle_placement(record, placements)?;
    let placement = placements.get(placement_index)?;
    let physics = decode_record_physics(
        record,
        kind,
        placement.mesh_index,
        model_meshes,
        wheel_models,
        definitions,
    );
    let schedule = routes
        .get(&record.header.task_id)
        .cloned()
        .unwrap_or_default();

    Some(VehicleDescriptor {
        raw_task_index: record.header.raw_task_index,
        placement_index,
        kind,
        initial: placement.transform,
        original_thrust: motion.original_thrust,
        initial_speed: VehicleVector {
            x: motion.speed.x,
            y: motion.speed.y,
            z: motion.speed.z,
        },
        physics,
        route: schedule.nodes,
        route_commands: schedule.commands,
        options: motion.options.clone(),
    })
}

/// Decodes one vehicle's physics definition and binds loaded wheel model anchors.
fn decode_record_physics(
    record: &igix_mission::StaticModelRecord,
    kind: VehicleKind,
    mesh_index: usize,
    model_meshes: &[ModelMesh],
    wheel_models: &[String],
    definitions: Option<&GameplayDefinitions>,
) -> VehiclePhysics {
    let definition = definitions.and_then(|definitions| {
        definitions
            .physics_objects
            .iter()
            .find(|item| item.spec.model.eq_ignore_ascii_case(&record.model))
    });
    let mut physics = decode_physics(definition, kind);

    assign_wheel_anchors(&mut physics, model_meshes, mesh_index, wheel_models);

    physics
}

/// Collects authored wheel model stems from loaded physics definitions.
fn wheel_model_names(definitions: Option<&GameplayDefinitions>) -> Vec<String> {
    let Some(definitions) = definitions else {
        return Vec::new();
    };

    definitions
        .physics_objects
        .iter()
        .filter(|definition| {
            definition
                .task_type
                .as_symbol()
                .is_some_and(|symbol| symbol.ends_with("WHEEL"))
        })
        .map(|definition| definition.spec.model.to_ascii_lowercase())
        .collect()
}

/// Copies loaded model attachment anchors into decoded wheel entries.
fn assign_wheel_anchors(
    physics: &mut VehiclePhysics,
    model_meshes: &[ModelMesh],
    mesh_index: usize,
    wheel_models: &[String],
) {
    let Some(mesh) = model_meshes.get(mesh_index) else {
        return;
    };
    let anchors: Vec<RenderPosition> = mesh
        .attachments
        .iter()
        .filter(|attachment| {
            let name = attachment.name.to_ascii_lowercase();

            wheel_models.contains(&name)
        })
        .map(|attachment| attachment.translation)
        .collect();

    for (wheel, anchor) in physics.details.wheels.iter_mut().zip(anchors) {
        wheel.local_position = Some(anchor);
    }
}

/// Resolves one vehicle placement index from mission record metadata.
fn find_vehicle_placement(
    record: &igix_mission::StaticModelRecord,
    placements: &[crate::model::ModelPlacement],
) -> Option<usize> {
    let expected_kind = crate::model::PlacementKind::from_task_placement(record.kind.placement());

    for (index, placement) in placements.iter().enumerate() {
        let matches_task = placement.raw_task_index == record.header.raw_task_index;
        let matches_kind = placement.kind == expected_kind;
        let matches_model = placement.model_name.eq_ignore_ascii_case(&record.model);
        let is_root = placement.attachment_path.is_empty();

        if matches_task && matches_kind && matches_model && is_root {
            return Some(index);
        }
    }

    None
}

/// Builds CarAI route schedules keyed by referenced car task id.
fn build_car_ai_routes(
    mission: &igix_mission::MissionData,
    origin_engine: EnginePosition,
) -> HashMap<i32, CarAiSchedule> {
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let graphs = graph_lookup(mission);
    let paths = path_lookup(mission);
    let commands = command_lookup(mission);
    let mut routes = HashMap::new();

    for raw in &mission.world_state.raw_tasks {
        if raw.type_name != "CarAI" {
            continue;
        }

        if let Some(route) = car_ai_route(raw, &tree, &graphs, &paths, &commands, origin_engine) {
            routes.insert(route.car_id, route.schedule);
        }
    }

    routes
}

/// Indexes loaded AI graphs by script task id.
fn graph_lookup(mission: &igix_mission::MissionData) -> HashMap<i32, &igix_mission::AiGraphRecord> {
    let mut graphs = HashMap::new();

    for graph in &mission.summary_state.ai_graphs {
        graphs.insert(graph.task_id(), graph);
    }

    graphs
}

/// Indexes loaded patrol paths by script task id.
fn path_lookup(
    mission: &igix_mission::MissionData,
) -> HashMap<i32, &igix_mission::PatrolPathRecord> {
    let mut paths = HashMap::new();

    for path in &mission.model_state.patrol_paths {
        paths.insert(path.header.task_id, path);
    }

    paths
}

/// Indexes loaded patrol commands by raw task index.
fn command_lookup(mission: &igix_mission::MissionData) -> HashMap<usize, &PatrolPathCommandRecord> {
    let mut commands = HashMap::new();

    for command in &mission.model_state.patrol_commands {
        commands.insert(command.header.raw_task_index, command);
    }

    commands
}

/// Resolved CarAI route node list and ordered command schedule.
#[derive(Debug, Clone, Default)]
struct CarAiSchedule {
    /// Render-local route node positions in authored command order.
    nodes: Vec<RenderPosition>,

    /// Full authored command sequence including delays, speed and halt steps.
    commands: Vec<CarAiRouteCommand>,
}

/// Owned car task id and resolved route schedule for one CarAI graph.
struct CarAiRoute {
    /// Target car task id referenced by the CarAI task.
    car_id: i32,

    /// Resolved route nodes and commands.
    schedule: CarAiSchedule,
}

/// Resolves one CarAI task into its car id and render-local route schedule.
fn car_ai_route(
    raw: &igix_mission::RawTask,
    tree: &TaskTree,
    graphs: &HashMap<i32, &igix_mission::AiGraphRecord>,
    paths: &HashMap<i32, &igix_mission::PatrolPathRecord>,
    commands: &HashMap<usize, &PatrolPathCommandRecord>,
    origin_engine: EnginePosition,
) -> Option<CarAiRoute> {
    let car_id = raw.arguments.get(3).and_then(raw_int)?;
    let graph_id = raw.arguments.get(4).and_then(raw_int)?;
    let route_id = raw.arguments.get(5).and_then(raw_int)?;
    let graph = graphs.get(&graph_id).copied()?;
    let path = paths.get(&route_id).copied()?;
    let mut schedule = CarAiSchedule::default();

    for child in tree.children(path.header.raw_task_index) {
        let Some(command) = commands.get(child).copied() else {
            continue;
        };
        let node = route_command_position(graph, command, origin_engine);

        if let Some(point) = node {
            schedule.nodes.push(point);
        }

        schedule.commands.push(CarAiRouteCommand {
            command: command.command,
            parameter: command.parameter,
            node,
        });
    }

    Some(CarAiRoute { car_id, schedule })
}

/// Converts one route node command into a render-local position.
fn route_command_position(
    graph: &igix_mission::AiGraphRecord,
    command: &PatrolPathCommandRecord,
    origin_engine: EnginePosition,
) -> Option<RenderPosition> {
    if !matches!(command.command, 2 | 3) {
        return None;
    }

    let raw_point = graph.node_world_raw(command.parameter)?;
    let raw = RawPosition {
        x: raw_point.x,
        y: raw_point.y,
        z: raw_point.z,
    };
    let engine = raw.to_engine().rebase(origin_engine);

    Some(RenderPosition {
        x: engine.x,
        y: engine.y,
        z: engine.z,
    })
}

/// Reads one raw script integer argument.
fn raw_int(value: &igix_qvm::Value) -> Option<i32> {
    match value {
        igix_qvm::Value::Int { value } => Some(*value),
        _ => None,
    }
}

/// Decodes the loaded physics payload fields used by the runtime.
fn decode_physics(
    definition: Option<&PhysicsObjectDefinition>,
    kind: VehicleKind,
) -> VehiclePhysics {
    let Some(definition) = definition else {
        return VehiclePhysics::default();
    };
    let payload = &definition.spec.payload;
    let primary = definition.spec.primary_tuning.max(1.0);
    let header = decode_header(payload);

    match kind {
        VehicleKind::Car => decode_car_physics(payload, primary, &header),
        VehicleKind::Heli => decode_air_physics(payload, primary, kind, &header),
        VehicleKind::Plane => decode_air_physics(payload, primary, kind, &header),
    }
}

/// Decodes the shared ten-value header, force-source records and trailing scalars.
fn decode_header(payload: &[DataValue]) -> PhysicsHeader {
    let value = |index: usize| payload_number(payload, index).unwrap_or(0.0);
    let decoded = decode_force_sources(payload);

    PhysicsHeader {
        primary_health: value(0),
        first_scale: value(1),
        first_damping: value(2),
        second_scale: value(3),
        second_damping: value(4),
        third_scale: value(5),
        third_damping: value(6),
        drive_tuning: value(7),
        high_thrust: value(8),
        low_thrust: value(9),
        force_sources: decoded.sources,
        cursor: decoded.cursor,
    }
}

/// Decodes authored distributed force source records after the header values.
fn decode_force_sources(payload: &[DataValue]) -> DecodedForceSources {
    let count = payload_i32(payload, 10)
        .unwrap_or(0)
        .clamp(0, MAX_FORCE_SOURCES as i32) as usize;
    let mut cursor = 11;
    let mut force_sources = Vec::with_capacity(count);

    for _ in 0..count {
        if cursor + 7 > payload.len() {
            break;
        }

        force_sources.push(decode_force_source(payload, cursor));
        cursor += 7;
    }

    cursor = (cursor + 3).min(payload.len());

    DecodedForceSources {
        sources: force_sources,
        cursor,
    }
}

/// Decodes one seven-value force record into engine-local coordinates.
fn decode_force_source(payload: &[DataValue], cursor: usize) -> VehicleForceSource {
    let value = |index: usize| payload_number(payload, index).unwrap_or(0.0);
    let raw_x = value(cursor + 1);
    let raw_y = value(cursor + 2);
    let raw_z = value(cursor + 3);
    let raw_dx = value(cursor + 4);
    let raw_dy = value(cursor + 5);
    let raw_dz = value(cursor + 6);
    let length = (raw_dx * raw_dx + raw_dz * raw_dz + raw_dy * raw_dy).sqrt();
    let scale = if length > 1.0e-6 { 1.0 / length } else { 0.0 };

    VehicleForceSource {
        magnitude: value(cursor),
        position: RenderPosition {
            x: raw_x,
            y: raw_z,
            z: -raw_y,
        },
        direction: VehicleVector {
            x: raw_dx * scale,
            y: raw_dz * scale,
            z: -raw_dy * scale,
        },
    }
}

/// Decodes car handling fields, wheel entries and authored effect metadata.
fn decode_car_physics(
    payload: &[DataValue],
    primary: f32,
    header: &PhysicsHeader,
) -> VehiclePhysics {
    let decoded_wheels = decode_wheel_entries(payload, header.cursor);
    let decoded_effects = decode_car_effects(payload, decoded_wheels.cursor);
    let wheels = decoded_wheels.wheels;
    let driven = wheels.iter().any(|wheel| wheel.driven);
    let max_steer = wheels
        .iter()
        .map(|wheel| wheel.max_steer_degrees)
        .fold(header.third_scale, f32::max);
    let damping = header.third_damping.clamp(0.0, 1.0);

    VehiclePhysics {
        mass: primary,
        engine_force: header.drive_tuning,
        drag: header.low_thrust.clamp(0.01, 1.0),
        control_damping: damping,
        max_steer_degrees: max_steer.max(0.0),
        thrust_up: 0.1,
        thrust_down: 0.1,
        wheel_count: wheels.len(),
        driven_wheel: driven,
        details: VehiclePhysicsDetails {
            steering_damping: damping,
            throttle_damping: header.high_thrust.clamp(0.0, 1.0),
            control_damping_second: damping,
            control_damping_third: damping,
            wheels,
            force_sources: header.force_sources.clone(),
            aero: VehicleAero::default(),
            suspension_offset_metres: decoded_effects.suspension_offset_metres,
            effects: decoded_effects.effects,
            child_indices: Vec::new(),
            max_health: header.primary_health,
        },
    }
}

/// Decodes one car's six-field wheel entries and returns the following cursor.
fn decode_wheel_entries(payload: &[DataValue], start: usize) -> DecodedWheels {
    let count = payload_i32(payload, start).unwrap_or(0).clamp(0, 16) as usize;
    let mut cursor = start + 1;
    let mut wheels = Vec::with_capacity(count);

    for _ in 0..count {
        if cursor + 6 > payload.len() {
            break;
        }

        wheels.push(VehicleWheel {
            steering: payload_i32(payload, cursor).unwrap_or(0) != 0,
            driven: payload_i32(payload, cursor + 1).unwrap_or(0) != 0,
            max_steer_degrees: payload_number(payload, cursor + 2).unwrap_or(0.0),
            node_index: payload_i32(payload, cursor + 3).unwrap_or(0),
            probe_range_metres: payload_number(payload, cursor + 4).unwrap_or(0.0),
            support_stiffness: payload_number(payload, cursor + 5).unwrap_or(0.0),
            local_position: None,
        });
        cursor += 6;
    }

    DecodedWheels { wheels, cursor }
}

/// Decodes the car suspension offset, sound name, explosion bones and smoke model.
fn decode_car_effects(payload: &[DataValue], start: usize) -> DecodedCarEffects {
    let suspension_offset_metres = payload_number(payload, start).unwrap_or(0.0);
    let mut cursor = start + 3;
    let sound_name = payload_text(payload, cursor).filter(|name| !name.is_empty());
    cursor += 1;

    let bone_count = payload_i32(payload, cursor).unwrap_or(0).clamp(0, 64) as usize;
    cursor += 1;

    let mut bones = Vec::with_capacity(bone_count);

    for index in 0..bone_count {
        if let Some(bone) = payload_i32(payload, cursor + index) {
            bones.push(bone);
        }
    }

    cursor += bone_count;

    let smoke_model = payload_text(payload, cursor).filter(|name| !name.is_empty());

    DecodedCarEffects {
        suspension_offset_metres,
        effects: VehicleEffects {
            sound_name,
            explosion_bone_indices: bones,
            smoke_model,
        },
    }
}

/// Decodes helicopter or plane handling, flight scales, forces and effects.
fn decode_air_physics(
    payload: &[DataValue],
    primary: f32,
    kind: VehicleKind,
    header: &PhysicsHeader,
) -> VehiclePhysics {
    let decoded = decode_air_effects(payload, kind, header.cursor);
    let first_damping = header.first_damping.clamp(0.0, 1.0);

    VehiclePhysics {
        mass: primary,
        engine_force: primary,
        drag: DEFAULT_DRAG,
        control_damping: first_damping,
        max_steer_degrees: 0.0,
        thrust_up: header.high_thrust.max(0.0),
        thrust_down: header.low_thrust.max(0.0),
        wheel_count: 0,
        driven_wheel: false,
        details: VehiclePhysicsDetails {
            steering_damping: first_damping,
            throttle_damping: 0.0,
            control_damping_second: header.second_damping.clamp(0.0, 1.0),
            control_damping_third: header.third_damping.clamp(0.0, 1.0),
            wheels: Vec::new(),
            force_sources: header.force_sources.clone(),
            aero: VehicleAero {
                vertical_scale: header.first_scale,
                lateral_scale: header.second_scale,
                yaw_scale: header.third_scale,
                max_speed_raw: header.drive_tuning,
            },
            suspension_offset_metres: 0.0,
            effects: decoded.effects,
            child_indices: decoded.child_indices,
            max_health: header.primary_health,
        },
    }
}

/// Decoded aircraft effect metadata and helicopter part bone indices.
struct DecodedAirEffects {
    /// Parsed sound, explosion bone and smoke metadata.
    effects: VehicleEffects,

    /// Authored helicopter part or object bone indices.
    child_indices: Vec<i32>,
}

/// Decodes aircraft effects and optional helicopter index arrays.
fn decode_air_effects(
    payload: &[DataValue],
    kind: VehicleKind,
    cursor: usize,
) -> DecodedAirEffects {
    let arrays = if kind == VehicleKind::Heli {
        decode_heli_arrays(payload, cursor)
    } else {
        HeliPayloadArrays {
            child_indices: Vec::new(),
            explosion_bones: Vec::new(),
        }
    };
    let sound_name = (kind == VehicleKind::Heli).then(|| "helicopter_1".to_owned());

    DecodedAirEffects {
        effects: VehicleEffects {
            sound_name,
            explosion_bone_indices: arrays.explosion_bones,
            smoke_model: None,
        },
        child_indices: arrays.child_indices,
    }
}

/// Decodes the two trailing helicopter child/explosion index arrays.
fn decode_heli_arrays(payload: &[DataValue], start: usize) -> HeliPayloadArrays {
    let first_count = payload_i32(payload, start).unwrap_or(0).clamp(0, 64) as usize;
    let mut cursor = start + 1;
    let child_indices = collect_i32(payload, cursor, first_count);
    cursor += first_count;

    let second_count = payload_i32(payload, cursor).unwrap_or(0).clamp(0, 64) as usize;
    cursor += 1;

    let explosion_bones = collect_i32(payload, cursor, second_count);

    HeliPayloadArrays {
        child_indices,
        explosion_bones,
    }
}

/// Reads an index array of authored integer values.
fn collect_i32(payload: &[DataValue], start: usize, count: usize) -> Vec<i32> {
    let mut output = Vec::with_capacity(count);

    for index in 0..count {
        if let Some(value) = payload_i32(payload, start + index) {
            output.push(value);
        }
    }

    output
}

/// Reads one integer payload field.
fn payload_i32(payload: &[DataValue], index: usize) -> Option<i32> {
    payload.get(index).and_then(DataValue::as_i32)
}

/// Reads one finite numeric payload field with integer/float fallback.
fn payload_number(payload: &[DataValue], index: usize) -> Option<f32> {
    payload.get(index).and_then(DataValue::as_f32)
}

/// Copies one authored text payload field, returning `None` when omitted or non-text.
fn payload_text(payload: &[DataValue], index: usize) -> Option<String> {
    payload
        .get(index)
        .and_then(DataValue::as_text)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::{CharacterBehavior, DynamicPlacement};
    use crate::model::PlacementKind;
    use igix_gameplay::player::{CollisionBox, CollisionWorld};

    fn int(value: i32) -> DataValue {
        DataValue::Int { value }
    }

    fn float(value: f32) -> DataValue {
        DataValue::Float { value }
    }

    fn text(value: &str) -> DataValue {
        DataValue::Text {
            value: value.to_owned(),
        }
    }

    fn descriptor(kind: VehicleKind, initial_x: f32) -> VehicleDescriptor {
        VehicleDescriptor {
            raw_task_index: 1,
            placement_index: 0,
            kind,
            initial: SceneTransform {
                translation: RenderPosition {
                    x: initial_x,
                    y: 0.0,
                    z: 0.0,
                },
                rotation: SceneRotation::identity(),
            },
            original_thrust: 0.0,
            initial_speed: VehicleVector::default(),
            physics: VehiclePhysics {
                mass: 3000.0,
                engine_force: 5000.0,
                drag: 0.95,
                control_damping: 0.9,
                max_steer_degrees: 30.0,
                thrust_up: 0.027,
                thrust_down: 0.003,
                wheel_count: 4,
                driven_wheel: true,
                details: VehiclePhysicsDetails {
                    max_health: 30_000.0,
                    ..VehiclePhysicsDetails::default()
                },
            },
            route: Vec::new(),
            route_commands: Vec::new(),
            options: VehicleOptions::default(),
        }
    }

    fn heli_descriptor() -> VehicleDescriptor {
        let mut descriptor = descriptor(VehicleKind::Heli, 0.0);
        descriptor.physics.details.aero = VehicleAero {
            vertical_scale: 50.0,
            lateral_scale: 50.0,
            yaw_scale: 50.0,
            max_speed_raw: 3000.0,
        };

        descriptor
    }

    fn car_with_wheels() -> VehicleDescriptor {
        let mut descriptor = descriptor(VehicleKind::Car, 0.0);
        descriptor.physics.details.wheels = vec![
            VehicleWheel {
                steering: true,
                driven: true,
                max_steer_degrees: 45.0,
                node_index: 0,
                probe_range_metres: 0.4,
                support_stiffness: 0.6,
                local_position: Some(RenderPosition {
                    x: 0.8,
                    y: 0.5,
                    z: -2.0,
                }),
            },
            VehicleWheel {
                steering: true,
                driven: true,
                max_steer_degrees: 45.0,
                node_index: 1,
                probe_range_metres: 0.4,
                support_stiffness: 0.6,
                local_position: Some(RenderPosition {
                    x: -0.8,
                    y: 0.5,
                    z: -2.0,
                }),
            },
        ];
        descriptor.physics.wheel_count = 2;

        descriptor
    }

    fn runtime(descriptor: VehicleDescriptor) -> VehicleRuntime {
        VehicleRuntime {
            vehicles: vec![VehicleState::new(descriptor)],
            ..VehicleRuntime::default()
        }
    }

    fn control(running: bool, parameters: Vec<f32>) -> VehicleControlInput {
        VehicleControlInput {
            raw_task_index: 1,
            running,
            parameters,
        }
    }

    fn heli_parameters(thrust: f32) -> Vec<f32> {
        let mut parameters = vec![-1.0; 32];

        parameters[3] = thrust;

        parameters
    }

    fn car_drive_parameters(thrust: f32) -> Vec<f32> {
        let mut parameters = vec![0.0; 32];

        parameters[1] = thrust;
        parameters[3] = -1.0;
        parameters[4] = -1.0;

        parameters
    }

    fn step_ticks(
        runtime: &mut VehicleRuntime,
        controls: &[VehicleControlInput],
        collision: &CollisionWorld,
        ticks: usize,
    ) {
        for _ in 0..ticks {
            runtime.step_tick(controls, collision);
        }
    }

    fn floor_box() -> CollisionBox {
        CollisionBox {
            min: WorldVector::new(-20.0, -1.0, -20.0),
            max: WorldVector::new(20.0, -0.1, 20.0),
        }
    }

    fn floor_world() -> CollisionWorld {
        CollisionWorld::from_boxes(&[floor_box()])
    }

    fn walled_floor_world() -> CollisionWorld {
        let wall = CollisionBox {
            min: WorldVector::new(-5.0, -0.1, -3.2),
            max: WorldVector::new(5.0, 4.0, -3.0),
        };

        CollisionWorld::from_boxes(&[floor_box(), wall])
    }

    fn controls(parameters: Vec<f32>) -> Vec<VehicleControlInput> {
        vec![control(true, parameters)]
    }

    fn car_ai_route_commands() -> Vec<CarAiRouteCommand> {
        vec![
            CarAiRouteCommand {
                command: CarAiCommandKind::Speed as i32,
                parameter: 20,
                node: None,
            },
            CarAiRouteCommand {
                command: CarAiCommandKind::Drive as i32,
                parameter: 1,
                node: Some(RenderPosition {
                    x: 0.0,
                    y: 0.0,
                    z: -12.0,
                }),
            },
            CarAiRouteCommand {
                command: CarAiCommandKind::Delay as i32,
                parameter: 2,
                node: None,
            },
            CarAiRouteCommand {
                command: CarAiCommandKind::Halt as i32,
                parameter: -1,
                node: None,
            },
        ]
    }

    #[test]
    fn helicopter_thrust_above_half_advances_forward() {
        let mut runtime = runtime(descriptor(VehicleKind::Heli, 0.0));
        let controls = controls(heli_parameters(1.2));

        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 3);

        let updates = runtime.sample_updates();

        assert!(updates[0].transform.translation.z < 0.0);
    }

    #[test]
    fn thrust_sentinel_holds_previous_target_and_brake_stops_car() {
        let mut runtime = runtime(descriptor(VehicleKind::Car, 0.0));
        let mut parameters = car_drive_parameters(0.3);
        let controls = controls(parameters.clone());

        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 2);

        let after_drive = runtime.vehicles[0].transform();

        assert!(after_drive.translation.z < 0.0);
        assert_eq!(runtime.vehicles[0].motion.thrust_target, 0.3);

        parameters[1] = -1.0;

        let hold = vec![control(true, parameters.clone())];
        runtime.step_tick(&hold, &CollisionWorld::default());
        assert_eq!(runtime.vehicles[0].motion.thrust_target, 0.3);

        parameters[3] = 1.0;

        let brake = vec![control(true, parameters)];
        step_ticks(&mut runtime, &brake, &CollisionWorld::default(), 40);
        assert!(runtime.vehicles[0].motion.speed.abs() < 0.2);
    }

    #[test]
    fn damage_triggers_explosion_countdown_and_destroyed_state() {
        let mut with_parts = descriptor(VehicleKind::Car, 0.0);
        with_parts.physics.details.effects.explosion_bone_indices = vec![1, 2];

        let mut car_runtime = runtime(with_parts);
        let damage = car_runtime.vehicles[0].descriptor.physics.mass * 10.0;
        car_runtime.apply_damage(1, damage);
        assert!(car_runtime.is_exploded(1));
        assert_eq!(car_runtime.vehicles[0].life.explosion_timer, Some(30));

        step_ticks(&mut car_runtime, &[], &CollisionWorld::default(), 30);
        assert!(car_runtime.is_destroyed(1));

        let mut without_parts = runtime(descriptor(VehicleKind::Car, 0.0));
        without_parts.detonate(1);
        assert_eq!(without_parts.vehicles[0].life.explosion_timer, Some(10));

        let mut heli_runtime = runtime(descriptor(VehicleKind::Heli, 0.0));
        heli_runtime.detonate(1);
        assert_eq!(heli_runtime.vehicles[0].life.explosion_timer, Some(30));
    }

    #[test]
    fn fixed_tick_interpolation_blends_vehicle_pose() {
        let mut runtime = runtime(heli_descriptor());
        runtime.vehicles[0].descriptor.original_thrust = 0.5;
        runtime.vehicles[0].motion.throttle = 0.5;
        runtime.vehicles[0].motion.thrust_target = 0.5;
        runtime.vehicles[0].motion.speed = 0.0;

        let controls = controls(heli_parameters(0.5));

        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 3);

        let previous = runtime.vehicles[0].motion.previous_position;
        let current = runtime.vehicles[0].motion.position;
        let midpoint = runtime
            .sample_updates_interpolated(0.5)
            .into_iter()
            .next()
            .expect("vehicle update")
            .transform
            .translation;

        assert!((midpoint.z - (previous.z + current.z) * 0.5).abs() < 1.0e-5);
        assert!((midpoint.z - current.z).abs() > 1.0e-4);

        runtime.step(1.0 / 60.0, &controls, &CollisionWorld::default());
        assert!((runtime.interpolation_alpha() - 0.5).abs() < 1.0e-4);
    }

    #[test]
    fn car_uses_loaded_wheels_probes_and_brakes_on_unsupported_ground() {
        let mut supported = runtime(car_with_wheels());
        let controls = controls(car_drive_parameters(1.0));
        let floor = floor_world();

        step_ticks(&mut supported, &controls, &floor, 5);
        assert!(supported.vehicles[0].motion.speed.abs() > 0.1);

        let mut unsupported = runtime(car_with_wheels());
        let far_floor = CollisionWorld::from_boxes(&[CollisionBox {
            min: WorldVector::new(-20.0, -20.0, -20.0),
            max: WorldVector::new(20.0, -10.0, 20.0),
        }]);

        step_ticks(&mut unsupported, &controls, &far_floor, 5);
        assert_eq!(unsupported.vehicles[0].motion.speed, 0.0);
    }

    #[test]
    fn car_body_stops_against_loaded_collision_wall() {
        let mut runtime = runtime(car_with_wheels());
        let controls = controls(car_drive_parameters(1.0));
        let collision = walled_floor_world();

        assert!(
            collision
                .segment_hit(
                    WorldVector::new(0.0, 0.0, 0.0),
                    WorldVector::new(0.0, 0.0, -4.0)
                )
                .is_some()
        );

        step_ticks(&mut runtime, &controls, &collision, 200);

        let state = &runtime.vehicles[0];
        assert!(state.motion.position.z > -3.1);
    }

    #[test]
    fn heli_controls_drive_lift_lateral_yaw_and_banking() {
        let mut runtime = runtime(heli_descriptor());
        runtime.vehicles[0].descriptor.original_thrust = 0.5;

        let mut parameters = heli_parameters(0.5);

        parameters[0] = -1.0;
        parameters[1] = 1.0;
        parameters[2] = 1.0;

        let controls = controls(parameters);
        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 6);

        let state = &runtime.vehicles[0];
        assert!(state.motion.position.y > 0.0);
        assert!(state.motion.position.x > 0.0);
        assert!(state.motion.rotation.y.abs() > 0.0 || state.motion.rotation.z.abs() > 0.0);
    }

    #[test]
    fn plane_sentinel_toggles_and_catapult_are_applied() {
        let mut descriptor = descriptor(VehicleKind::Plane, 0.0);
        descriptor.physics.details.aero = VehicleAero {
            vertical_scale: 1.7,
            lateral_scale: 0.9,
            yaw_scale: 40.0,
            max_speed_raw: 22_500.0,
        };
        descriptor.options.gear = true;

        let mut runtime = runtime(descriptor);
        let mut parameters = vec![-1.0; 32];

        parameters[3] = 1.0;
        parameters[5] = 1.0;
        parameters[6] = 1.0;
        parameters[8] = 1.0;
        parameters[9] = 1.0;

        let controls = controls(parameters.clone());
        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 2);

        let state = &runtime.vehicles[0];
        assert!(state.controls.canopy);
        assert!(!state.controls.gear);
        assert!(state.motion.force_z);
        assert!(state.controls.catapult);
        assert!(state.motion.speed > 0.0);

        parameters[5] = -1.0;
        parameters[6] = -1.0;
        parameters[8] = -1.0;
        parameters[9] = -1.0;

        runtime.step_tick(&[control(true, parameters)], &CollisionWorld::default());
        assert!(runtime.vehicles[0].controls.canopy);
        assert!(!runtime.vehicles[0].controls.gear);
        assert!(runtime.vehicles[0].motion.force_z);
        assert!(!runtime.vehicles[0].controls.catapult);
    }

    #[test]
    fn car_ai_command_queue_drives_waits_and_halts() {
        let mut descriptor = car_with_wheels();
        descriptor.route_commands = car_ai_route_commands();

        let mut runtime = runtime(descriptor);
        let floor = floor_world();

        step_ticks(&mut runtime, &[], &floor, 31);
        assert!(runtime.vehicles[0].motion.position.z < -0.1);

        let status = runtime.car_ai_status(1).expect("status");
        assert!(status.active);
        assert_eq!(status.command, CarAiCommandKind::Drive as i32);
        assert!(status.status_counter > 0);
        assert!(runtime.vehicles[0].controls.requested_speed == 20.0);

        runtime.vehicles[0].motion.position.z = -11.8;
        step_ticks(&mut runtime, &[], &floor, 4);
        assert!(runtime.vehicles[0].controls.car_ai_status.halted);
    }

    #[test]
    fn vehicle_sound_state_uses_loaded_definition_and_parameters() {
        let mut descriptor = descriptor(VehicleKind::Car, 0.0);
        descriptor.original_thrust = 0.5;
        descriptor.physics.details.effects.sound_name = Some("truck_sounds".to_owned());

        let mut runtime = runtime(descriptor);
        let states = runtime.sound_states();

        assert_eq!(states.len(), 1);
        assert_eq!(states[0].sound_name, "truck_sounds");
        assert!(states[0].active);
        assert_eq!(states[0].parameters[0], 0.5);
        assert_eq!(states[0].parameters[1], 1.0);

        runtime.detonate(1);
        assert!(!runtime.sound_states()[0].active);
    }

    fn follower_transform(x: f32, y: f32, z: f32) -> SceneTransform {
        SceneTransform {
            translation: RenderPosition { x, y, z },
            rotation: SceneRotation::identity(),
        }
    }

    fn runtime_parent_dynamics() -> (SceneDynamics, SceneTransform) {
        let parent_initial = follower_transform(3.0, 1.0, -2.0);
        let child_initial = follower_transform(5.0, 4.0, -6.0);
        let mut vehicle_descriptor = heli_descriptor();

        vehicle_descriptor.original_thrust = 0.5;
        vehicle_descriptor.initial = parent_initial;

        let character = PlacementBehavior::Character {
            behavior: CharacterBehavior {
                mesh_index: 0,
                skeleton_index: 0,
                clip_id: 0,
                phase: 0.0,
                patrol: None,
                look_aim: false,
                runtime_parent: Some(0),
            },
        };
        let dynamics = SceneDynamics {
            vehicles: vec![vehicle_descriptor],
            placements: vec![
                DynamicPlacement {
                    placement_index: 0,
                    raw_task_index: 1,
                    kind: PlacementKind::Heli,
                    initial: parent_initial,
                    behavior: PlacementBehavior::Vehicle,
                },
                DynamicPlacement {
                    placement_index: 7,
                    raw_task_index: 2,
                    kind: PlacementKind::HumanSoldier,
                    initial: child_initial,
                    behavior: character,
                },
            ],
            ..SceneDynamics::default()
        };

        (dynamics, parent_initial)
    }

    fn update_at(updates: &[DynamicPlacementUpdate], index: usize) -> SceneTransform {
        updates
            .iter()
            .find(|update| update.placement_index == index)
            .expect("follower update")
            .transform
    }

    #[test]
    fn runtime_parent_character_follows_vehicle_pose() {
        let (dynamics, parent_initial) = runtime_parent_dynamics();
        let mut vehicle_runtime = dynamics.vehicle_runtime();
        let start = vehicle_runtime.sample_updates();

        assert_eq!(update_at(&start, 7), follower_transform(5.0, 4.0, -6.0));

        let controls = controls(heli_parameters(0.5));

        step_ticks(
            &mut vehicle_runtime,
            &controls,
            &CollisionWorld::default(),
            6,
        );

        let updates = vehicle_runtime.sample_updates();
        let parent = update_at(&updates, 0);
        let follower = update_at(&updates, 7);

        assert_ne!(parent, parent_initial);

        let expected = parent.compose(
            follower_transform(2.0, 3.0, -4.0).translation,
            SceneRotation::identity(),
        );

        assert_eq!(follower.translation, expected.translation);
        assert_eq!(follower.rotation, expected.rotation);
    }

    #[test]
    fn attachment_followers_compose_onto_interpolated_vehicle_pose() {
        let mut vehicle_descriptor = heli_descriptor();
        vehicle_descriptor.original_thrust = 0.5;

        let mut vehicle_runtime = runtime(vehicle_descriptor);

        vehicle_runtime.followers.push(AttachmentFollower {
            parent_index: 0,
            placement_index: 7,
            local_translation: RenderPosition {
                x: 0.0,
                y: 2.0,
                z: -4.0,
            },
            local_rotation: SceneRotation::identity(),
        });

        let controls = controls(heli_parameters(0.5));
        step_ticks(
            &mut vehicle_runtime,
            &controls,
            &CollisionWorld::default(),
            4,
        );

        let updates = vehicle_runtime.sample_updates_interpolated(0.5);
        let parent = updates
            .iter()
            .find(|update| update.placement_index == 0)
            .expect("vehicle root");
        let follower = updates
            .iter()
            .find(|update| update.placement_index == 7)
            .expect("model part follower");
        let expected = parent.transform.compose(
            RenderPosition {
                x: 0.0,
                y: 2.0,
                z: -4.0,
            },
            SceneRotation::identity(),
        );

        assert_eq!(follower.transform.translation, expected.translation);
        assert_eq!(follower.transform.rotation, expected.rotation);
    }

    fn car_physics_payload() -> Vec<DataValue> {
        vec![
            int(90),
            int(0),
            int(0),
            int(0),
            int(0),
            float(30.0),
            float(0.9),
            int(5000),
            float(0.95),
            float(0.95),
            int(1),
            float(2.0),
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.0),
            float(1.0),
            float(0.0),
            int(0),
            int(0),
            int(0),
            int(1),
            int(1),
            int(1),
            int(45),
            int(2),
            float(0.3),
            float(0.6),
            float(0.2),
            int(1),
            int(0),
            text("truck_sounds"),
            int(2),
            int(6),
            int(7),
            text("truck_smoke"),
        ]
    }

    #[test]
    fn decode_car_physics_reads_wheels_forces_and_effects() {
        let payload = car_physics_payload();
        let header = decode_header(&payload);

        assert_eq!(header.force_sources.len(), 1);
        assert_eq!(header.force_sources[0].magnitude, 2.0);
        assert_eq!(header.force_sources[0].position.y, 3.0);
        assert_eq!(header.force_sources[0].direction.z, -1.0);

        let car = decode_car_physics(&payload, 3000.0, &header);

        assert_eq!(car.wheel_count, 1);
        assert_eq!(car.details.wheels[0].node_index, 2);
        assert!((car.details.suspension_offset_metres - 0.2).abs() < 1.0e-6);
        assert_eq!(
            car.details.effects.sound_name.as_deref(),
            Some("truck_sounds")
        );
        assert_eq!(car.details.effects.explosion_bone_indices, vec![6, 7]);
        assert_eq!(
            car.details.effects.smoke_model.as_deref(),
            Some("truck_smoke")
        );
    }

    #[test]
    fn decode_air_physics_reads_scales_ramps_and_heli_parts() {
        let payload = vec![
            int(200),
            float(50.0),
            float(0.4),
            float(50.0),
            float(0.4),
            float(50.0),
            float(0.4),
            int(3000),
            float(0.027),
            float(0.003),
            int(0),
            int(0),
            int(0),
            int(0),
            int(1),
            int(0),
            int(0),
        ];
        let header = decode_header(&payload);
        let heli = decode_air_physics(&payload, 3000.0, VehicleKind::Heli, &header);

        assert_eq!(heli.mass, 3000.0);
        assert_eq!(heli.details.aero.vertical_scale, 50.0);
        assert_eq!(heli.details.aero.yaw_scale, 50.0);
        assert_eq!(heli.details.aero.max_speed_raw, 3000.0);
        assert_eq!(heli.thrust_up, 0.027);
        assert_eq!(heli.thrust_down, 0.003);
        assert_eq!(heli.details.child_indices, vec![0]);
    }
}
