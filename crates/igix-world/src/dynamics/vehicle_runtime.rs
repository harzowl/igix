//! Fixed 30 Hz data-driven vehicle and train runtime.

use std::collections::{HashMap, HashSet};

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_gameplay::definitions::{GameplayDefinitions, PhysicsObjectDefinition};
use igix_gameplay::flow::AnimTaskDrive;
use igix_gameplay::player::CollisionWorld;
use igix_gameplay::{DataValue, GameplaySession};
use igix_mission::{
    PatrolPathCommandRecord, StaticModelKind, StaticModelMotion, TaskTree, VehicleOptions,
};

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};
use crate::model::ModelMesh;
use crate::static_objects::{TrainConsistPlan, TrainTravelState};

use super::ai_gun::{AiGunInstance, AiGunState};
use super::attachment::RelativeChildTransform;
use super::cockpit::{CockpitState, HatchState, VehicleCockpitState, VehicleHatchState};
use super::door::{DoorState, VehicleDoorState};
use super::explode_magic::{ExplodeMagicObjectInstance, ExplodeMagicObjectState};
use super::gear::{GearState, VehicleGearState};
use super::radar::{RadarDishInstance, RadarDishState};
use super::rocket_pod::{
    RocketPodImpact, RocketPodMissileState, RocketPodOwnerSpeed, RocketPodRuntime, RocketPodState,
};
use super::rudder::{VehicleRudderConfig, VehicleRudderState};
use super::vehicle_raw::{VehicleControlCurrent, VehicleRawState};
use super::{DynamicPlacementUpdate, PlacementBehavior, SceneDynamics};

/// Fixed vehicle simulation tick rate in hertz (recovered 30 Hz callbacks).
pub(super) const SIMULATION_HZ: f32 = 30.0;

/// Distance in metres at which a CarAI vehicle reaches a route node.
///
/// Recovered `IsCarNearNode` compares squared distance against
/// `12288^2 = 150994944` raw units, which is 3.0 m at 4096 units per metre.
const CAR_AI_NODE_RADIUS: f32 = 3.0;

/// Engine-selected lead train loop sound definition name.
///
/// Recovered `UpdateTrainSound` selects this literal from the train consist.
const TRAIN_LEAD_LOOP_SOUND: &str = "train_loop_1";

/// Engine-selected trailing train loop sound definition name.
const TRAIN_TRAILER_LOOP_SOUND: &str = "train_loop_2";

/// Project raw coordinate units per metre used by authored physics tuning.
const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Maximum force-source records decoded from one physics header.
const MAX_FORCE_SOURCES: usize = 8;

/// Minimum train loop gain factor derived from throttle.
///
/// Recovered train sound update clamps the throttle-derived factor at `0.8`.
const TRAIN_LOOP_MIN_GAIN: f32 = 0.8;

/// Throttle multiplier used for the train loop gain factor.
///
/// Recovered train sound update multiplies `speed` by `5.0` before clamping.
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
///
/// Recovered `UpdateCarAiAim`/`UpdateCarAiSteering` clamp heading error at
/// `0.174532935` radians.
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
    /// Authored body box dimensions in metres (raw X, Y and Z extents).
    pub dimensions: VehicleVector,

    /// Shared damping, response and durability tuning values.
    pub tuning: VehicleTuning,

    /// Authored rotor part configurations for helicopter attachments.
    pub rotors: Vec<VehicleRotorConfig>,

    /// Authored wheel physics configurations for car attachments.
    pub wheel_physics: Vec<VehicleWheelPhysicsConfig>,

    /// Car collision, steering and suspension setup flags.
    pub car: VehicleCarSetup,

    /// Authored wheel entries in declaration order.
    pub wheels: Vec<VehicleWheel>,

    /// Authored source positions and scales for distributed forces.
    pub force_sources: Vec<VehicleForceSource>,

    /// Authored lift, lateral, yaw and speed scales.
    pub aero: VehicleAero,

    /// Authored part sound, explosion bone and smoke metadata.
    pub effects: VehicleEffects,

    /// Authored helicopter part/object bone indices.
    pub child_indices: Vec<i32>,
}

/// Loaded vehicle damping, response and leading tuning values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleTuning {
    /// Authored leading traffic/physics tuning value.
    pub leading_tuning: f32,

    /// Authored steering response damping.
    pub steering_damping: f32,

    /// Authored throttle response damping.
    pub throttle_damping: f32,

    /// Authored second-axis control response damping.
    pub control_damping_second: f32,

    /// Authored third-axis control response damping.
    pub control_damping_third: f32,

    /// Authored leading durability tuning value.
    pub max_health: f32,
}

/// Car-specific setup flags and suspension offset loaded from physics data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleCarSetup {
    /// Whether attached wheel tasks gate wheel collision probes.
    pub use_wheel_task_flags: bool,

    /// Whether wheel steering scales the drive force.
    pub steer_scales_drive: bool,

    /// Authored suspension offset in metres.
    pub suspension_offset_metres: f32,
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

    /// Authored primary longitudinal contact scale.
    pub primary_scale: f32,

    /// Authored secondary lateral contact scale.
    pub secondary_scale: f32,

    /// Authored model attachment side flag for wheel steering bias.
    pub attachment_side: i32,
}

/// One loaded `TASKTYPE_WHEEL` physics configuration attached to a car wheel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleWheelPhysicsConfig {
    /// Authored spin radius in metres (recovered wheel-physics `+0x2e8`).
    pub spin_radius_metres: f32,

    /// Authored ground-height travel extent in metres (`+0x2ec`).
    pub ground_height_extent_metres: f32,

    /// Render placement index of the wheel attachment when bound to a model.
    pub placement_index: Option<usize>,
}

/// One loaded rotor part configuration attached to a vehicle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleRotorConfig {
    /// Whether this rotor contributes the main rotor force.
    pub main_force: bool,

    /// Whether this rotor contributes the opposite tail force.
    pub tail_force: bool,

    /// Authored blade count used by spin accumulation and display.
    pub blade_count: i32,

    /// Authored tilt limit in radians.
    pub tilt_limit: f32,

    /// Authored per-tick spin speed scalar.
    pub blade_speed: f32,

    /// Render placement index of the rotor attachment when bound to a model.
    pub placement_index: Option<usize>,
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

    /// Aircraft low-throttle ramp step (unused by car callbacks).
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

    /// Whether attached wheel tasks gate collision probes.
    use_wheel_task_flags: bool,

    /// Whether wheel steering scales drive force.
    steer_scales_drive: bool,

    /// Parsed sound, explosion bone and smoke metadata.
    effects: VehicleEffects,
}

/// Decoded trailing helicopter child and explosion index arrays.
#[derive(Debug)]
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

    /// Raw task index of the CarAI task controlling this vehicle, when present.
    pub car_ai_raw_task_index: Option<usize>,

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
    ) -> Result<Self, WorldError> {
        let routes = build_car_ai_routes(mission, origin_engine);
        let mut descriptors = Vec::new();

        for record in &mission.model_state.static_models {
            if let Some(descriptor) =
                build_descriptor(record, placements, model_meshes, definitions, &routes)?
            {
                descriptors.push(descriptor);
            }
        }

        Ok(Self { descriptors })
    }

    /// Consumes the collection into a descriptor vector.
    pub(super) fn into_vec(self) -> Vec<VehicleDescriptor> {
        self.descriptors
    }
}

/// One root vehicle or train mission task pose sampled by the runtime.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleTaskPose {
    /// Raw mission task index owning the root placement.
    pub raw_task_index: usize,

    /// Sampled render-local placement transform.
    pub transform: SceneTransform,
}

/// One fixed-step target dispatch carried by a frame control snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleControlDispatch {
    /// Dispatch count supplied to the target handler for one 30 Hz tick.
    pub dispatch_count: u64,

    /// Authored AnimTask parameter block copied at that tick.
    pub parameters: Vec<f32>,
}

/// Per-target control input supplied by gameplay AnimTask/CarAI state.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleControlInput {
    /// Raw target task index.
    pub raw_task_index: usize,

    /// Whether the controlling task is currently running.
    pub running: bool,

    /// Dispatch count supplied by the AnimTask update, or `1` for direct control.
    pub dispatch_count: u64,

    /// Current authored AnimTask parameter block.
    pub parameters: Vec<f32>,

    /// Ordered per-tick dispatches emitted during the current frame.
    pub dispatches: Vec<VehicleControlDispatch>,
}

impl VehicleControlInput {
    /// Builds one runtime control snapshot from a linked AnimTask drive.
    #[must_use]
    pub fn from_anim_task_drive(drive: &AnimTaskDrive) -> Option<Self> {
        let raw_task_index = drive.target_raw_task_index?;
        let dispatches = drive
            .dispatches
            .iter()
            .map(|dispatch| VehicleControlDispatch {
                dispatch_count: dispatch.dispatch_count,
                parameters: dispatch.parameters.clone(),
            })
            .collect();

        Some(Self {
            raw_task_index,
            running: drive.running,
            dispatch_count: drive.dispatch_count,
            parameters: drive.parameters.clone(),
            dispatches,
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

/// One runtime world sound source state for host playback.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSoundState {
    /// Dynamic placement index owning the sound source.
    pub placement_index: usize,

    /// Raw mission task index owning the sound source.
    pub raw_task_index: usize,

    /// Loaded sound definition name.
    pub sound_name: String,

    /// Render-local source position in metres.
    pub position: RenderPosition,

    /// Owner orientation matrix supplied by the recovered sound-transform handler.
    pub orientation: Option<SceneRotation>,

    /// Whether the source is actively running.
    pub active: bool,

    /// Parameter-table floats consumed by loaded graph and trigger definitions.
    pub parameters: Vec<f32>,
}

/// Live vehicle task option gates and authored view-cone parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleOptionState {
    /// Raw mission task index owning the vehicle options.
    pub raw_task_index: usize,

    /// Whether the vehicle `Open door` expression is currently active.
    pub open_door: bool,

    /// Whether the vehicle `Can fire` expression currently enables detection.
    pub can_fire: bool,

    /// Authored view-cone vertical angle in degrees.
    pub viewcone_alpha_degrees: f32,

    /// Authored view-cone horizontal angle in degrees.
    pub viewcone_gamma_degrees: f32,

    /// Authored view-cone range in metres.
    pub viewcone_length_metres: f32,
}

/// Link from one rotor attachment to its runtime vehicle and rotor entry.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RotorBinding {
    /// Index into the runtime vehicle list.
    vehicle_index: usize,

    /// Index into the vehicle's loaded rotor configurations.
    rotor_index: usize,
}

/// Link from one wheel attachment to its runtime vehicle and wheel entry.
#[derive(Debug, Clone, Copy, PartialEq)]
struct WheelBinding {
    /// Index into the runtime vehicle list.
    vehicle_index: usize,

    /// Index into the vehicle's loaded wheel physics/entry list.
    wheel_index: usize,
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

    /// Rotor binding when this attachment is a loaded helicopter rotor part.
    rotor: Option<RotorBinding>,

    /// Wheel binding when this attachment is a loaded car wheel part.
    wheel: Option<WheelBinding>,

    /// Loaded vehicle-door kinematics and live state when this part is a door.
    door: Option<DoorState>,

    /// Loaded vehicle-rudder kinematics when this part is a control surface.
    rudder: Option<VehicleRudderConfig>,

    /// Loaded vehicle landing-gear kinematics and live state.
    gear: Option<GearState>,

    /// Loaded cockpit-shield kinematics and live state.
    cockpit: Option<CockpitState>,

    /// Loaded hatch kinematics and live state.
    hatch: Option<HatchState>,

    /// Whether this character follower trails one fixed train tick behind its parent.
    lag_parent_tick: bool,
}

/// Parent-vehicle control snapshot used by attached control surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ParentControlState {
    /// Raw mission task index owning the parent vehicle.
    raw_task_index: usize,

    /// Smoothed aircraft control channels.
    controls: VehicleControlCurrent,

    /// Loaded maximum control-surface deflection in radians.
    limit_radians: f32,

    /// Current plane gear deployment latch.
    gear_deployed: bool,

    /// Owner landing-gear task phase flag.
    gear_phase: u8,

    /// Owner hatch task phase flag.
    hatch_phase: u8,

    /// Current plane canopy control latch.
    canopy_open: bool,
}

/// Shared vehicle part phase flags written by gear and hatch callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VehiclePartFlags {
    /// Landing-gear settling flag (`+0x832`).
    gear_phase: u8,

    /// Hatch settling flag (`+0x833`).
    hatch_phase: u8,
}

/// Mutable per-vehicle part update state for one fixed tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParentPartState {
    /// Current plane gear deployment latch.
    gear_deployed: bool,

    /// Current plane canopy control latch.
    canopy_open: bool,

    /// Shared landing-gear and hatch phase flags.
    flags: VehiclePartFlags,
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

    /// Raw-coordinate retail physics state.
    raw: VehicleRawState,

    /// Last AnimTask dispatch count applied by the frame-driven path.
    last_dispatch: Option<u64>,

    /// Whether the controlling CarAI task's container ancestry is enabled.
    car_ai_enabled: bool,

    /// Whether the vehicle task's `Play sound` expression allows sound.
    play_sound_enabled: bool,

    /// Whether the vehicle task's `Open door` expression is active.
    open_door: bool,

    /// Whether the vehicle task's `Can fire` expression enables detection.
    can_fire: bool,

    /// Shared landing-gear and hatch phase flags.
    part_flags: VehiclePartFlags,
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

    /// Whether the lead train task's `Play Sound` expression allows sound.
    play_sound_enabled: bool,

    /// Whether the train loop sound is active.
    sound_active: bool,

    /// Train loop sound gain factor in 0.5..=1.
    sound_factor: f32,

    /// Last AnimTask dispatch count applied to the consist.
    last_dispatch: Option<u64>,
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

    /// Loaded radar dish sweep states.
    radars: Vec<RadarDishInstance>,

    /// Loaded AI stationary gun aiming states.
    ai_guns: Vec<AiGunInstance>,

    /// Loaded exploding magic-object attachment states.
    explode_magic_objects: Vec<ExplodeMagicObjectInstance>,

    /// Loaded rocket-pod launch and missile states.
    rocket_pods: RocketPodRuntime,

    /// Render-local viewer position targeted by AI stationary guns.
    viewer: Option<RenderPosition>,

    /// Continuous simulation clock in seconds used for 30 Hz tick alignment.
    elapsed_seconds: f64,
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
                play_sound_enabled: true,
                sound_active: false,
                sound_factor: 1.0,
                last_dispatch: None,
            })
            .collect::<Vec<_>>();
        let mut owned = Vec::new();

        for state in &vehicles {
            owned.push(state.descriptor.placement_index);
        }

        for train in &trains {
            owned.extend(train.placement_indices.iter().copied());
        }

        let initial_options = initial_options_by_parent(&vehicles);
        let mut rotor_bindings = HashMap::new();
        let mut wheel_bindings = HashMap::new();

        for (vehicle_index, state) in vehicles.iter().enumerate() {
            for (rotor_index, rotor) in state.descriptor.physics.details.rotors.iter().enumerate() {
                if let Some(placement_index) = rotor.placement_index {
                    rotor_bindings.insert(
                        placement_index,
                        RotorBinding {
                            vehicle_index,
                            rotor_index,
                        },
                    );
                }
            }

            for (wheel_index, wheel) in state
                .descriptor
                .physics
                .details
                .wheel_physics
                .iter()
                .enumerate()
            {
                if let Some(placement_index) = wheel.placement_index {
                    wheel_bindings.insert(
                        placement_index,
                        WheelBinding {
                            vehicle_index,
                            wheel_index,
                        },
                    );
                }
            }
        }

        let followers = self
            .placements
            .iter()
            .filter_map(|placement| match &placement.behavior {
                PlacementBehavior::Attachment {
                    parent_index,
                    local_translation,
                    local_rotation,
                    door,
                    rudder,
                    gear,
                    cockpit,
                    hatch,
                } if owned.contains(parent_index) => Some(AttachmentFollower {
                    parent_index: *parent_index,
                    placement_index: placement.placement_index,
                    local_translation: *local_translation,
                    local_rotation: *local_rotation,
                    rotor: rotor_bindings.get(&placement.placement_index).copied(),
                    wheel: wheel_bindings.get(&placement.placement_index).copied(),
                    door: door.clone().map(DoorState::new),
                    rudder: rudder.clone(),
                    gear: gear
                        .clone()
                        .zip(
                            initial_options
                                .get(parent_index)
                                .map(|options| options.gear),
                        )
                        .map(|(config, deployed)| GearState::new(config, deployed)),
                    cockpit: cockpit
                        .clone()
                        .zip(
                            initial_options
                                .get(parent_index)
                                .map(|options| options.canopy),
                        )
                        .map(|(config, open)| CockpitState::new(config, open)),
                    hatch: hatch
                        .clone()
                        .zip(
                            initial_options
                                .get(parent_index)
                                .map(|options| options.gear),
                        )
                        .map(|(config, deployed)| HatchState::new(config, deployed)),
                    lag_parent_tick: false,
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
                        rotor: None,
                        wheel: None,
                        door: None,
                        rudder: None,
                        gear: None,
                        cockpit: None,
                        hatch: None,
                        lag_parent_tick: behavior.runtime_parent_lag,
                    })
                }
                _ => None,
            })
            .collect();

        let radars = self
            .placements
            .iter()
            .filter_map(|placement| {
                let PlacementBehavior::RadarDish { behavior } = &placement.behavior else {
                    return None;
                };

                Some(RadarDishInstance::new(
                    placement.placement_index,
                    placement.raw_task_index,
                    placement.initial,
                    behavior.clone(),
                ))
            })
            .collect();
        let ai_guns = self
            .placements
            .iter()
            .filter_map(|placement| {
                let PlacementBehavior::AiGun { behavior } = &placement.behavior else {
                    return None;
                };

                Some(AiGunInstance::new(
                    placement.placement_index,
                    placement.raw_task_index,
                    placement.initial,
                    behavior.clone(),
                ))
            })
            .collect();

        let explode_magic_objects = self
            .explode_magic_objects
            .iter()
            .cloned()
            .map(ExplodeMagicObjectInstance::new)
            .collect();
        let rocket_pods = RocketPodRuntime::new(&self.rocket_pods);

        VehicleRuntime {
            vehicles,
            trains,
            followers,
            radars,
            ai_guns,
            explode_magic_objects,
            rocket_pods,
            viewer: None,
            elapsed_seconds: 0.0,
        }
    }

    /// Returns the number of display copies for a loaded rotor placement.
    #[must_use]
    pub fn rotor_copy_count(&self, placement_index: usize) -> usize {
        self.vehicles
            .iter()
            .flat_map(|descriptor| descriptor.physics.details.rotors.iter())
            .find(|rotor| rotor.placement_index == Some(placement_index))
            .map_or(1, |rotor| {
                usize::try_from(rotor.blade_count.max(1)).unwrap_or(1)
            })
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

impl VehicleState {
    /// Builds initial mutable state from one descriptor.
    fn new(descriptor: VehicleDescriptor) -> Self {
        let initial = descriptor.initial;
        let velocity = initial_motion_velocity(initial.rotation, descriptor.initial_speed);
        let throttle = descriptor.original_thrust;
        let initial_gear = descriptor.options.gear;
        let raw = VehicleRawState::new(&descriptor);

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
            raw,
            last_dispatch: None,
            car_ai_enabled: true,
            play_sound_enabled: true,
            open_door: false,
            can_fire: false,
            part_flags: VehiclePartFlags {
                gear_phase: u8::from(initial_gear),
                hatch_phase: u8::from(initial_gear),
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
                        dispatch_count: 1,
                        parameters,
                        dispatches: Vec::new(),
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
            dispatch_count: 1,
            parameters,
            dispatches: Vec::new(),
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

        let health = self.descriptor.physics.details.tuning.max_health;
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
            translation: self.raw.position(),
            rotation: self.raw.scene_rotation(),
        }
    }

    /// Synchronizes compatibility motion/control fields from raw state.
    fn sync_from_raw(&mut self) {
        self.motion.position = self.raw.position();
        self.motion.rotation = self.raw.scene_rotation();
        self.motion.previous_position = self.raw.previous_position();
        self.motion.previous_rotation = self.raw.previous_scene_rotation();
        self.motion.throttle = self.raw.throttle();
        self.motion.thrust_target = self.raw.target_throttle();
        self.motion.speed = self.raw.speed_metres_per_second();
        self.motion.lateral_speed = 0.0;
        self.motion.vertical_speed = 0.0;
        self.motion.brake = self.raw.brake();
        self.motion.force_z = self.raw.force_z();
        self.controls.gear = self.raw.gear();
        self.controls.canopy = self.raw.canopy();
        self.controls.catapult = self.raw.catapult();
    }

    /// Returns the interpolated root transform between the last two fixed ticks.
    fn sampled_transform(&self, alpha: f32) -> SceneTransform {
        let alpha = alpha.clamp(0.0, 1.0);
        let previous = self.raw.previous_position();
        let current = self.raw.position();

        SceneTransform {
            translation: RenderPosition {
                x: previous.x + (current.x - previous.x) * alpha,
                y: previous.y + (current.y - previous.y) * alpha,
                z: previous.z + (current.z - previous.z) * alpha,
            },
            rotation: interpolate_rotation(
                self.raw.previous_scene_rotation(),
                self.raw.scene_rotation(),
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
    fn sound_state(&self) -> Option<WorldSoundState> {
        let sound_name = self.descriptor.physics.details.effects.sound_name.clone()?;
        let throttle = self.raw.throttle().max(0.0);
        let active = self.play_sound_enabled
            && !self.life.exploded
            && !self.life.destroyed
            && throttle > VEHICLE_SOUND_ACTIVE_THROTTLE;
        let speed_ratio = (self.raw.speed_metres_per_second().abs() * 0.1).clamp(0.0, 1.0);

        Some(WorldSoundState {
            placement_index: self.descriptor.placement_index,
            raw_task_index: self.descriptor.raw_task_index,
            sound_name,
            position: self.motion.position,
            orientation: None,
            active,
            parameters: vec![throttle.min(1.0), f32::from(active), speed_ratio],
        })
    }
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

/// Resolves one raw task index to its bound train placement index.
fn train_placement_index(train: &TrainState, raw_task_index: usize) -> Option<usize> {
    train
        .placement_indices
        .iter()
        .copied()
        .zip(train.plan.raw_task_indices().iter().copied())
        .find_map(|(placement_index, raw)| (raw == raw_task_index).then_some(placement_index))
}

impl VehicleRuntime {
    /// Restores authored vehicle and train state and resets the shared simulation clock.
    pub fn restart(&mut self) {
        self.vehicles = self
            .vehicles
            .iter()
            .map(|state| VehicleState::new(state.descriptor.clone()))
            .collect();

        for train in &mut self.trains {
            train.travel = train.plan.initial_travel_state();
            train.running = false;
            train.exploded = false;
            train.destroyed = false;
            train.play_sound_enabled = true;
            train.sound_active = false;
            train.sound_factor = 1.0;
            train.last_dispatch = None;
        }

        let initial_options = initial_options_by_parent(&self.vehicles);

        for follower in &mut self.followers {
            if let Some(door) = &mut follower.door {
                door.reset();
            }

            let Some(&options) = initial_options.get(&follower.parent_index) else {
                continue;
            };

            if let Some(gear) = &mut follower.gear {
                gear.reset(options.gear);
            }

            if let Some(cockpit) = &mut follower.cockpit {
                cockpit.reset(options.canopy);
            }

            if let Some(hatch) = &mut follower.hatch {
                hatch.reset(options.gear);
            }
        }

        for radar in &mut self.radars {
            radar.reset();
        }

        for gun in &mut self.ai_guns {
            gun.reset();
        }

        for object in &mut self.explode_magic_objects {
            object.reset();
        }

        self.rocket_pods.reset();
        self.viewer = None;
        self.elapsed_seconds = 0.0;
    }

    /// Sets the render-local viewer position tracked by AI stationary guns.
    pub fn set_viewer_position(&mut self, viewer: RenderPosition) {
        if viewer.x.is_finite() && viewer.y.is_finite() && viewer.z.is_finite() {
            self.viewer = Some(viewer);
        }
    }

    /// Synchronizes vehicle `Play sound` expression gates from the live mission flow.
    pub fn sync_vehicle_sound_gates(&mut self, session: &GameplaySession) {
        for state in &mut self.vehicles {
            let raw_task_index = state.descriptor.raw_task_index;

            state.play_sound_enabled = session.vehicle_play_sound(raw_task_index).unwrap_or(true);
        }

        for radar in &mut self.radars {
            radar.container_enabled = session.raw_task_container_enabled(radar.raw_task_index);
        }

        for gun in &mut self.ai_guns {
            gun.container_enabled = session.raw_task_container_enabled(gun.raw_task_index);
        }
    }

    /// Synchronizes vehicle `Open door` and `Can fire` gates from the live flow.
    pub fn sync_vehicle_option_gates(&mut self, session: &GameplaySession) {
        for state in &mut self.vehicles {
            let raw_task_index = state.descriptor.raw_task_index;

            state.open_door = session.vehicle_open_door(raw_task_index).unwrap_or(false);
            state.can_fire = session.vehicle_can_fire(raw_task_index).unwrap_or(false);
        }

        let gates: HashMap<usize, bool> = self
            .vehicles
            .iter()
            .map(|state| (state.descriptor.placement_index, state.open_door))
            .collect();
        let mut matched = HashSet::new();

        for follower in &mut self.followers {
            let Some(door) = &mut follower.door else {
                continue;
            };

            let open = matched
                .insert(follower.parent_index)
                .then(|| gates.get(&follower.parent_index).copied().unwrap_or(false))
                .unwrap_or(false);

            door.set_open(open);
        }
    }

    /// Returns live kinematics and state for every loaded vehicle door attachment.
    #[must_use]
    pub fn door_states(&self) -> Vec<VehicleDoorState> {
        let raw_by_parent: HashMap<usize, usize> = self
            .vehicles
            .iter()
            .map(|state| {
                (
                    state.descriptor.placement_index,
                    state.descriptor.raw_task_index,
                )
            })
            .collect();

        self.followers
            .iter()
            .filter_map(|follower| {
                let door = follower.door.as_ref()?;
                let raw_task_index = raw_by_parent.get(&follower.parent_index).copied()?;

                Some(door.snapshot(
                    follower.placement_index,
                    follower.parent_index,
                    raw_task_index,
                ))
            })
            .collect()
    }

    /// Returns live deflection state for every loaded vehicle rudder attachment.
    #[must_use]
    pub fn rudder_states(&self) -> Vec<VehicleRudderState> {
        let by_parent = self.parent_control_states();

        self.followers
            .iter()
            .filter_map(|follower| {
                let rudder = follower.rudder.as_ref()?;
                let parent = by_parent.get(&follower.parent_index)?;

                Some(rudder.snapshot(
                    follower.placement_index,
                    follower.parent_index,
                    parent.raw_task_index,
                    parent.controls,
                    parent.limit_radians,
                ))
            })
            .collect()
    }

    /// Returns live state for every loaded vehicle landing-gear attachment.
    #[must_use]
    pub fn gear_states(&self) -> Vec<VehicleGearState> {
        let by_parent = self.parent_control_states();

        self.followers
            .iter()
            .filter_map(|follower| {
                let gear = follower.gear.as_ref()?;
                let parent = by_parent.get(&follower.parent_index)?;

                Some(gear.snapshot(
                    follower.placement_index,
                    follower.parent_index,
                    parent.raw_task_index,
                    parent.gear_phase,
                    parent.gear_deployed,
                    parent.controls.third,
                ))
            })
            .collect()
    }

    /// Returns live state for every loaded cockpit-shield attachment.
    #[must_use]
    pub fn cockpit_states(&self) -> Vec<VehicleCockpitState> {
        let by_parent = self.parent_control_states();

        self.followers
            .iter()
            .filter_map(|follower| {
                let cockpit = follower.cockpit.as_ref()?;
                let parent = by_parent.get(&follower.parent_index)?;

                Some(cockpit.snapshot(
                    follower.placement_index,
                    follower.parent_index,
                    parent.raw_task_index,
                    parent.canopy_open,
                ))
            })
            .collect()
    }

    /// Returns live state for every loaded hatch attachment.
    #[must_use]
    pub fn hatch_states(&self) -> Vec<VehicleHatchState> {
        let by_parent = self.parent_control_states();

        self.followers
            .iter()
            .filter_map(|follower| {
                let hatch = follower.hatch.as_ref()?;
                let parent = by_parent.get(&follower.parent_index)?;

                Some(hatch.snapshot(
                    follower.placement_index,
                    follower.parent_index,
                    parent.raw_task_index,
                    parent.gear_deployed,
                    parent.gear_phase,
                    parent.hatch_phase,
                ))
            })
            .collect()
    }

    /// Returns live option gates and authored view-cone parameters for vehicles.
    #[must_use]
    pub fn option_states(&self) -> Vec<VehicleOptionState> {
        self.vehicles
            .iter()
            .map(|state| VehicleOptionState {
                raw_task_index: state.descriptor.raw_task_index,
                open_door: state.open_door,
                can_fire: state.can_fire,
                viewcone_alpha_degrees: state.descriptor.options.viewcone_alpha_degrees,
                viewcone_gamma_degrees: state.descriptor.options.viewcone_gamma_degrees,
                viewcone_length_metres: state.descriptor.options.viewcone_length_metres,
            })
            .collect()
    }

    /// Reports whether one point lies in a vehicle's enabled detection view cone.
    #[must_use]
    pub fn vehicle_detection_contains(&self, raw_task_index: usize, point: RenderPosition) -> bool {
        let Some(state) = self
            .vehicles
            .iter()
            .find(|state| state.descriptor.raw_task_index == raw_task_index)
        else {
            return false;
        };

        if !state.can_fire || state.descriptor.options.viewcone_length_metres <= 0.0 {
            return false;
        }

        let origin = state.motion.position;
        let offset = RenderPosition {
            x: point.x - origin.x,
            y: point.y - origin.y,
            z: point.z - origin.z,
        };
        let distance = (offset.x * offset.x + offset.y * offset.y + offset.z * offset.z).sqrt();

        if distance <= f32::EPSILON || distance > state.descriptor.options.viewcone_length_metres {
            return false;
        }

        let rotation = state.motion.rotation;
        let inverse = SceneRotation {
            x: -rotation.x,
            y: -rotation.y,
            z: -rotation.z,
            w: rotation.w,
        };
        let local = inverse.rotate_direction(SceneDirection {
            x: offset.x,
            y: offset.y,
            z: offset.z,
        });
        let horizontal = (local.x * local.x + local.z * local.z).sqrt();
        let horizontal_angle = if horizontal <= f32::EPSILON {
            0.0
        } else {
            let horizontal_alignment = (-local.z / horizontal).clamp(-1.0, 1.0);

            horizontal_alignment.acos()
        };
        let vertical_angle = (local.y / distance).clamp(-1.0, 1.0).asin();
        let half_horizontal = state
            .descriptor
            .options
            .viewcone_gamma_degrees
            .abs()
            .to_radians()
            * 0.5;
        let half_vertical = state
            .descriptor
            .options
            .viewcone_alpha_degrees
            .abs()
            .to_radians()
            * 0.5;

        horizontal_angle <= half_horizontal + 1.0e-4
            && vertical_angle.abs() <= half_vertical + 1.0e-4
    }

    /// Indexes parent vehicle smoothed controls and loaded deflection limits.
    fn parent_control_states(&self) -> HashMap<usize, ParentControlState> {
        self.vehicles
            .iter()
            .map(|state| {
                (
                    state.descriptor.placement_index,
                    ParentControlState {
                        raw_task_index: state.descriptor.raw_task_index,
                        controls: state.raw.control_current(),
                        limit_radians: state.descriptor.physics.details.aero.vertical_scale,
                        gear_deployed: state.raw.gear(),
                        gear_phase: state.part_flags.gear_phase,
                        hatch_phase: state.part_flags.hatch_phase,
                        canopy_open: state.raw.canopy(),
                    },
                )
            })
            .collect()
    }

    /// Synchronizes train `Play Sound` expression gates from the live mission flow.
    pub fn sync_train_sound_gates(&mut self, session: &GameplaySession) {
        for train in &mut self.trains {
            if let Some(&raw_task_index) = train.plan.raw_task_indices().first() {
                train.play_sound_enabled = session.train_play_sound(raw_task_index).unwrap_or(true);
            }
        }
    }

    /// Synchronizes loaded CarAI task container gating from the live mission flow.
    pub fn sync_car_ai_gates(&mut self, session: &GameplaySession) {
        for state in &mut self.vehicles {
            state.car_ai_enabled = state
                .descriptor
                .car_ai_raw_task_index
                .is_none_or(|raw_task_index| session.raw_task_container_enabled(raw_task_index));
        }
    }

    /// Advances the runtime by real elapsed seconds at fixed 30 Hz ticks.
    pub fn step(
        &mut self,
        delta_seconds: f64,
        controls: &[VehicleControlInput],
        collision: &CollisionWorld,
    ) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let previous_tick = simulation_tick(self.elapsed_seconds);

        self.elapsed_seconds += delta_seconds;

        let current_tick = simulation_tick(self.elapsed_seconds);
        let ticks = current_tick.saturating_sub(previous_tick);

        self.apply_direct_dispatches(controls, collision);

        for _ in 0..ticks {
            self.step_fallback_tick(controls, collision);
        }
    }

    /// Applies every newly advanced AnimTask dispatch in tick order.
    fn apply_direct_dispatches(
        &mut self,
        controls: &[VehicleControlInput],
        collision: &CollisionWorld,
    ) {
        let controls_by_task = controls_by_task(controls);

        for state in &mut self.vehicles {
            let Some(control) = controls_by_task
                .get(&state.descriptor.raw_task_index)
                .copied()
                .filter(|control| control.running)
            else {
                continue;
            };

            for dispatch in &control.dispatches {
                if state.last_dispatch == Some(dispatch.dispatch_count) {
                    continue;
                }

                dispatch_direct_vehicle(
                    state,
                    &dispatch.parameters,
                    dispatch.dispatch_count,
                    collision,
                );
            }
        }

        for train in &mut self.trains {
            let Some(control) =
                lead_train_control(train, &controls_by_task).filter(|control| control.running)
            else {
                continue;
            };

            for dispatch in &control.dispatches {
                dispatch_new_train(train, &dispatch.parameters, dispatch.dispatch_count);
            }
        }
    }

    /// Advances non-AnimTask-driven vehicles, doors, explosions and consist sound.
    fn step_fallback_tick(&mut self, controls: &[VehicleControlInput], collision: &CollisionWorld) {
        let controls_by_task = controls_by_task(controls);

        self.step_vehicles(&controls_by_task, collision, false);
        self.step_trains(&controls_by_task, true);
        self.step_vehicle_doors();
        self.step_vehicle_parts();
        self.step_radars();
        self.step_ai_guns();
        self.step_rocket_pods(collision);
    }

    /// Advances every loaded vehicle door one fixed 30 Hz callback tick.
    fn step_vehicle_doors(&mut self) {
        for follower in &mut self.followers {
            if let Some(door) = &mut follower.door {
                door.advance_tick();
            }
        }
    }

    /// Advances every loaded radar dish one fixed 30 Hz callback tick.
    fn step_radars(&mut self) {
        for radar in &mut self.radars {
            radar.advance_tick();
        }
    }

    /// Advances every loaded AI stationary gun one fixed 30 Hz aiming tick.
    fn step_ai_guns(&mut self) {
        let viewer = self.viewer;

        for gun in &mut self.ai_guns {
            gun.advance_tick(viewer);
        }
    }

    /// Advances every loaded rocket pod and active missile one fixed 30 Hz tick.
    fn step_rocket_pods(&mut self, collision: &CollisionWorld) {
        let owner_speeds: Vec<RocketPodOwnerSpeed> = self
            .vehicles
            .iter()
            .map(|state| RocketPodOwnerSpeed {
                raw_task_index: state.descriptor.raw_task_index,
                speed_metres_per_second: state.raw.speed_metres_per_second().abs(),
            })
            .collect();

        self.rocket_pods.step(collision, &owner_speeds);
    }

    /// Replaces the hostile target positions scanned by loaded rocket pods.
    pub fn set_rocket_targets(&mut self, targets: &[RenderPosition]) {
        self.rocket_pods.set_targets(targets);
    }

    /// Returns live loaded rocket-pod cooldown and launch states.
    #[must_use]
    pub fn rocket_pod_states(&self) -> Vec<RocketPodState> {
        self.rocket_pods.states()
    }

    /// Returns in-flight rocket-pod missile states.
    #[must_use]
    pub fn rocket_missile_states(&self) -> Vec<RocketPodMissileState> {
        self.rocket_pods.missile_states()
    }

    /// Drains rocket-pod impact events emitted since the previous call.
    pub fn drain_rocket_pod_impacts(&mut self) -> Vec<RocketPodImpact> {
        self.rocket_pods.drain_impacts()
    }

    /// Advances every loaded gear, hatch and cockpit part one fixed 30 Hz tick.
    fn step_vehicle_parts(&mut self) {
        let mut parents: HashMap<usize, ParentPartState> = self
            .vehicles
            .iter()
            .map(|state| {
                (
                    state.descriptor.placement_index,
                    ParentPartState {
                        gear_deployed: state.raw.gear(),
                        canopy_open: state.raw.canopy(),
                        flags: state.part_flags,
                    },
                )
            })
            .collect();

        for follower in &mut self.followers {
            let Some(parent) = parents.get_mut(&follower.parent_index) else {
                continue;
            };

            if let Some(cockpit) = &mut follower.cockpit {
                cockpit.advance_tick(parent.canopy_open);
            }

            if let Some(gear) = &mut follower.gear {
                parent.flags.gear_phase =
                    gear.advance_tick(parent.gear_deployed, parent.flags.hatch_phase);
            }

            if let Some(hatch) = &mut follower.hatch {
                parent.flags.hatch_phase =
                    hatch.advance_tick(parent.gear_deployed, parent.flags.gear_phase);
            }
        }

        for (placement_index, parent) in parents {
            if let Some(vehicle) = self
                .vehicles
                .iter_mut()
                .find(|state| state.descriptor.placement_index == placement_index)
            {
                vehicle.part_flags = parent.flags;
            }
        }
    }

    /// Advances all vehicle states using either direct dispatches or routes.
    fn step_vehicles(
        &mut self,
        controls_by_task: &HashMap<usize, &VehicleControlInput>,
        collision: &CollisionWorld,
        dispatch_direct: bool,
    ) {
        for state in &mut self.vehicles {
            let control = controls_by_task
                .get(&state.descriptor.raw_task_index)
                .copied();

            step_vehicle_tick(state, control, collision, dispatch_direct);
        }
    }

    /// Advances all train consists with direct controls either stepped or skipped.
    fn step_trains(
        &mut self,
        controls_by_task: &HashMap<usize, &VehicleControlInput>,
        skip_running: bool,
    ) {
        for train in &mut self.trains {
            let control = lead_train_control(train, controls_by_task);

            step_train_tick(train, control, skip_running);
        }
    }

    /// Returns the current fixed-step interpolation fraction in `0..=1`.
    #[must_use]
    pub fn interpolation_alpha(&self) -> f32 {
        let tick = simulation_tick(self.elapsed_seconds);
        let phase = self.elapsed_seconds * f64::from(SIMULATION_HZ) - tick as f64;

        phase.clamp(0.0, 1.0) as f32
    }

    /// Advances every vehicle, door and train by exactly one 30 Hz tick.
    pub fn step_tick(&mut self, controls: &[VehicleControlInput], collision: &CollisionWorld) {
        let controls_by_task = controls_by_task(controls);

        self.step_vehicles(&controls_by_task, collision, true);
        self.step_trains(&controls_by_task, false);
        self.step_vehicle_doors();
        self.step_vehicle_parts();
        self.step_radars();
        self.step_ai_guns();
        self.step_rocket_pods(collision);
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
        let transforms = self.sampled_transforms(alpha);
        let lagged_transforms = self
            .followers
            .iter()
            .any(|follower| follower.lag_parent_tick)
            .then(|| self.sampled_train_transforms(alpha, true));
        let mut updates = transforms
            .iter()
            .map(|(&placement_index, &transform)| {
                DynamicPlacementUpdate::new(placement_index, transform).build()
            })
            .collect::<Vec<_>>();
        let parent_controls = self.parent_control_states();

        for follower in &self.followers {
            let parent_map = if follower.lag_parent_tick {
                lagged_transforms.as_ref().unwrap_or(&transforms)
            } else {
                &transforms
            };
            let Some(&parent) = parent_map.get(&follower.parent_index) else {
                continue;
            };
            let local_pose = if let Some(rudder) = &follower.rudder {
                let Some(control) = parent_controls.get(&follower.parent_index) else {
                    continue;
                };

                rudder.local_pose(
                    follower.local_translation,
                    follower.local_rotation,
                    control.controls,
                    control.limit_radians,
                )
            } else if let Some(cockpit) = &follower.cockpit {
                cockpit.motion.local_pose(
                    follower.local_translation,
                    follower.local_rotation,
                    alpha,
                )
            } else if let Some(hatch) = &follower.hatch {
                hatch
                    .motion
                    .local_pose(follower.local_translation, follower.local_rotation, alpha)
            } else if let Some(gear) = &follower.gear {
                let Some(control) = parent_controls.get(&follower.parent_index) else {
                    continue;
                };

                gear.local_pose(
                    follower.local_translation,
                    follower.local_rotation,
                    alpha,
                    control.gear_deployed,
                    control.controls.third,
                )
            } else if let Some(door) = &follower.door {
                door.local_pose(follower.local_translation, follower.local_rotation, alpha)
            } else {
                SceneTransform {
                    translation: follower.local_translation,
                    rotation: follower.local_rotation,
                }
            };
            let local_pose = follower
                .wheel
                .and_then(|binding| {
                    let state = self.vehicles.get(binding.vehicle_index)?;
                    let height = state.raw.wheel_height_offset_at(binding.wheel_index);
                    let rotation = local_pose
                        .rotation
                        .combined(state.raw.wheel_local_rotation(binding.wheel_index));

                    Some(SceneTransform {
                        translation: RenderPosition {
                            y: local_pose.translation.y + height,
                            ..local_pose.translation
                        },
                        rotation,
                    })
                })
                .unwrap_or(local_pose);
            let composed = parent.compose(local_pose.translation, local_pose.rotation);
            let (transform, replicas) = follower
                .rotor
                .and_then(|binding| {
                    let state = self.vehicles.get(binding.vehicle_index)?;
                    let raw = &state.raw;
                    let rotation = raw.rotor_rotation(binding.rotor_index, composed.rotation, 0);
                    let count = raw.rotor_copy_count(binding.rotor_index);
                    let replicas = (1..count)
                        .map(|copy_index| SceneTransform {
                            translation: composed.translation,
                            rotation: raw.rotor_rotation(
                                binding.rotor_index,
                                composed.rotation,
                                copy_index,
                            ),
                        })
                        .collect();

                    Some((
                        SceneTransform {
                            translation: composed.translation,
                            rotation,
                        },
                        replicas,
                    ))
                })
                .unwrap_or((composed, Vec::new()));

            updates.push(
                DynamicPlacementUpdate::new(follower.placement_index, transform)
                    .replicas(replicas)
                    .build(),
            );
        }

        for radar in &self.radars {
            updates.push(
                DynamicPlacementUpdate::new(radar.placement_index, radar.local_pose(alpha)).build(),
            );
        }

        for gun in &self.ai_guns {
            updates.push(
                DynamicPlacementUpdate::new(gun.placement_index, gun.local_pose(alpha)).build(),
            );
        }

        updates.sort_by_key(|update| update.placement_index);

        updates
    }

    /// Samples root vehicle and train task poses at one interpolation fraction.
    #[must_use]
    pub fn sampled_task_poses(&self, alpha: f32) -> Vec<VehicleTaskPose> {
        let alpha = alpha.clamp(0.0, 1.0);
        let transforms = self.sampled_transforms(alpha);
        let mut poses = Vec::new();

        for state in &self.vehicles {
            if let Some(&transform) = transforms.get(&state.descriptor.placement_index) {
                poses.push(VehicleTaskPose {
                    raw_task_index: state.descriptor.raw_task_index,
                    transform,
                });
            }
        }

        for train in &self.trains {
            for (&placement_index, &raw_task_index) in train
                .placement_indices
                .iter()
                .zip(train.plan.raw_task_indices())
            {
                if let Some(&transform) = transforms.get(&placement_index) {
                    poses.push(VehicleTaskPose {
                        raw_task_index,
                        transform,
                    });
                }
            }
        }

        poses.sort_by_key(|pose| pose.raw_task_index);

        poses
    }

    /// Samples render-interpolated root placement transforms in index order.
    fn sampled_transforms(&self, alpha: f32) -> HashMap<usize, SceneTransform> {
        let mut transforms = HashMap::new();

        for state in &self.vehicles {
            let transform = if alpha >= 1.0 {
                state.transform()
            } else {
                state.sampled_transform(alpha)
            };
            transforms.insert(state.descriptor.placement_index, transform);
        }

        transforms.extend(self.sampled_train_transforms(alpha, false));

        transforms
    }

    /// Samples train car transforms, optionally one fixed tick behind the render clock.
    fn sampled_train_transforms(
        &self,
        alpha: f32,
        lag_tick: bool,
    ) -> HashMap<usize, SceneTransform> {
        let mut transforms = HashMap::new();

        for train in &self.trains {
            let samples = if lag_tick {
                train.plan.sample_state_lagged(&train.travel, alpha)
            } else {
                train.plan.sample_state_interpolated(&train.travel, alpha)
            };

            for sample in samples {
                let Some(placement_index) = train_placement_index(train, sample.raw_task_index)
                else {
                    continue;
                };
                transforms.insert(placement_index, sample.transform);
            }
        }

        transforms
    }

    /// Returns live loaded radar dish sweep states.
    #[must_use]
    pub fn radar_dish_states(&self) -> Vec<RadarDishState> {
        self.radars
            .iter()
            .map(RadarDishInstance::snapshot)
            .collect()
    }

    /// Applies one radial explosion and returns newly destroyed magic objects.
    pub fn apply_explosion(
        &mut self,
        center: RenderPosition,
        radius: f32,
        falloff: f32,
        damage: f32,
    ) -> Vec<ExplodeMagicObjectState> {
        if !radius.is_finite() || !falloff.is_finite() || !damage.is_finite() {
            return Vec::new();
        }

        let mut destroyed = Vec::new();

        for object in &mut self.explode_magic_objects {
            if object.apply_explosion(center, radius, falloff, damage) {
                destroyed.push(object.snapshot());
            }
        }

        destroyed
    }

    /// Returns live loaded exploding magic-object blast and destruction states.
    #[must_use]
    pub fn explode_magic_object_states(&self) -> Vec<ExplodeMagicObjectState> {
        self.explode_magic_objects
            .iter()
            .map(ExplodeMagicObjectInstance::snapshot)
            .collect()
    }

    /// Returns live loaded AI stationary gun aiming states.
    #[must_use]
    pub fn ai_gun_states(&self) -> Vec<AiGunState> {
        self.ai_guns.iter().map(AiGunInstance::snapshot).collect()
    }

    /// Stops one loaded radar dish by setting its target sweep rate to zero.
    pub fn stop_radar_dish(&mut self, placement_index: usize) {
        if let Some(radar) = self
            .radars
            .iter_mut()
            .find(|radar| radar.placement_index == placement_index)
        {
            radar.motion.stop();
        }
    }

    /// Returns loaded world sound source states.
    #[must_use]
    pub fn sound_states(&self) -> Vec<WorldSoundState> {
        let mut states: Vec<WorldSoundState> = self
            .vehicles
            .iter()
            .filter_map(VehicleState::sound_state)
            .collect();

        for train in &self.trains {
            let samples = train.plan.sample_state(&train.travel);
            let multiple_cars = train.plan.raw_task_indices().len() > 1;

            for (index, sample) in samples.into_iter().enumerate() {
                let Some(placement_index) = train_placement_index(train, sample.raw_task_index)
                else {
                    continue;
                };
                let sound_name = if index == 0 && multiple_cars {
                    TRAIN_LEAD_LOOP_SOUND
                } else {
                    TRAIN_TRAILER_LOOP_SOUND
                };

                states.push(WorldSoundState {
                    placement_index,
                    raw_task_index: sample.raw_task_index,
                    sound_name: sound_name.to_owned(),
                    position: sample.transform.translation,
                    orientation: None,
                    active: train.sound_active,
                    parameters: vec![train.sound_factor, f32::from(train.sound_active)],
                });
            }
        }

        states.extend(self.radars.iter().map(RadarDishInstance::sound_state));
        states.extend(self.ai_guns.iter().filter_map(AiGunInstance::sound_state));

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

/// Authored initial gear and canopy latches for one vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VehicleInitialOptions {
    /// Initial plane gear deployment latch.
    gear: bool,

    /// Initial plane canopy latch.
    canopy: bool,
}

/// Collects authored initial gear and canopy latches keyed by vehicle placement index.
fn initial_options_by_parent(vehicles: &[VehicleState]) -> HashMap<usize, VehicleInitialOptions> {
    vehicles
        .iter()
        .map(|state| {
            (
                state.descriptor.placement_index,
                VehicleInitialOptions {
                    gear: state.descriptor.options.gear,
                    canopy: state.descriptor.options.canopy,
                },
            )
        })
        .collect()
}

/// Converts continuous seconds into whole 30 Hz ticks with the shared flow slack.
fn simulation_tick(seconds: f64) -> u64 {
    ((seconds * f64::from(SIMULATION_HZ)) + 1.0e-6)
        .floor()
        .max(0.0) as u64
}

/// Indexes one frame's controls by raw task index.
fn controls_by_task(controls: &[VehicleControlInput]) -> HashMap<usize, &VehicleControlInput> {
    controls
        .iter()
        .map(|control| (control.raw_task_index, control))
        .collect()
}

/// Looks up the control driving one train's lead task.
fn lead_train_control<'a>(
    train: &TrainState,
    controls: &HashMap<usize, &'a VehicleControlInput>,
) -> Option<&'a VehicleControlInput> {
    let lead_task = train
        .plan
        .raw_task_indices()
        .first()
        .copied()
        .unwrap_or(usize::MAX);

    controls.get(&lead_task).copied()
}

/// Applies one direct vehicle control dispatch.
fn dispatch_direct_vehicle(
    state: &mut VehicleState,
    parameters: &[f32],
    dispatch_count: u64,
    collision: &CollisionWorld,
) {
    if state.life.exploded {
        return;
    }

    state.controls.car_ai_status.active = false;
    state.raw.begin_tick();
    state
        .raw
        .dispatch(state.descriptor.kind, parameters, dispatch_count, collision);
    state.sync_from_raw();
    state.last_dispatch = Some(dispatch_count);
    state.life.running = true;
    state.life.was_running = true;
}

/// Advances one vehicle tick from either direct controls or CarAI routes.
fn step_vehicle_tick(
    state: &mut VehicleState,
    control: Option<&VehicleControlInput>,
    collision: &CollisionWorld,
    dispatch_direct: bool,
) {
    if state.life.exploded {
        state.advance_explosion();

        return;
    }

    if let Some(control) = control {
        if control.running {
            if dispatch_direct {
                dispatch_direct_vehicle(
                    state,
                    &control.parameters,
                    control.dispatch_count,
                    collision,
                );
            }

            return;
        }

        state.controls.car_ai_status.active = false;
        state.life.running = false;
        state.life.was_running = false;
        state.raw.begin_tick();
        state.sync_from_raw();

        return;
    }

    let route_running = state.car_ai_enabled && state.has_active_car_ai_route();

    state.life.running = route_running;

    if route_running {
        step_route_vehicle(state, collision);
    } else {
        state.controls.car_ai_status.active = false;
        state.life.was_running = false;
        state.raw.begin_tick();
        state.sync_from_raw();
    }
}

/// Advances one CarAI-routed vehicle tick.
fn step_route_vehicle(state: &mut VehicleState, collision: &CollisionWorld) {
    let Some(route_control) = state.car_ai_control() else {
        state.controls.car_ai_status.active = false;
        state.life.running = false;
        state.life.was_running = false;

        return;
    };

    state.raw.begin_tick();

    if state.life.was_running {
        state.raw.dispatch(
            state.descriptor.kind,
            &route_control.parameters,
            route_control.dispatch_count,
            collision,
        );
    } else {
        state.raw.dispatch(state.descriptor.kind, &[], 0, collision);
    }

    state.sync_from_raw();
    state.life.was_running = true;
}

/// Applies one newly advanced AnimTask dispatch to a train.
fn dispatch_new_train(train: &mut TrainState, parameters: &[f32], dispatch_count: u64) {
    if train.last_dispatch == Some(dispatch_count) {
        return;
    }

    let target = parameters.first().copied().filter(|value| *value != -1.0);

    train.running = true;
    train.last_dispatch = Some(dispatch_count);

    if dispatch_count == 0 {
        train.travel = train.plan.initial_travel_state();
        train.travel.was_running = true;
    } else {
        train.plan.step_travel(&mut train.travel, true, target);
    }

    update_train_sound(train, true);
}

/// Advances one train tick from either direct controls or idle playback.
fn step_train_tick(
    train: &mut TrainState,
    control: Option<&VehicleControlInput>,
    skip_running: bool,
) {
    let running = control.is_some_and(|control| control.running);

    if running && skip_running {
        return;
    }

    let target = control.and_then(first_train_target);

    train.running = running;

    if train.exploded {
        train.plan.step_travel(&mut train.travel, false, None);
        train.sound_active = false;
        train.sound_factor = TRAIN_LOOP_MIN_GAIN;

        return;
    }

    train.plan.step_travel(&mut train.travel, running, target);
    update_train_sound(train, running);
}

/// Reads the first valid train target parameter from one control block.
fn first_train_target(control: &VehicleControlInput) -> Option<f32> {
    control
        .parameters
        .first()
        .copied()
        .filter(|value| *value != -1.0)
}

/// Updates train loop sound flags from its throttle.
fn update_train_sound(train: &mut TrainState, running: bool) {
    train.sound_active = train.play_sound_enabled && running && train.travel.throttle > 0.001;
    train.sound_factor =
        (train.travel.throttle * TRAIN_LOOP_GAIN_SCALE).clamp(TRAIN_LOOP_MIN_GAIN, 1.0);
}

/// Resolved vehicle record inputs before physics decoding.
struct ResolvedVehicle<'a> {
    /// Vehicle family.
    kind: VehicleKind,

    /// Authored vehicle motion parameters.
    motion: &'a igix_mission::VehicleMotion,

    /// Root placement index in the world placement list.
    placement_index: usize,

    /// Root placement supplying the initial transform.
    placement: &'a crate::model::ModelPlacement,
}

/// Resolves one mission vehicle record to its kind, motion and root placement.
fn resolve_vehicle<'a>(
    record: &'a igix_mission::StaticModelRecord,
    placements: &'a [crate::model::ModelPlacement],
) -> Option<ResolvedVehicle<'a>> {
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

    Some(ResolvedVehicle {
        kind,
        motion,
        placement_index,
        placement,
    })
}

/// Builds one vehicle descriptor from a static model record and loaded physics.
fn build_descriptor(
    record: &igix_mission::StaticModelRecord,
    placements: &[crate::model::ModelPlacement],
    model_meshes: &[ModelMesh],
    definitions: Option<&GameplayDefinitions>,
    routes: &HashMap<i32, CarAiSchedule>,
) -> Result<Option<VehicleDescriptor>, WorldError> {
    let Some(resolved) = resolve_vehicle(record, placements) else {
        return Ok(None);
    };
    let physics = decode_record_physics(
        record,
        resolved.kind,
        resolved.placement_index,
        placements,
        model_meshes,
        definitions,
    )?;
    let schedule = routes
        .get(&record.header.task_id)
        .cloned()
        .unwrap_or_default();

    Ok(Some(VehicleDescriptor {
        raw_task_index: record.header.raw_task_index,
        placement_index: resolved.placement_index,
        kind: resolved.kind,
        initial: resolved.placement.transform,
        original_thrust: resolved.motion.original_thrust,
        initial_speed: VehicleVector {
            x: resolved.motion.speed.x,
            y: resolved.motion.speed.y,
            z: resolved.motion.speed.z,
        },
        physics,
        route: schedule.nodes,
        route_commands: schedule.commands,
        car_ai_raw_task_index: schedule.raw_task_index,
        options: resolved.motion.options.clone(),
    }))
}

/// Decodes one vehicle's physics definition and binds loaded wheel model anchors.
fn decode_record_physics(
    record: &igix_mission::StaticModelRecord,
    kind: VehicleKind,
    placement_index: usize,
    placements: &[crate::model::ModelPlacement],
    model_meshes: &[ModelMesh],
    definitions: Option<&GameplayDefinitions>,
) -> Result<VehiclePhysics, WorldError> {
    let definition = definitions.and_then(|definitions| {
        definitions
            .physics_objects
            .iter()
            .find(|item| item.spec.model.eq_ignore_ascii_case(&record.model))
    });
    let definition = definition.ok_or_else(|| {
        WorldError::context(
            WorldErrorKind::InvalidScene,
            &record.model,
            "vehicle has no physics object definition",
        )
    })?;
    let mut physics = decode_physics(definition, kind).map_err(|reason| {
        WorldError::context(WorldErrorKind::InvalidScene, &record.model, reason)
    })?;

    if kind == VehicleKind::Heli
        && let Some(definitions) = definitions
    {
        physics.details.rotors = collect_rotor_configs(definitions, placements, placement_index)
            .map_err(|reason| {
                WorldError::context(WorldErrorKind::InvalidScene, &record.model, reason)
            })?;
    }

    if kind == VehicleKind::Car {
        bind_car_physics_attachments(
            &mut physics,
            definition,
            definitions,
            placements,
            model_meshes,
            placement_index,
            &record.model,
        )?;
    }

    Ok(physics)
}

/// Binds loaded wheel payloads and model anchor data to one car physics record.
fn bind_car_physics_attachments(
    physics: &mut VehiclePhysics,
    definition: &PhysicsObjectDefinition,
    definitions: Option<&GameplayDefinitions>,
    placements: &[crate::model::ModelPlacement],
    model_meshes: &[ModelMesh],
    placement_index: usize,
    record_model: &str,
) -> Result<(), WorldError> {
    if let Some(definitions) = definitions {
        let wheel_physics = collect_wheel_configs(definitions, placements, placement_index)
            .map_err(|reason| {
                WorldError::context(WorldErrorKind::InvalidScene, record_model, reason)
            })?;

        if wheel_physics.len() != physics.details.wheels.len() {
            return Err(WorldError::context(
                WorldErrorKind::InvalidScene,
                record_model,
                format!(
                    "car physics defines {} wheels but {} wheel attachments were loaded",
                    physics.details.wheels.len(),
                    wheel_physics.len()
                ),
            ));
        }

        physics.details.wheel_physics = wheel_physics;
    }

    if let Some(mesh) = placements
        .get(placement_index)
        .and_then(|placement| model_meshes.get(placement.mesh_index))
    {
        assign_wheel_anchors(physics, definition, mesh);
    }

    Ok(())
}

/// Degrees-to-radians factor used by loaded rotor tilt limits.
const AUDIO_DEGREES_TO_RADIANS: f32 = 0.017_453_293;

/// One attachment placement paired with its matching physics definition.
struct AttachedPhysicsDefinition<'a> {
    /// Render placement index of the attachment.
    placement_index: usize,

    /// Loaded physics definition matching the attachment model.
    definition: &'a PhysicsObjectDefinition,
}

/// Collects physics definitions of one attachment task type under a root placement.
fn attached_physics_definitions<'a>(
    definitions: &'a GameplayDefinitions,
    placements: &'a [crate::model::ModelPlacement],
    root_placement_index: usize,
    task_type: &str,
) -> Vec<AttachedPhysicsDefinition<'a>> {
    let Some(root) = placements.get(root_placement_index) else {
        return Vec::new();
    };

    placements
        .iter()
        .enumerate()
        .filter_map(|(placement_index, placement)| {
            if placement.attachment_path.is_empty()
                || placement.raw_task_index != root.raw_task_index
                || placement.model_instance_index != root.model_instance_index
            {
                return None;
            }

            let definition = definitions
                .physics_objects
                .iter()
                .find(|item| item.spec.model.eq_ignore_ascii_case(&placement.model_name))?;

            if definition
                .task_type
                .as_symbol()
                .is_none_or(|symbol| symbol != task_type)
            {
                return None;
            }

            Some(AttachedPhysicsDefinition {
                placement_index,
                definition,
            })
        })
        .collect()
}

/// Collects rotor configurations bound to attachment placements under one heli.
fn collect_rotor_configs(
    definitions: &GameplayDefinitions,
    placements: &[crate::model::ModelPlacement],
    root_placement_index: usize,
) -> Result<Vec<VehicleRotorConfig>, String> {
    let attached = attached_physics_definitions(
        definitions,
        placements,
        root_placement_index,
        "TASKTYPE_ROTOR",
    );
    let mut rotors = Vec::with_capacity(attached.len());

    for attached_definition in attached {
        let mut rotor = decode_rotor_config(attached_definition.definition)?;
        rotor.placement_index = Some(attached_definition.placement_index);
        rotors.push(rotor);
    }

    Ok(rotors)
}

/// Decodes one loaded `TASKTYPE_ROTOR` payload into runtime configuration.
fn decode_rotor_config(definition: &PhysicsObjectDefinition) -> Result<VehicleRotorConfig, String> {
    let payload = &definition.spec.payload;

    if payload.len() != 6 {
        return Err(format!(
            "rotor physics payload for '{}' has {} values, expected 6",
            definition.spec.model,
            payload.len()
        ));
    }

    let blade_count = require_payload_i32(payload, 2, "rotor blade count")?;

    if blade_count < 0 {
        return Err(format!(
            "rotor physics payload for '{}' has negative blade count",
            definition.spec.model
        ));
    }

    let _name = require_payload_text(payload, 5, "rotor name")?;

    Ok(VehicleRotorConfig {
        main_force: require_payload_i32(payload, 0, "rotor main force")? != 0,
        tail_force: require_payload_i32(payload, 1, "rotor tail force")? != 0,
        blade_count,
        tilt_limit: require_payload_number(payload, 3, "rotor tilt limit")?
            * AUDIO_DEGREES_TO_RADIANS,
        blade_speed: require_payload_number(payload, 4, "rotor blade speed")?,
        placement_index: None,
    })
}

/// Collects wheel physics configurations bound to attachment placements under one car.
fn collect_wheel_configs(
    definitions: &GameplayDefinitions,
    placements: &[crate::model::ModelPlacement],
    root_placement_index: usize,
) -> Result<Vec<VehicleWheelPhysicsConfig>, String> {
    let attached = attached_physics_definitions(
        definitions,
        placements,
        root_placement_index,
        "TASKTYPE_WHEEL",
    );
    let mut wheels = Vec::with_capacity(attached.len());

    for attached_definition in attached {
        let mut wheel = decode_wheel_physics_config(attached_definition.definition)?;
        wheel.placement_index = Some(attached_definition.placement_index);
        wheels.push(wheel);
    }

    Ok(wheels)
}

/// Decodes one loaded `TASKTYPE_WHEEL` physics payload into runtime configuration.
fn decode_wheel_physics_config(
    definition: &PhysicsObjectDefinition,
) -> Result<VehicleWheelPhysicsConfig, String> {
    let payload = &definition.spec.payload;

    if payload.len() != 3 {
        return Err(format!(
            "wheel physics payload for '{}' has {} values, expected 3",
            definition.spec.model,
            payload.len()
        ));
    }

    let name = require_payload_text(payload, 0, "wheel name block")?;

    if name.trim().is_empty() {
        return Err(format!(
            "wheel physics payload for '{}' has an empty name block",
            definition.spec.model
        ));
    }

    let spin_radius_metres = require_payload_number(payload, 1, "wheel spin radius")?;
    let ground_height_extent_metres =
        require_payload_number(payload, 2, "wheel ground-height extent")?;

    if spin_radius_metres <= 0.0 || ground_height_extent_metres <= 0.0 {
        return Err(format!(
            "wheel physics payload for '{}' requires positive radius and ground-height extent",
            definition.spec.model
        ));
    }

    Ok(VehicleWheelPhysicsConfig {
        spin_radius_metres,
        ground_height_extent_metres,
        placement_index: None,
    })
}

/// Copies loaded model MVTX bone anchors and scales into car wheel entries.
fn assign_wheel_anchors(
    physics: &mut VehiclePhysics,
    definition: &PhysicsObjectDefinition,
    mesh: &ModelMesh,
) {
    let bones = &definition.spec.bones;

    for wheel in &mut physics.details.wheels {
        if wheel.node_index < 0 {
            continue;
        }

        let Some(bone) = bones.get(wheel.node_index as usize) else {
            continue;
        };

        wheel.primary_scale = bone.y;
        wheel.secondary_scale = bone.z;
        wheel.attachment_side = bone.attachment;

        if let Some(anchor) = mesh.magic_vertices.get(bone.kind.max(0) as usize) {
            wheel.local_position = Some(*anchor);
        }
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

    for (raw_task_index, raw) in mission.world_state.raw_tasks.iter().enumerate() {
        if raw.type_name != "CarAI" {
            continue;
        }

        if let Some(route) = car_ai_route(
            raw_task_index,
            raw,
            &tree,
            &graphs,
            &paths,
            &commands,
            origin_engine,
        ) {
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
    /// Raw mission task index owning this CarAI definition.
    raw_task_index: Option<usize>,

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
    raw_task_index: usize,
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
    let mut schedule = CarAiSchedule {
        raw_task_index: Some(raw_task_index),
        ..CarAiSchedule::default()
    };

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

/// Validates and decodes the loaded physics payload fields used by the runtime.
fn decode_physics(
    definition: &PhysicsObjectDefinition,
    kind: VehicleKind,
) -> Result<VehiclePhysics, String> {
    let payload = &definition.spec.payload;
    let primary = validate_positive(definition.spec.primary_tuning, "primary tuning")?;
    let dimensions = VehicleVector {
        x: validate_positive(definition.spec.secondary_tuning, "dimension x")?,
        y: validate_positive(definition.spec.tertiary_tuning, "dimension y")?,
        z: validate_positive(definition.spec.quaternary_tuning, "dimension z")?,
    };

    validate_vehicle_payload(payload)?;

    let header = decode_header(payload)?;
    let mut physics = match kind {
        VehicleKind::Car => decode_car_physics(payload, primary, &header)?,
        VehicleKind::Heli => decode_air_physics(payload, primary, kind, &header)?,
        VehicleKind::Plane => decode_air_physics(payload, primary, kind, &header)?,
    };

    physics.details.dimensions = dimensions;

    Ok(physics)
}

/// Rejects non-finite or non-positive required physics tuning values.
fn validate_positive(value: f32, field: &str) -> Result<f32, String> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!(
            "vehicle physics {field} must be finite and positive"
        ))
    }
}

/// Validates the shared vehicle physics header, force records and trailing scalars.
fn validate_vehicle_payload(payload: &[DataValue]) -> Result<(), String> {
    if payload.len() < 14 {
        return Err("vehicle physics payload is truncated".to_owned());
    }

    for index in 0..10 {
        require_payload_number(payload, index, "header")?;
    }

    let count = payload_i32(payload, 10)
        .filter(|count| (0..=MAX_FORCE_SOURCES as i32).contains(count))
        .ok_or_else(|| "vehicle physics force-source count is invalid".to_owned())?
        as usize;
    let mut cursor: usize = 11;
    let records_end = cursor
        .checked_add(count * 7)
        .ok_or_else(|| "vehicle physics force-source count overflow".to_owned())?;

    if records_end + 3 > payload.len() {
        return Err("vehicle physics force-source records are truncated".to_owned());
    }

    while cursor < records_end {
        require_payload_number(payload, cursor, "force source")?;
        cursor += 1;
    }

    for index in records_end..records_end + 3 {
        require_payload_number(payload, index, "trailing scalar")?;
    }

    Ok(())
}

/// Decodes the shared ten-value header, force-source records and trailing scalars.
fn decode_header(payload: &[DataValue]) -> Result<PhysicsHeader, String> {
    let value = |index: usize| require_payload_number(payload, index, "header");
    let decoded = decode_force_sources(payload)?;

    Ok(PhysicsHeader {
        primary_health: value(0)?,
        first_scale: value(1)?,
        first_damping: value(2)?,
        second_scale: value(3)?,
        second_damping: value(4)?,
        third_scale: value(5)?,
        third_damping: value(6)?,
        drive_tuning: value(7)?,
        high_thrust: value(8)?,
        low_thrust: value(9)?,
        force_sources: decoded.sources,
        cursor: decoded.cursor,
    })
}

/// Decodes authored distributed force source records after the header values.
fn decode_force_sources(payload: &[DataValue]) -> Result<DecodedForceSources, String> {
    let count = require_payload_i32(payload, 10, "force-source count")?;

    if !(0..=MAX_FORCE_SOURCES as i32).contains(&count) {
        return Err("vehicle physics force-source count is invalid".to_owned());
    }

    let mut cursor = 11;
    let mut force_sources = Vec::with_capacity(count as usize);

    for _ in 0..count {
        force_sources.push(decode_force_source(payload, cursor)?);
        cursor += 7;
    }

    for index in cursor..cursor + 3 {
        require_payload_number(payload, index, "trailing scalar")?;
    }

    cursor += 3;

    Ok(DecodedForceSources {
        sources: force_sources,
        cursor,
    })
}

/// Decodes one seven-value force record into raw model-local coordinates.
fn decode_force_source(payload: &[DataValue], cursor: usize) -> Result<VehicleForceSource, String> {
    let magnitude = require_payload_number(payload, cursor, "force magnitude")?;
    let position_x =
        require_payload_number(payload, cursor + 1, "force position")? * RAW_UNITS_PER_METRE;
    let position_y =
        require_payload_number(payload, cursor + 2, "force position")? * RAW_UNITS_PER_METRE;
    let position_z =
        require_payload_number(payload, cursor + 3, "force position")? * RAW_UNITS_PER_METRE;
    let direction_x = require_payload_number(payload, cursor + 4, "force direction")?;
    let direction_y = require_payload_number(payload, cursor + 5, "force direction")?;
    let direction_z = require_payload_number(payload, cursor + 6, "force direction")?;
    let length =
        (direction_x * direction_x + direction_y * direction_y + direction_z * direction_z).sqrt();
    let scale = if length > 1.0e-6 { 1.0 / length } else { 0.0 };

    Ok(VehicleForceSource {
        magnitude,
        position: RenderPosition {
            x: position_x,
            y: position_y,
            z: position_z,
        },
        direction: VehicleVector {
            x: direction_x * scale,
            y: direction_y * scale,
            z: direction_z * scale,
        },
    })
}

/// Decodes car handling fields, wheel entries and authored effect metadata.
fn decode_car_physics(
    payload: &[DataValue],
    primary: f32,
    header: &PhysicsHeader,
) -> Result<VehiclePhysics, String> {
    let decoded_wheels = decode_wheel_entries(payload, header.cursor)?;
    let decoded_effects = decode_car_effects(payload, decoded_wheels.cursor)?;
    let wheels = decoded_wheels.wheels;
    let driven = wheels.iter().any(|wheel| wheel.driven);
    let max_steer = wheels
        .iter()
        .map(|wheel| wheel.max_steer_degrees)
        .fold(header.third_scale, f32::max);
    let damping = header.third_damping.clamp(0.0, 1.0);

    Ok(VehiclePhysics {
        mass: primary,
        engine_force: header.drive_tuning,
        control_damping: damping,
        max_steer_degrees: max_steer.max(0.0),
        thrust_up: header.high_thrust,
        thrust_down: header.low_thrust,
        wheel_count: wheels.len(),
        driven_wheel: driven,
        details: VehiclePhysicsDetails {
            dimensions: VehicleVector::default(),
            tuning: VehicleTuning {
                leading_tuning: header.primary_health,
                steering_damping: header.third_damping,
                throttle_damping: header.high_thrust,
                control_damping_second: damping,
                control_damping_third: damping,
                max_health: header.primary_health,
            },
            rotors: Vec::new(),
            car: VehicleCarSetup {
                use_wheel_task_flags: decoded_effects.use_wheel_task_flags,
                steer_scales_drive: decoded_effects.steer_scales_drive,
                suspension_offset_metres: decoded_effects.suspension_offset_metres,
            },
            wheels,
            wheel_physics: Vec::new(),
            force_sources: header.force_sources.clone(),
            aero: VehicleAero::default(),
            effects: decoded_effects.effects,
            child_indices: Vec::new(),
        },
    })
}

/// Decodes one car's six-field wheel entries and returns the following cursor.
fn decode_wheel_entries(payload: &[DataValue], start: usize) -> Result<DecodedWheels, String> {
    let count = require_payload_i32(payload, start, "car wheel count")?;

    if !(0..=16).contains(&count) {
        return Err("vehicle car wheel count is out of range".to_owned());
    }

    let mut cursor = start + 1;
    let mut wheels = Vec::with_capacity(count as usize);

    for index in 0..count {
        let field = |name: &str| format!("car wheel[{index}].{name}");

        wheels.push(VehicleWheel {
            steering: require_payload_i32(payload, cursor, &field("steering"))? != 0,
            driven: require_payload_i32(payload, cursor + 1, &field("driven"))? != 0,
            max_steer_degrees: require_payload_number(payload, cursor + 2, &field("max steer"))?,
            node_index: require_payload_i32(payload, cursor + 3, &field("node index"))?,
            probe_range_metres: require_payload_number(payload, cursor + 4, &field("probe range"))?,
            support_stiffness: require_payload_number(
                payload,
                cursor + 5,
                &field("support stiffness"),
            )?,
            local_position: None,
            primary_scale: 0.0,
            secondary_scale: 0.0,
            attachment_side: 0,
        });
        cursor += 6;
    }

    Ok(DecodedWheels { wheels, cursor })
}

/// Decodes the car suspension offset, sound name, explosion bones and smoke model.
fn decode_car_effects(payload: &[DataValue], start: usize) -> Result<DecodedCarEffects, String> {
    let suspension_offset_metres = require_payload_number(payload, start, "car suspension offset")?;
    let use_wheel_task_flags = require_payload_i32(payload, start + 1, "car wheel task flag")? != 0;
    let steer_scales_drive = require_payload_i32(payload, start + 2, "car steer drive flag")? != 0;
    let mut cursor = start + 3;
    let sound_text = require_payload_text(payload, cursor, "car sound name")?;
    let sound_name = (!sound_text.is_empty()).then_some(sound_text);
    cursor += 1;

    let bone_count = require_payload_i32(payload, cursor, "car explosion bone count")?;

    if !(0..=10).contains(&bone_count) {
        return Err("vehicle car explosion bone count is out of range".to_owned());
    }

    cursor += 1;

    let bones = collect_i32(payload, cursor, bone_count as usize, "car explosion bone")?;

    cursor += bone_count as usize;

    let smoke_text = require_payload_text(payload, cursor, "car smoke model")?;
    let smoke_model = (!smoke_text.is_empty()).then_some(smoke_text);

    if cursor + 1 != payload.len() {
        return Err(format!(
            "vehicle car physics payload has {} unexpected trailing value(s)",
            payload.len().saturating_sub(cursor + 1)
        ));
    }

    Ok(DecodedCarEffects {
        suspension_offset_metres,
        use_wheel_task_flags,
        steer_scales_drive,
        effects: VehicleEffects {
            sound_name,
            explosion_bone_indices: bones,
            smoke_model,
        },
    })
}

/// Decodes helicopter or plane handling, flight scales, forces and effects.
fn decode_air_physics(
    payload: &[DataValue],
    primary: f32,
    kind: VehicleKind,
    header: &PhysicsHeader,
) -> Result<VehiclePhysics, String> {
    let decoded = decode_air_effects(payload, kind, header.cursor)?;
    let first_damping = header.first_damping.clamp(0.0, 1.0);

    Ok(VehiclePhysics {
        mass: primary,
        engine_force: primary,
        control_damping: first_damping,
        max_steer_degrees: 0.0,
        thrust_up: header.high_thrust.max(0.0),
        thrust_down: header.low_thrust.max(0.0),
        wheel_count: 0,
        driven_wheel: false,
        details: VehiclePhysicsDetails {
            dimensions: VehicleVector::default(),
            tuning: VehicleTuning {
                leading_tuning: header.primary_health,
                steering_damping: first_damping,
                throttle_damping: 0.0,
                control_damping_second: header.second_damping.clamp(0.0, 1.0),
                control_damping_third: header.third_damping.clamp(0.0, 1.0),
                max_health: header.primary_health,
            },
            rotors: Vec::new(),
            car: VehicleCarSetup::default(),
            wheels: Vec::new(),
            wheel_physics: Vec::new(),
            force_sources: header.force_sources.clone(),
            aero: VehicleAero {
                vertical_scale: header.first_scale,
                lateral_scale: header.second_scale,
                yaw_scale: header.third_scale,
                max_speed_raw: header.drive_tuning,
            },
            effects: decoded.effects,
            child_indices: decoded.child_indices,
        },
    })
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
) -> Result<DecodedAirEffects, String> {
    let arrays = if kind == VehicleKind::Heli {
        decode_heli_arrays(payload, cursor)?
    } else {
        if cursor != payload.len() {
            return Err(format!(
                "vehicle plane physics payload has {} unexpected trailing value(s)",
                payload.len().saturating_sub(cursor)
            ));
        }

        HeliPayloadArrays {
            child_indices: Vec::new(),
            explosion_bones: Vec::new(),
        }
    };
    let sound_name = (kind == VehicleKind::Heli).then(|| "helicopter_1".to_owned());

    Ok(DecodedAirEffects {
        effects: VehicleEffects {
            sound_name,
            explosion_bone_indices: arrays.explosion_bones,
            smoke_model: None,
        },
        child_indices: arrays.child_indices,
    })
}

/// Decodes the two trailing helicopter child/explosion index arrays.
fn decode_heli_arrays(payload: &[DataValue], start: usize) -> Result<HeliPayloadArrays, String> {
    let first_count = require_payload_i32(payload, start, "heli child index count")?;

    if !(0..=64).contains(&first_count) {
        return Err("vehicle heli child index count is out of range".to_owned());
    }

    let mut cursor = start + 1;
    let child_indices = collect_i32(payload, cursor, first_count as usize, "heli child index")?;
    cursor += first_count as usize;

    let second_count = require_payload_i32(payload, cursor, "heli explosion bone count")?;

    if !(0..=64).contains(&second_count) {
        return Err("vehicle heli explosion bone count is out of range".to_owned());
    }

    cursor += 1;

    let explosion_bones = collect_i32(
        payload,
        cursor,
        second_count as usize,
        "heli explosion bone",
    )?;
    cursor += second_count as usize;

    if cursor != payload.len() {
        return Err(format!(
            "vehicle heli physics payload has {} unexpected trailing value(s)",
            payload.len().saturating_sub(cursor)
        ));
    }

    Ok(HeliPayloadArrays {
        child_indices,
        explosion_bones,
    })
}

/// Reads an index array of authored integer values.
fn collect_i32(
    payload: &[DataValue],
    start: usize,
    count: usize,
    field: &str,
) -> Result<Vec<i32>, String> {
    let mut output = Vec::with_capacity(count);

    for index in 0..count {
        output.push(require_payload_i32(payload, start + index, field)?);
    }

    Ok(output)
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

/// Requires one integer payload field.
fn require_payload_i32(payload: &[DataValue], index: usize, field: &str) -> Result<i32, String> {
    payload_i32(payload, index)
        .ok_or_else(|| format!("vehicle physics payload {field} at {index} is missing or invalid"))
}

/// Requires one finite numeric payload field.
fn require_payload_number(payload: &[DataValue], index: usize, field: &str) -> Result<f32, String> {
    payload_number(payload, index)
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("vehicle physics payload {field} at {index} is missing or invalid"))
}

/// Requires one text payload field.
fn require_payload_text(
    payload: &[DataValue],
    index: usize,
    field: &str,
) -> Result<String, String> {
    payload_text(payload, index)
        .ok_or_else(|| format!("vehicle physics payload {field} at {index} is missing or invalid"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::{CharacterBehavior, DynamicPlacement};
    use crate::model::PlacementKind;
    use igix_gameplay::player::{CollisionBox, CollisionWorld, WorldVector};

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

    fn test_physics_details() -> VehiclePhysicsDetails {
        VehiclePhysicsDetails {
            dimensions: VehicleVector {
                x: 2.2,
                y: 7.8,
                z: 3.0,
            },
            tuning: VehicleTuning {
                leading_tuning: 90.0,
                steering_damping: 0.95,
                throttle_damping: 0.95,
                control_damping_second: 0.95,
                control_damping_third: 0.95,
                max_health: 30_000.0,
            },
            ..VehiclePhysicsDetails::default()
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
                control_damping: 0.9,
                max_steer_degrees: 30.0,
                thrust_up: 0.95,
                thrust_down: 0.95,
                wheel_count: 4,
                driven_wheel: true,
                details: test_physics_details(),
            },
            route: Vec::new(),
            route_commands: Vec::new(),
            car_ai_raw_task_index: None,
            options: VehicleOptions::default(),
        }
    }

    fn heli_descriptor() -> VehicleDescriptor {
        let mut descriptor = descriptor(VehicleKind::Heli, 0.0);
        descriptor.physics.thrust_up = 0.027;
        descriptor.physics.thrust_down = 0.003;
        descriptor.physics.details.tuning.steering_damping = 0.4;
        descriptor.physics.details.tuning.control_damping_second = 0.4;
        descriptor.physics.details.tuning.control_damping_third = 0.4;
        descriptor.physics.details.aero = VehicleAero {
            vertical_scale: 50.0,
            lateral_scale: 50.0,
            yaw_scale: 50.0,
            max_speed_raw: 3000.0,
        };
        descriptor.physics.details.rotors = vec![VehicleRotorConfig {
            main_force: true,
            tail_force: false,
            blade_count: 1,
            tilt_limit: 0.0,
            blade_speed: 0.1,
            placement_index: None,
        }];

        descriptor
    }

    fn wheel(node_index: i32, x: f32, z: f32, side: i32) -> VehicleWheel {
        VehicleWheel {
            steering: true,
            driven: true,
            max_steer_degrees: 45.0,
            node_index,
            probe_range_metres: 0.3,
            support_stiffness: 0.6,
            local_position: Some(RenderPosition { x, y: 0.0, z }),
            primary_scale: 0.999,
            secondary_scale: 0.1,
            attachment_side: side,
        }
    }

    fn car_with_wheels() -> VehicleDescriptor {
        let mut descriptor = descriptor(VehicleKind::Car, 0.0);
        descriptor.physics.details.wheels = vec![
            wheel(0, 0.8, -2.0, 0),
            wheel(1, -0.8, -2.0, 1),
            wheel(2, 0.8, 2.0, 0),
            wheel(3, -0.8, 2.0, 1),
        ];
        descriptor.physics.wheel_count = 4;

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
            dispatch_count: 1,
            parameters,
            dispatches: Vec::new(),
        }
    }

    fn dispatch_control(dispatch_count: u64, parameters: Vec<f32>) -> VehicleControlInput {
        VehicleControlInput {
            raw_task_index: 1,
            running: true,
            dispatch_count,
            parameters,
            dispatches: Vec::new(),
        }
    }

    fn step_dispatches(
        runtime: &mut VehicleRuntime,
        parameters: &[f32],
        collision: &CollisionWorld,
        dispatches: usize,
    ) {
        for dispatch_count in 0..dispatches as u64 {
            runtime.step_tick(
                &[dispatch_control(dispatch_count, parameters.to_vec())],
                collision,
            );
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
            max: WorldVector::new(20.0, 0.25, 20.0),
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
    fn helicopter_main_rotor_and_gravity_move_body_vertically() {
        let mut runtime = runtime(heli_descriptor());
        runtime.vehicles[0].descriptor.original_thrust = 1.5;
        runtime.vehicles[0].raw = VehicleRawState::new(&runtime.vehicles[0].descriptor);

        let parameters = heli_parameters(1.5);

        step_dispatches(&mut runtime, &parameters, &CollisionWorld::default(), 16);

        let updates = runtime.sample_updates();

        assert!(updates[0].transform.translation.y > 0.0);
        assert!(updates[0].transform.translation.y.is_finite());
    }

    #[test]
    fn reset_dispatch_restores_spawn_pose_and_velocity() {
        let mut descriptor = car_with_wheels();
        descriptor.initial.translation.x = 5.0;
        descriptor.initial.rotation = SceneRotation::around_up(25.0);

        let mut runtime = runtime(descriptor);
        let floor = floor_world();
        let parameters = car_drive_parameters(0.5);

        step_dispatches(&mut runtime, &parameters, &floor, 20);

        let driven = runtime.vehicles[0].transform();

        assert_ne!(driven.translation.x, 5.0);
        assert_ne!(driven.translation.z, 0.0);

        runtime.step_tick(&[dispatch_control(0, parameters)], &floor);

        let reset = runtime.vehicles[0].transform();

        assert!((reset.translation.x - 5.0).abs() < 1.0e-4);
        assert!(reset.translation.z.abs() < 1.0e-4);
        assert_eq!(reset.rotation, SceneRotation::around_up(25.0));
    }

    #[test]
    fn rotor_attachment_spin_uses_loaded_config_and_throttle() {
        let mut descriptor = heli_descriptor();
        descriptor.original_thrust = 1.0;
        descriptor.physics.details.tuning.leading_tuning = 200.0;
        descriptor.physics.details.rotors = vec![VehicleRotorConfig {
            main_force: true,
            tail_force: false,
            blade_count: 2,
            tilt_limit: 5.0_f32.to_radians(),
            blade_speed: 0.1,
            placement_index: Some(7),
        }];

        let mut runtime = runtime(descriptor);
        let mut follower = plain_follower(7, RenderPosition::new(0.0, 2.0, 0.0));

        follower.rotor = Some(RotorBinding {
            vehicle_index: 0,
            rotor_index: 0,
        });
        runtime.followers.push(follower);

        let controls = controls(heli_parameters(1.0));

        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 4);

        let updates = runtime.sample_updates();
        let after = update_at(&updates, 7);
        let spin = runtime.vehicles[0].raw.rotor_spin(0);
        let update = updates
            .into_iter()
            .find(|update| update.placement_index == 7)
            .expect("rotor update");

        assert!(spin > 0.0);
        assert_eq!(update.replicas.len(), 1);
        assert_ne!(update.replicas[0].rotation, update.transform.rotation);
        assert_eq!(update.replicas[0].translation, update.transform.translation);
        assert!(after.translation.y > 0.0);
    }

    #[test]
    fn car_throttle_hold_and_brake_reduce_motion() {
        let mut runtime = runtime(car_with_wheels());
        let parameters = car_drive_parameters(0.5);
        let floor = floor_world();

        step_dispatches(&mut runtime, &parameters, &floor, 12);

        let after_drive = runtime.vehicles[0].transform();
        let driven_z = after_drive.translation.z;

        assert!(driven_z.abs() > 0.0001);
        assert_eq!(runtime.vehicles[0].motion.thrust_target, 0.5);

        let mut hold_parameters = parameters.clone();
        hold_parameters[1] = -1.0;
        runtime.step_tick(&[dispatch_control(12, hold_parameters)], &floor);
        assert_eq!(runtime.vehicles[0].motion.thrust_target, 0.5);

        let mut brake_parameters = parameters;
        brake_parameters[3] = 1.0;

        for dispatch_count in 13..80 {
            runtime.step_tick(
                &[dispatch_control(dispatch_count, brake_parameters.clone())],
                &floor,
            );
        }

        let after_brake = runtime.vehicles[0].transform().translation;

        assert!((after_brake.z - driven_z).abs() < 20.0);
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

    fn thrusting_heli() -> (VehicleRuntime, SceneTransform) {
        let mut descriptor = heli_descriptor();
        descriptor.original_thrust = 1.5;

        let runtime = runtime(descriptor);
        let initial = runtime.vehicles[0].transform();

        (runtime, initial)
    }

    fn dispatch_controls(dispatches: Vec<VehicleControlDispatch>) -> Vec<VehicleControlInput> {
        let parameters = dispatches
            .last()
            .map_or_else(Vec::new, |dispatch| dispatch.parameters.clone());
        let dispatch_count = dispatches
            .last()
            .map_or(0, |dispatch| dispatch.dispatch_count);

        vec![VehicleControlInput {
            raw_task_index: 1,
            running: true,
            dispatch_count,
            parameters,
            dispatches,
        }]
    }

    #[test]
    fn frame_step_consumes_all_tick_dispatches_on_the_shared_clock() {
        let (mut runtime, initial) = thrusting_heli();
        let drive_parameters = heli_parameters(1.5);
        let controls = dispatch_controls(vec![
            VehicleControlDispatch {
                dispatch_count: 0,
                parameters: vec![-1.0; 32],
            },
            VehicleControlDispatch {
                dispatch_count: 1,
                parameters: drive_parameters,
            },
        ]);

        runtime.step(2.0 / 30.0, &controls, &CollisionWorld::default());

        assert!(runtime.interpolation_alpha() < 1.0e-4);

        let current = runtime.sample_updates_interpolated(1.0)[0]
            .transform
            .translation;

        assert_ne!(current, initial.translation);
        assert_eq!(
            runtime.sample_updates_interpolated(0.0)[0]
                .transform
                .translation,
            initial.translation
        );
    }

    #[test]
    fn restart_restores_authored_pose_and_resets_the_clock() {
        let (mut runtime, initial) = thrusting_heli();
        let controls = dispatch_controls(vec![VehicleControlDispatch {
            dispatch_count: 1,
            parameters: heli_parameters(1.5),
        }]);

        runtime.step(1.0 / 30.0, &controls, &CollisionWorld::default());

        assert_ne!(runtime.vehicles[0].transform(), initial);

        runtime.step(1.0 / 60.0, &controls, &CollisionWorld::default());
        assert!(runtime.interpolation_alpha() > 0.0);

        runtime.restart();

        assert_eq!(runtime.vehicles[0].transform(), initial);
        assert!(runtime.interpolation_alpha() < 1.0e-6);
    }

    #[test]
    fn fixed_tick_interpolation_blends_vehicle_pose() {
        let mut descriptor = heli_descriptor();
        descriptor.original_thrust = 1.5;

        let mut runtime = runtime(descriptor);
        let controls = controls(heli_parameters(1.5));

        step_ticks(&mut runtime, &controls, &CollisionWorld::default(), 4);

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
    fn car_wheels_need_contact_to_transfer_drive() {
        let mut supported = runtime(car_with_wheels());
        let parameters = car_drive_parameters(0.5);
        let floor = floor_world();

        step_dispatches(&mut supported, &parameters, &floor, 12);

        let supported_position = supported.vehicles[0].transform().translation;

        let mut unsupported = runtime(car_with_wheels());
        let far_floor = CollisionWorld::from_boxes(&[CollisionBox {
            min: WorldVector::new(-20.0, -20.0, -20.0),
            max: WorldVector::new(20.0, -10.0, 20.0),
        }]);

        step_dispatches(&mut unsupported, &parameters, &far_floor, 12);

        let unsupported_position = unsupported.vehicles[0].transform().translation;

        assert!(supported_position.z.abs() > 0.0001);
        assert!(unsupported_position.z.abs() < 0.0001);
        assert!(unsupported_position.y < supported_position.y);
    }

    #[test]
    fn car_body_stops_against_loaded_collision_wall() {
        let mut descriptor = car_with_wheels();
        descriptor.options.collision_detection = true;

        let mut runtime = runtime(descriptor);
        let parameters = car_drive_parameters(0.5);
        let collision = walled_floor_world();

        assert!(
            collision
                .segment_hit(
                    WorldVector::new(0.0, 0.0, 0.0),
                    WorldVector::new(0.0, 0.0, -4.0)
                )
                .is_some()
        );

        step_dispatches(&mut runtime, &parameters, &collision, 160);

        let state = &runtime.vehicles[0];
        assert!(state.motion.position.z > -3.2);
    }

    #[test]
    fn heli_controls_drive_lift_lateral_yaw_and_banking() {
        let mut descriptor = heli_descriptor();
        descriptor.original_thrust = 1.5;

        let mut runtime = runtime(descriptor);
        let mut parameters = heli_parameters(1.5);

        parameters[0] = -1.0;
        parameters[1] = 1.0;
        parameters[2] = 1.0;

        step_dispatches(&mut runtime, &parameters, &CollisionWorld::default(), 24);

        let state = &runtime.vehicles[0];
        assert!(state.motion.position.y > 0.0);
        assert!(state.motion.position.x > 0.0);
        assert!(state.motion.rotation.y.abs() > 0.0 || state.motion.rotation.z.abs() > 0.0);
    }

    #[test]
    fn plane_sentinel_toggles_and_catapult_are_applied() {
        let mut descriptor = descriptor(VehicleKind::Plane, 0.0);
        descriptor.original_thrust = 1.0;
        descriptor.physics.details.tuning.leading_tuning = 700.0;
        descriptor.physics.thrust_up = 0.054;
        descriptor.physics.thrust_down = 0.006;
        descriptor.physics.details.tuning.steering_damping = 0.9;
        descriptor.physics.details.tuning.control_damping_second = 0.9;
        descriptor.physics.details.tuning.control_damping_third = 0.9;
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

        step_dispatches(&mut runtime, &parameters, &CollisionWorld::default(), 2);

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

        runtime.step_tick(
            &[dispatch_control(2, parameters)],
            &CollisionWorld::default(),
        );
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

        runtime.vehicles[0].play_sound_enabled = false;
        assert!(!runtime.sound_states()[0].active);
        runtime.vehicles[0].play_sound_enabled = true;
        assert!(runtime.sound_states()[0].active);

        runtime.detonate(1);
        assert!(!runtime.sound_states()[0].active);
    }

    fn follower_transform(x: f32, y: f32, z: f32) -> SceneTransform {
        SceneTransform {
            translation: RenderPosition { x, y, z },
            rotation: SceneRotation::identity(),
        }
    }

    fn rotated_follower_transform(x: f32, y: f32, z: f32, degrees: f32) -> SceneTransform {
        SceneTransform {
            translation: RenderPosition { x, y, z },
            rotation: SceneRotation::around_up(degrees),
        }
    }

    fn step_and_sample_followers(
        vehicle_runtime: &mut VehicleRuntime,
    ) -> Vec<DynamicPlacementUpdate> {
        let controls = controls(heli_parameters(0.5));

        step_ticks(vehicle_runtime, &controls, &CollisionWorld::default(), 6);

        vehicle_runtime.sample_updates()
    }

    fn runtime_parent_dynamics() -> (SceneDynamics, SceneTransform) {
        let parent_initial = follower_transform(3.0, 1.0, -2.0);
        let child_initial = follower_transform(5.0, 4.0, -6.0);

        (
            runtime_parent_dynamics_with(parent_initial, child_initial),
            parent_initial,
        )
    }

    fn runtime_parent_dynamics_with(
        parent_initial: SceneTransform,
        child_initial: SceneTransform,
    ) -> SceneDynamics {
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
                runtime_parent: Some(0),
                runtime_parent_lag: false,
            },
        };

        SceneDynamics {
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
        }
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

        let updates = step_and_sample_followers(&mut vehicle_runtime);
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
    fn runtime_parent_character_preserves_authored_local_rotation() {
        let parent_initial = rotated_follower_transform(3.0, 1.0, -2.0, 30.0);
        let child_initial = rotated_follower_transform(5.0, 4.0, -6.0, -15.0);
        let dynamics = runtime_parent_dynamics_with(parent_initial, child_initial);
        let mut vehicle_runtime = dynamics.vehicle_runtime();
        let start = update_at(&vehicle_runtime.sample_updates(), 7);
        let inverse_parent = SceneRotation {
            x: -parent_initial.rotation.x,
            y: -parent_initial.rotation.y,
            z: -parent_initial.rotation.z,
            w: parent_initial.rotation.w,
        };
        let local_rotation = inverse_parent.combined(child_initial.rotation);
        let local_translation = inverse_parent.rotate_position(RenderPosition {
            x: 2.0,
            y: 3.0,
            z: -4.0,
        });
        let expected_start = parent_initial.compose(local_translation, local_rotation);

        assert_eq!(start.translation, expected_start.translation);
        assert_eq!(start.rotation, child_initial.rotation);

        let updates = step_and_sample_followers(&mut vehicle_runtime);
        let parent = update_at(&updates, 0);
        let follower = update_at(&updates, 7);
        let expected = parent.compose(local_translation, local_rotation);
        let rotation_dot = follower.rotation.x * expected.rotation.x
            + follower.rotation.y * expected.rotation.y
            + follower.rotation.z * expected.rotation.z
            + follower.rotation.w * expected.rotation.w;

        assert!((follower.translation.x - expected.translation.x).abs() < 1.0e-5);
        assert!((follower.translation.y - expected.translation.y).abs() < 1.0e-5);
        assert!((follower.translation.z - expected.translation.z).abs() < 1.0e-5);
        assert!(rotation_dot.abs() > 0.99999);
    }

    fn door_follower(config: crate::dynamics::VehicleDoorConfig) -> AttachmentFollower {
        let mut follower = surface_follower(7);

        follower.door = Some(DoorState::new(config));

        follower
    }

    fn set_door_open(runtime: &mut VehicleRuntime, open: bool) {
        runtime.followers[0]
            .door
            .as_mut()
            .expect("door")
            .set_open(open);
    }

    #[test]
    fn vehicle_car_door_follows_loaded_axis_speed_and_open_angle() {
        use igix_mission::MagicObjectParameters;

        let car = MagicObjectParameters::CarDoor {
            axis: 0,
            speed: 30.0,
            open_angle_degrees: -90.0,
        };
        let config = crate::dynamics::VehicleDoorConfig::from_magic(&car).expect("car door");
        let mut runtime = runtime(car_with_wheels());

        runtime.followers.push(door_follower(config));

        let closed = update_at(&runtime.sample_updates(), 7);
        let state = runtime.door_states().remove(0);

        assert_eq!(state.kind, crate::dynamics::VehicleDoorKind::Car);
        assert_eq!(state.axis, 0);
        assert!(!state.open);
        assert!((state.speed_per_tick - 30.0_f32.to_radians() / 30.0).abs() < 1.0e-6);
        assert!((state.target + std::f32::consts::FRAC_PI_2).abs() < 1.0e-6);

        set_door_open(&mut runtime, true);
        step_ticks(&mut runtime, &[], &CollisionWorld::default(), 30);

        let halfway = update_at(&runtime.sample_updates(), 7);

        assert!(halfway.rotation.x.abs() > 0.1);
        assert!((runtime.door_states()[0].current + std::f32::consts::FRAC_PI_6).abs() < 1.0e-5);

        step_ticks(&mut runtime, &[], &CollisionWorld::default(), 70);

        let open = update_at(&runtime.sample_updates(), 7);

        assert!((open.rotation.x - (-std::f32::consts::FRAC_PI_4).sin()).abs() < 1.0e-3);
        assert!((runtime.door_states()[0].current + std::f32::consts::FRAC_PI_2).abs() < 1.0e-6);
        assert_eq!(closed.translation, open.translation);
    }

    #[test]
    fn vehicle_heli_door_slides_loaded_axis_distance_and_closes() {
        use igix_mission::MagicObjectParameters;

        let heli = MagicObjectParameters::HeliDoor {
            mode: 1,
            speed: 0.6,
            distance_metres: 2.65,
        };
        let config = crate::dynamics::VehicleDoorConfig::from_magic(&heli).expect("heli door");
        let mut runtime = runtime(heli_descriptor());

        runtime.followers.push(door_follower(config));
        set_door_open(&mut runtime, true);
        step_ticks(&mut runtime, &[], &CollisionWorld::default(), 50);

        let state = runtime.door_states().remove(0);

        assert_eq!(state.kind, crate::dynamics::VehicleDoorKind::Heli);
        assert_eq!(state.axis, 1);
        assert!(state.open);
        assert!((state.current - 1.0).abs() < 1.0e-5);
        assert!((state.speed_per_tick - 0.02).abs() < 1.0e-6);

        let updates = runtime.sample_updates();
        let parent = update_at(&updates, 0);
        let door = update_at(&updates, 7);
        let base = parent.compose(
            RenderPosition::new(0.0, 1.0, 0.0),
            SceneRotation::identity(),
        );
        let offset = parent
            .rotation
            .rotate_position(RenderPosition::new(0.0, 0.0, -1.0));

        assert!((door.translation.x - (base.translation.x + offset.x)).abs() < 1.0e-5);
        assert!((door.translation.z - (base.translation.z + offset.z)).abs() < 1.0e-5);

        set_door_open(&mut runtime, false);
        step_ticks(&mut runtime, &[], &CollisionWorld::default(), 60);

        assert!(runtime.door_states()[0].current.abs() < 1.0e-5);
    }

    fn plain_follower(
        placement_index: usize,
        local_translation: RenderPosition,
    ) -> AttachmentFollower {
        AttachmentFollower {
            parent_index: 0,
            placement_index,
            local_translation,
            local_rotation: SceneRotation::identity(),
            rotor: None,
            wheel: None,
            door: None,
            rudder: None,
            gear: None,
            cockpit: None,
            hatch: None,
            lag_parent_tick: false,
        }
    }

    fn surface_follower(placement_index: usize) -> AttachmentFollower {
        plain_follower(placement_index, RenderPosition::new(0.0, 1.0, 0.0))
    }

    fn rudder_follower(
        placement_index: usize,
        config: crate::dynamics::VehicleRudderConfig,
    ) -> AttachmentFollower {
        let mut follower = surface_follower(placement_index);

        follower.rudder = Some(config);

        follower
    }

    fn plane_rudder_runtime() -> VehicleRuntime {
        let mut descriptor = descriptor(VehicleKind::Plane, 0.0);

        descriptor.original_thrust = 1.0;
        descriptor.physics.details.aero.vertical_scale = 1.7;
        descriptor.physics.details.tuning.steering_damping = 0.9;
        descriptor.physics.details.tuning.control_damping_second = 0.9;
        descriptor.physics.details.tuning.control_damping_third = 0.9;

        runtime(descriptor)
    }

    fn rudder_config(channel: igix_mission::RudderChannel) -> crate::dynamics::VehicleRudderConfig {
        let magic = igix_mission::MagicObjectParameters::Rudder {
            channel,
            angle_degrees: 10.0,
        };

        crate::dynamics::VehicleRudderConfig::from_magic(&magic).expect("rudder config")
    }

    #[test]
    fn vehicle_rudder_follows_loaded_channel_and_plane_controls() {
        use igix_mission::RudderChannel;

        let aileron = rudder_config(RudderChannel::Aileron);
        let gamma = rudder_config(RudderChannel::Gamma);
        let mut runtime = plane_rudder_runtime();

        runtime.followers.push(rudder_follower(7, aileron));
        runtime.followers.push(rudder_follower(8, gamma));

        let mut parameters = vec![-1.0; 32];

        parameters[0] = 1.0;
        parameters[1] = 0.0;
        parameters[2] = 0.5;
        parameters[3] = 1.0;
        step_dispatches(&mut runtime, &parameters, &CollisionWorld::default(), 4);

        let states = runtime.rudder_states();
        let aileron = states
            .iter()
            .find(|state| state.placement_index == 7)
            .expect("aileron");
        let gamma = states
            .iter()
            .find(|state| state.placement_index == 8)
            .expect("gamma");

        assert_eq!(aileron.channel, "RUDDER_AILERON");
        assert_eq!(aileron.angle_degrees, 10.0);
        assert!(aileron.deflection_radians < 0.0);
        assert!((aileron.deflection_radians - gamma.deflection_radians * 2.0).abs() < 1.0e-6);

        assert_surface_rotated(&runtime, 7);
    }

    fn step_plane_component_controls(
        runtime: &mut VehicleRuntime,
        ticks: usize,
        toggle_canopy: bool,
        toggle_gear: bool,
    ) {
        for tick in 1..=ticks {
            let mut parameters = vec![-1.0; 32];

            parameters[0] = 0.0;
            parameters[1] = 0.0;
            parameters[2] = 0.0;
            parameters[3] = 1.0;
            parameters[5] = if toggle_canopy && tick == 1 {
                1.0
            } else {
                -1.0
            };
            parameters[6] = if toggle_gear && tick == 1 { 1.0 } else { -1.0 };

            let control = VehicleControlInput {
                raw_task_index: 1,
                running: true,
                dispatch_count: tick as u64,
                parameters,
                dispatches: Vec::new(),
            };

            runtime.step_tick(&[control], &CollisionWorld::default());
        }
    }

    fn cockpit_follower(
        placement_index: usize,
        config: crate::dynamics::VehicleCockpitConfig,
    ) -> AttachmentFollower {
        let mut follower = surface_follower(placement_index);

        follower.cockpit = Some(CockpitState::new(config, false));

        follower
    }

    fn hatch_follower(
        placement_index: usize,
        config: crate::dynamics::VehicleHatchConfig,
    ) -> AttachmentFollower {
        let mut follower = surface_follower(placement_index);

        follower.hatch = Some(HatchState::new(config, true));

        follower
    }

    fn gear_follower(
        placement_index: usize,
        config: crate::dynamics::VehicleGearConfig,
    ) -> AttachmentFollower {
        let mut follower = surface_follower(placement_index);

        follower.gear = Some(GearState::new(config, true));

        follower
    }

    fn assert_surface_rotated(runtime: &VehicleRuntime, placement_index: usize) {
        let updates = runtime.sample_updates();
        let parent = update_at(&updates, 0);
        let surface = update_at(&updates, placement_index);
        let base = parent.compose(
            RenderPosition::new(0.0, 1.0, 0.0),
            SceneRotation::identity(),
        );

        assert_ne!(surface.rotation, base.rotation);
        assert_eq!(surface.translation, base.translation);
    }

    fn gear_config() -> crate::dynamics::VehicleGearConfig {
        let magic = igix_mission::MagicObjectParameters::Gear {
            angle_degrees: 90.0,
            mode: 0,
            smoothing: 0.98,
            threshold_a: 0.1,
            threshold_b: 0.5,
        };

        crate::dynamics::VehicleGearConfig::from_magic(&magic).expect("gear config")
    }

    #[test]
    fn vehicle_gear_follows_loaded_angle_and_plane_gear_toggle() {
        let config = gear_config();
        let mut descriptor = descriptor(VehicleKind::Plane, 0.0);

        descriptor.original_thrust = 1.0;
        descriptor.options.gear = true;

        let mut runtime = runtime(descriptor);

        runtime.followers.push(gear_follower(7, config));

        let initial = runtime.gear_states().remove(0);

        assert_eq!(initial.angle_degrees, 90.0);
        assert_eq!(initial.mode, 0);
        assert_eq!(initial.current_radians, 0.0);

        step_plane_component_controls(&mut runtime, 30, false, true);

        let state = runtime.gear_states().remove(0);

        assert!(state.current_radians > 0.5);
        assert_eq!(state.gear_phase, 0xff);
        assert_surface_rotated(&runtime, 7);
    }

    #[test]
    fn vehicle_cockpit_and_hatch_follow_loaded_angles_and_plane_latches() {
        let cockpit_magic = igix_mission::MagicObjectParameters::CockpitShield {
            angle_degrees: 60.0,
        };
        let hatch_magic = igix_mission::MagicObjectParameters::Hatch {
            angle_degrees: 90.0,
        };
        let cockpit =
            crate::dynamics::VehicleCockpitConfig::from_magic(&cockpit_magic).expect("cockpit");
        let hatch = crate::dynamics::VehicleHatchConfig::from_magic(&hatch_magic).expect("hatch");
        let mut descriptor = descriptor(VehicleKind::Plane, 0.0);

        descriptor.original_thrust = 1.0;
        descriptor.options.gear = true;
        descriptor.options.canopy = false;

        let mut runtime = runtime(descriptor);

        runtime.followers.push(cockpit_follower(7, cockpit));
        runtime.followers.push(hatch_follower(8, hatch));
        runtime.followers.push(gear_follower(9, gear_config()));

        step_plane_component_controls(&mut runtime, 20, true, false);

        let cockpit = runtime.cockpit_states().remove(0);
        let hatch = runtime.hatch_states().remove(0);

        assert_eq!(cockpit.angle_degrees, 60.0);
        assert!(cockpit.canopy_open);
        assert!(cockpit.current_radians > 0.2);
        assert_eq!(hatch.current_radians, 0.0);
        assert_surface_rotated(&runtime, 7);

        step_plane_component_controls(&mut runtime, 900, true, true);

        let cockpit = runtime.cockpit_states().remove(0);
        let hatch = runtime.hatch_states().remove(0);

        assert_eq!(hatch.hatch_phase, 0);
        assert!(hatch.current_radians > 1.0);
        assert!(!cockpit.canopy_open);
        assert!(cockpit.current_radians < 1.0e-3);
        assert_surface_rotated(&runtime, 8);
    }

    #[test]
    fn attachment_followers_compose_onto_interpolated_vehicle_pose() {
        let mut vehicle_descriptor = heli_descriptor();
        vehicle_descriptor.original_thrust = 0.5;

        let mut vehicle_runtime = runtime(vehicle_descriptor);

        vehicle_runtime
            .followers
            .push(plain_follower(7, RenderPosition::new(0.0, 2.0, -4.0)));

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
            RenderPosition::new(0.0, 2.0, -4.0),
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
        let header = decode_header(&payload).expect("header");

        assert_eq!(header.force_sources.len(), 1);
        assert_eq!(header.force_sources[0].magnitude, 2.0);
        assert_eq!(header.force_sources[0].position.y, 2.0 * 4096.0);
        assert_eq!(header.force_sources[0].direction.y, 1.0);

        let car = decode_car_physics(&payload, 3000.0, &header).expect("car");

        assert_eq!(car.wheel_count, 1);
        assert_eq!(car.thrust_up, 0.95);
        assert_eq!(car.thrust_down, 0.95);
        assert_eq!(car.details.wheels[0].node_index, 2);
        assert!((car.details.car.suspension_offset_metres - 0.2).abs() < 1.0e-6);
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
        let header = decode_header(&payload).expect("header");
        let heli = decode_air_physics(&payload, 3000.0, VehicleKind::Heli, &header).expect("heli");

        assert_eq!(heli.mass, 3000.0);
        assert_eq!(heli.details.aero.vertical_scale, 50.0);
        assert_eq!(heli.details.aero.yaw_scale, 50.0);
        assert_eq!(heli.details.aero.max_speed_raw, 3000.0);
        assert_eq!(heli.thrust_up, 0.027);
        assert_eq!(heli.thrust_down, 0.003);
        assert_eq!(heli.details.child_indices, vec![0]);
    }

    /// Builds one synthetic rotor physics definition around raw payload values.
    fn rotor_definition(payload: Vec<DataValue>) -> PhysicsObjectDefinition {
        PhysicsObjectDefinition {
            task_type: DataValue::Symbol {
                name: "TASKTYPE_ROTOR".to_owned(),
            },
            spec: igix_gameplay::definitions::PhysicsObjectSpec {
                variant: 0,
                primary_tuning: 1.0,
                secondary_tuning: 1.0,
                tertiary_tuning: 1.0,
                quaternary_tuning: 1.0,
                name: "Rotor".to_owned(),
                description: "Rotor".to_owned(),
                model: "711_01_1".to_owned(),
                bones: Vec::new(),
                penultimate_tuning: 0.0,
                final_tuning: 0.0,
                payload,
            },
        }
    }

    /// Builds one synthetic wheel physics definition around raw payload values.
    fn wheel_definition(payload: Vec<DataValue>) -> PhysicsObjectDefinition {
        let mut definition = rotor_definition(payload);
        definition.task_type = DataValue::Symbol {
            name: "TASKTYPE_WHEEL".to_owned(),
        };
        definition.spec.model = "601_04_1".to_owned();

        definition
    }

    #[test]
    fn decode_wheel_physics_config_consumes_payload_and_fails_closed() {
        let definition = wheel_definition(vec![text("601_04_1"), float(0.45), float(0.35)]);
        let wheel = decode_wheel_physics_config(&definition).expect("valid wheel");

        assert_eq!(wheel.spin_radius_metres, 0.45);
        assert_eq!(wheel.ground_height_extent_metres, 0.35);
        assert_eq!(wheel.placement_index, None);

        let truncated = wheel_definition(vec![text("601_04_1")]);
        let error = decode_wheel_physics_config(&truncated).expect_err("truncated wheel payload");

        assert!(error.contains("expected 3"), "{error}");

        let non_positive = wheel_definition(vec![text("601_04_1"), float(0.0), float(0.35)]);
        let error = decode_wheel_physics_config(&non_positive)
            .expect_err("non-positive wheel radius must fail");

        assert!(error.contains("positive radius"), "{error}");

        let empty_name = wheel_definition(vec![text(""), float(0.45), float(0.35)]);
        let error =
            decode_wheel_physics_config(&empty_name).expect_err("empty wheel name must fail");

        assert!(error.contains("empty name block"), "{error}");
    }

    #[test]
    fn wheel_attachment_uses_loaded_radius_and_ground_extent() {
        let mut descriptor = car_with_wheels();
        descriptor.physics.details.wheel_physics = vec![VehicleWheelPhysicsConfig {
            spin_radius_metres: 0.45,
            ground_height_extent_metres: 0.25,
            placement_index: Some(7),
        }];

        let mut car_runtime = runtime(descriptor);
        let mut follower = plain_follower(7, RenderPosition::new(0.0, 1.0, 0.0));

        follower.wheel = Some(WheelBinding {
            vehicle_index: 0,
            wheel_index: 0,
        });
        car_runtime.followers.push(follower);

        let parameters = car_drive_parameters(0.5);

        step_dispatches(&mut car_runtime, &parameters, &floor_world(), 4);

        let height = car_runtime.vehicles[0].raw.wheel_height_offset_at(0);
        let rotation = car_runtime.vehicles[0].raw.wheel_local_rotation(0);
        let updates = car_runtime.sample_updates();
        let update = updates
            .into_iter()
            .find(|update| update.placement_index == 7)
            .expect("wheel update");

        assert!(height > 0.0 && height <= 0.25);
        assert_ne!(rotation, SceneRotation::identity());
        assert_ne!(update.transform.rotation, SceneRotation::identity());

        let mut smaller_descriptor = car_with_wheels();
        smaller_descriptor.physics.details.wheel_physics = vec![VehicleWheelPhysicsConfig {
            spin_radius_metres: 0.9,
            ground_height_extent_metres: 0.25,
            placement_index: Some(7),
        }];

        let mut bigger = runtime(smaller_descriptor);

        step_dispatches(&mut bigger, &parameters, &floor_world(), 4);

        assert_ne!(bigger.vehicles[0].raw.wheel_local_rotation(0), rotation);
    }

    #[test]
    fn decode_rotor_config_consumes_loaded_fields_and_fails_closed() {
        let definition = rotor_definition(vec![
            int(1),
            int(0),
            int(2),
            float(10.0),
            float(0.25),
            text("rotor_model"),
        ]);
        let rotor = decode_rotor_config(&definition).expect("valid rotor");

        assert!(rotor.main_force);
        assert!(!rotor.tail_force);
        assert_eq!(rotor.blade_count, 2);
        assert!((rotor.tilt_limit - 10.0_f32.to_radians()).abs() < 1.0e-6);
        assert_eq!(rotor.blade_speed, 0.25);
        assert_eq!(rotor.placement_index, None);

        let truncated = rotor_definition(vec![int(1), int(0)]);
        let error = decode_rotor_config(&truncated).expect_err("truncated rotor payload");

        assert!(error.contains("expected 6"), "{error}");

        let mut invalid = definition.spec.payload;
        invalid[3] = float(f32::NAN);

        let error = decode_rotor_config(&rotor_definition(invalid)).expect_err("invalid tilt");

        assert!(error.contains("rotor tilt limit"), "{error}");
    }

    #[test]
    fn vehicle_type_payloads_fail_closed_on_malformed_fields() {
        let payload = car_physics_payload();
        let header = decode_header(&payload).expect("header");
        let mut truncated = payload.clone();
        truncated.truncate(24);

        let error = decode_car_physics(&truncated, 3000.0, &header)
            .expect_err("truncated car wheels must fail closed");

        assert!(error.contains("car wheel"), "{error}");

        let mut invalid_bones = payload.clone();
        invalid_bones[32] = int(11);

        let error = decode_car_physics(&invalid_bones, 3000.0, &header)
            .expect_err("excess car explosion bones must fail closed");

        assert!(error.contains("explosion bone count"), "{error}");

        let error = decode_heli_arrays(&[int(1), int(0)], 0)
            .expect_err("truncated heli arrays must fail closed");

        assert!(error.contains("heli explosion bone count"), "{error}");

        let mut extra = vec![float(1.0); 14];
        extra[10] = int(0);
        extra.push(float(1.0));

        let header = decode_header(&extra).expect("plane header");

        let error = decode_air_physics(&extra, 3000.0, VehicleKind::Plane, &header)
            .expect_err("unexpected plane payload values must fail closed");

        assert!(error.contains("plane physics payload"), "{error}");
    }

    #[test]
    fn vehicle_physics_payload_validation_fails_closed_on_malformed_data() {
        let truncated = vec![float(0.0); 13];

        let error = validate_vehicle_payload(&truncated)
            .expect_err("truncated physics payload must fail closed");

        assert!(error.contains("truncated"));

        let mut payload = vec![float(1.0); 14];

        payload[10] = int(0);
        payload[9] = float(f32::NAN);

        let error = validate_vehicle_payload(&payload)
            .expect_err("non-finite physics header must fail closed");

        assert!(error.contains("header"));

        payload[9] = float(0.0);
        payload[10] = int(MAX_FORCE_SOURCES as i32 + 1);

        let error =
            validate_vehicle_payload(&payload).expect_err("excess force sources must fail closed");

        assert!(error.contains("force-source count"));

        assert!(validate_positive(0.0, "primary tuning").is_err());
        assert!(validate_positive(f32::NAN, "primary tuning").is_err());
        assert_eq!(validate_positive(3.0, "primary tuning"), Ok(3.0));
    }

    fn vehicle_record(model: &str) -> igix_mission::StaticModelRecord {
        let header = igix_mission::TaskHeader {
            raw_task_index: 4,
            task_id: 9,
            script_name: "car".to_owned(),
        };
        let position = igix_mission::ObjectPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let orientation = igix_mission::OrientationAngles::zero();
        let speed = igix_mission::MotionAxes {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let motion = igix_mission::VehicleMotion {
            original_thrust: 0.0,
            speed,
            options: VehicleOptions::default(),
        };

        igix_mission::StaticModelRecord {
            header,
            kind: StaticModelKind::Car,
            position,
            orientation,
            model: model.to_owned(),
            variant_models: Vec::new(),
            rig: None,
            motion: StaticModelMotion::Vehicle { motion },
        }
    }

    #[test]
    fn vehicle_without_loaded_physics_definition_fails_closed() {
        let record = vehicle_record("buggy");
        let error = decode_record_physics(&record, VehicleKind::Car, 0, &[], &[], None)
            .expect_err("missing physics definition must fail closed");

        assert_eq!(error.kind(), WorldErrorKind::InvalidScene);
        assert_eq!(error.input(), "buggy");
        assert!(error.reason().contains("no physics object definition"));
    }

    #[test]
    fn vehicle_option_gates_and_viewcone_detection_follow_authored_values() {
        let mut descriptor = descriptor(VehicleKind::Car, 0.0);
        descriptor.options.open_door = "1".to_owned();
        descriptor.options.can_fire = "1".to_owned();
        descriptor.options.viewcone_alpha_degrees = 90.0;
        descriptor.options.viewcone_gamma_degrees = 60.0;
        descriptor.options.viewcone_length_metres = 20.0;

        let mut runtime = runtime(descriptor);
        runtime.vehicles[0].open_door = true;
        runtime.vehicles[0].can_fire = true;

        let options = runtime.option_states();

        assert_eq!(options.len(), 1);
        assert!(options[0].open_door);
        assert!(options[0].can_fire);
        assert_eq!(options[0].viewcone_alpha_degrees, 90.0);
        assert_eq!(options[0].viewcone_gamma_degrees, 60.0);
        assert_eq!(options[0].viewcone_length_metres, 20.0);
        assert!(runtime.vehicle_detection_contains(
            1,
            RenderPosition {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            }
        ));
        assert!(!runtime.vehicle_detection_contains(
            1,
            RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            }
        ));
        runtime.vehicles[0].can_fire = false;
        assert!(!runtime.vehicle_detection_contains(
            1,
            RenderPosition {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            }
        ));
    }
}
