//! Character, train, alarm-light and cabinet task projections.

use igix_mission_derive::TaskExtractor;

use super::models::{CharacterRig, StaticModelKind, StaticModelRecord, TrainRecord};
use super::motion::StaticModelMotion;
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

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
    #[task(field = "Gamma", ty = Angle)]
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

    StaticModelRecord::from_fields(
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
    #[task(field = "Model", ty = String256)]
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

    /// Skipped playback expression field for `TrainTask`.
    #[task(field = "Play Sound", ty = VarString, skip)]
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

    /// Skipped destroyed model field for `AlarmLightTask`.
    #[task(field = "Destroyde model", ty = String16, skip)]
    _destroyed_model: (),

    /// Skipped on sound field for `AlarmLightTask`.
    #[task(field = "On sound", ty = String16, skip)]
    _on_sound: (),

    /// Skipped explosion sound field for `AlarmLightTask`.
    #[task(field = "Explode sound", ty = String16, skip)]
    _explode_sound: (),
}

/// Converts one alarm-light layout into its static model record.
fn convert_alarm_light(_task_type: TaskType, task: AlarmLightTask) -> StaticModelRecord {
    let model = if task.off_model.trim().is_empty() {
        task.on_model
    } else {
        task.off_model
    };

    StaticModelRecord::from_fields(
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
    #[task(field = "Orientation", ty = Angle)]
    gamma: f32,

    /// Model stem for `CabinetTask`.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Skipped search duration for `CabinetTask`.
    #[task(field = "Search Time (s)", ty = Real32, skip)]
    _search_time: (),
}

/// Converts one cabinet layout into its static model record.
fn convert_cabinet(_task_type: TaskType, task: CabinetTask) -> StaticModelRecord {
    StaticModelRecord::from_fields(
        task.header,
        StaticModelKind::Cabinet,
        task.position,
        OrientationAngles::yaw(task.gamma),
        task.model,
        None,
        StaticModelMotion::None,
    )
}
