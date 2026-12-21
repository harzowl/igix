//! Additional directly placed static model task families.

use igix_mission_derive::TaskExtractor;

use super::motion::StaticModelMotion;
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

/// Additional static model task families placed from direct mission records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaticModelKind {
    /// `Generator` task family.
    Generator,

    /// `AlarmControl` task family.
    AlarmControl,

    /// `AlarmLight` task family.
    AlarmLight,

    /// `Cabinet` task family.
    Cabinet,

    /// `Elevator` task family.
    Elevator,

    /// `GenericPickup` task family.
    GenericPickup,

    /// `GenericTBA` task family.
    GenericTba,

    /// `PlaceExplosiveTBA` task family.
    PlaceExplosiveTba,

    /// `Radio` task family.
    Radio,

    /// `RotatingObject` task family.
    RotatingObject,

    /// `SCameraControl` task family.
    CameraControl,

    /// `Siren` task family.
    Siren,

    /// `StationaryGun` task family.
    StationaryGun,

    /// `AIStationaryGunHolder` task family.
    AiStationaryGunHolder,

    /// `HumanSoldier` task family.
    HumanSoldier,

    /// `HumanSoldierFemale` task family.
    HumanSoldierFemale,

    /// `HumanSoldierRPG` task family.
    HumanSoldierRpg,

    /// `Car` task family.
    Car,

    /// `Heli` task family.
    Heli,

    /// `Plane` task family.
    Plane,
}

/// Typed `Train` task projection resolved onto a railroad spline at world assembly.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored scalar distance along the railroad spline.
    pub track_position: f32,

    /// Initial throttle fraction for train travel.
    pub original_thrust: f32,

    /// Script task id of the `SplineObj` railroad.
    pub railroad_task_id: i32,

    /// Model stem for the locomotive or carriage.
    pub model: String,

    /// Throttle increment applied each game tick.
    pub thrust_step: f32,

    /// Maximum track speed in task speed units.
    pub max_speed: f32,

    /// Whether the car travels backwards along the rail.
    pub flip_direction: bool,

    /// Lateral displacement from the rail in metres.
    pub displacement_x: f32,

    /// Vertical displacement from the rail in metres.
    pub displacement_y: f32,
}

/// Skeleton and initial clip selected by one character task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterRig {
    /// Script skeleton identifier used to choose a skinned-model animation set.
    pub skeleton_id: i32,

    /// Initial stand clip identifier within that animation set.
    pub stand_animation: i32,

    /// Script team identifier assigned to the character.
    pub team: i32,
}

/// Typed static model placement from one additional task family.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticModelRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Source task family.
    pub kind: StaticModelKind,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Initial static model stem.
    pub model: String,

    /// Character skeleton and stand clip, present only for human character tasks.
    pub rig: Option<CharacterRig>,

    /// Runtime motion metadata for vehicles, rotating objects and turrets.
    pub motion: StaticModelMotion,
}

/// Builds one static model record from already decoded task fields.
pub(super) fn static_model_record(
    header: TaskHeader,
    kind: StaticModelKind,
    position: ObjectPosition,
    orientation: OrientationAngles,
    model: String,
    rig: Option<CharacterRig>,
    motion: StaticModelMotion,
) -> StaticModelRecord {
    StaticModelRecord {
        header,
        kind,
        position,
        orientation,
        model,
        rig,
        motion,
    }
}

/// Shared Position/Orientation/Model/Destroyed-model layout.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [
        Generator,
        AlarmControl,
        GenericTba,
        PlaceExplosiveTba,
        Radio,
        SecurityCameraControl,
        Siren
    ],
    store = static_models,
    convert = convert_model_pair
)]
struct StaticModelPairTask {
    /// Raw task metadata for `StaticModelPairTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `StaticModelPairTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `StaticModelPairTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Initial model stem for `StaticModelPairTask`.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Destroyed model stem for `StaticModelPairTask`.
    #[task(field = "Destroyed model", ty = String16)]
    _destroyed_model: String,
}

/// Converts one model-pair task into its shared placement record.
fn convert_model_pair(task_type: TaskType, task: StaticModelPairTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::Generator => StaticModelKind::Generator,
        TaskType::AlarmControl => StaticModelKind::AlarmControl,
        TaskType::GenericTba => StaticModelKind::GenericTba,
        TaskType::PlaceExplosiveTba => StaticModelKind::PlaceExplosiveTba,
        TaskType::Radio => StaticModelKind::Radio,
        TaskType::SecurityCameraControl => StaticModelKind::CameraControl,
        TaskType::Siren => StaticModelKind::Siren,
        _ => StaticModelKind::GenericTba,
    };

    static_model_record(
        task.header,
        kind,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::None,
    )
}

/// Position/Orientation/Model layout shared by simple static placements.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Elevator, GenericPickup], store = static_models, convert = convert_simple)]
struct SimpleStaticModelTask {
    /// Raw task metadata for `SimpleStaticModelTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `SimpleStaticModelTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `SimpleStaticModelTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Model stem for `SimpleStaticModelTask`.
    #[task(field = "Model", ty = String16)]
    model: String,
}

/// Converts one simple static model task into its placement record.
fn convert_simple(task_type: TaskType, task: SimpleStaticModelTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::Elevator => StaticModelKind::Elevator,
        _ => StaticModelKind::GenericPickup,
    };

    static_model_record(
        task.header,
        kind,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::None,
    )
}

/// Character placement layout shared by soldier task families.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [HumanSoldier, HumanSoldierFemale, HumanSoldierRpg],
    store = static_models,
    convert = convert_character
)]
struct CharacterModelTask {
    /// Raw task metadata for `CharacterModelTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `CharacterModelTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Vertical heading angle for `CharacterModelTask`.
    #[task(field = "Gamma")]
    gamma: f32,

    /// Model stem for `CharacterModelTask`.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Script team identifier for `CharacterModelTask`.
    #[task(field = "Team")]
    team: i32,

    /// Skeleton identifier for `CharacterModelTask`.
    #[task(field = "Bone Heirachy")]
    skeleton_id: i32,

    /// Initial stand animation identifier for `CharacterModelTask`.
    #[task(field = "Stand Animation")]
    stand_animation: i32,
}

/// Converts one character placement task into its shared record.
fn convert_character(task_type: TaskType, task: CharacterModelTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::HumanSoldier => StaticModelKind::HumanSoldier,
        TaskType::HumanSoldierFemale => StaticModelKind::HumanSoldierFemale,
        _ => StaticModelKind::HumanSoldierRpg,
    };

    static_model_record(
        task.header,
        kind,
        task.position,
        OrientationAngles::yaw(task.gamma),
        task.model,
        Some(CharacterRig {
            skeleton_id: task.skeleton_id,
            stand_animation: task.stand_animation,
            team: task.team,
        }),
        StaticModelMotion::None,
    )
}

/// `Train` task layout with its skipped sound field.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Train], store = trains, convert = convert_train)]
struct TrainTask {
    /// Raw task metadata for `TrainTask`.
    #[task(header)]
    header: TaskHeader,

    /// Authored spline distance for `TrainTask`.
    #[task(field = "Position")]
    track_position: f32,

    /// Initial throttle fraction for `TrainTask`.
    #[task(field = "Original thrust")]
    original_thrust: f32,

    /// Railroad spline task id for `TrainTask`.
    #[task(field = "RailroadQTaskID")]
    railroad_task_id: i32,

    /// Model stem for `TrainTask`.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Throttle increment per tick for `TrainTask`.
    #[task(field = "ThrustStep")]
    thrust_step: f32,

    /// Maximum track speed for `TrainTask`.
    #[task(field = "MaxSpeed")]
    max_speed: f32,

    /// Whether travel is reversed for `TrainTask`.
    #[task(field = "Flip Direction")]
    flip_direction: bool,

    /// Lateral displacement in metres for `TrainTask`.
    #[task(field = "Displacement X")]
    displacement_x: f32,

    /// Vertical displacement in metres for `TrainTask`.
    #[task(field = "Displacement Y")]
    displacement_y: f32,

    /// Skipped playback sound field for `TrainTask`.
    #[task(field = "Play Sound", ty = String16, skip)]
    _play_sound: (),
}

/// Converts one train task layout into its public record.
fn convert_train(_task_type: TaskType, task: TrainTask) -> TrainRecord {
    TrainRecord {
        header: task.header,
        track_position: task.track_position,
        original_thrust: task.original_thrust,
        railroad_task_id: task.railroad_task_id,
        model: task.model,
        thrust_step: task.thrust_step,
        max_speed: task.max_speed,
        flip_direction: task.flip_direction,
        displacement_x: task.displacement_x,
        displacement_y: task.displacement_y,
    }
}

/// `AlarmLight` layout whose off-state model falls back to the on model.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [AlarmLight], store = static_models, convert = convert_alarm_light)]
struct AlarmLightTask {
    /// Raw task metadata for `AlarmLightTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `AlarmLightTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `AlarmLightTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// State expression serialized by `AlarmLight` and consumed by flow logic for `AlarmLightTask`.
    #[task(field = "On expression", ty = VarString)]
    _expression: String,

    /// Model shown when the alarm is on for `AlarmLightTask`.
    #[task(field = "On model", ty = String16)]
    on_model: String,

    /// Model shown when the alarm is off for `AlarmLightTask`.
    #[task(field = "Off model", ty = String16)]
    off_model: String,
}

/// Converts one alarm-light layout into its static model record.
fn convert_alarm_light(_task_type: TaskType, task: AlarmLightTask) -> StaticModelRecord {
    let model = if task.off_model.trim().is_empty() {
        task.on_model
    } else {
        task.off_model
    };

    static_model_record(
        task.header,
        StaticModelKind::AlarmLight,
        task.position,
        task.orientation,
        model,
        None,
        StaticModelMotion::None,
    )
}

/// `Cabinet` layout with a single vertical orientation angle.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Cabinet], store = static_models, convert = convert_cabinet)]
struct CabinetTask {
    /// Raw task metadata for `CabinetTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `CabinetTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Vertical orientation angle for `CabinetTask`.
    #[task(field = "Orientation")]
    gamma: f32,

    /// Model stem for `CabinetTask`.
    #[task(field = "Model", ty = String16)]
    model: String,
}

/// Converts one cabinet layout into its static model record.
fn convert_cabinet(_task_type: TaskType, task: CabinetTask) -> StaticModelRecord {
    static_model_record(
        task.header,
        StaticModelKind::Cabinet,
        task.position,
        OrientationAngles::yaw(task.gamma),
        task.model,
        None,
        StaticModelMotion::None,
    )
}
