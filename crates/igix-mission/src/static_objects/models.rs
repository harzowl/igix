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

impl StaticModelRecord {
    /// Builds one static model record from already decoded task fields.
    pub(super) fn from_fields(
        header: TaskHeader,
        kind: StaticModelKind,
        position: ObjectPosition,
        orientation: OrientationAngles,
        model: String,
        rig: Option<CharacterRig>,
        motion: StaticModelMotion,
    ) -> Self {
        Self {
            header,
            kind,
            position,
            orientation,
            model,
            rig,
            motion,
        }
    }

    /// Builds one default static-model record for a model-pair task.
    pub(super) fn model_pair(
        header: TaskHeader,
        kind: StaticModelKind,
        position: ObjectPosition,
        orientation: OrientationAngles,
        model: String,
    ) -> Self {
        Self::from_fields(
            header,
            kind,
            position,
            orientation,
            model,
            None,
            StaticModelMotion::None,
        )
    }
}

/// Elevator layout storing only its static model identity.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Elevator], store = static_models, convert = convert_elevator)]
struct ElevatorTask {
    /// Authored `header` field.
    #[task(header)]
    header: TaskHeader,

    /// Authored `position` field.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Authored `orientation` field.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Authored `model` field.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Authored `_spline_task_id` field.
    #[task(field = "SplineObj taskid", ty = Int32, skip)]
    _spline_task_id: (),

    /// Authored `_linear` field.
    #[task(field = "Linear", ty = Bool8, skip)]
    _linear: (),

    /// Authored `_force_orientation` field.
    #[task(field = "Force orientation", ty = Bool8, skip)]
    _force_orientation: (),

    /// Authored `_pos` field.
    #[task(field = "Pos", ty = Real32, skip)]
    _pos: (),

    /// Authored `_max_speed` field.
    #[task(field = "Max speed", ty = Real32, skip)]
    _max_speed: (),

    /// Authored `_speed_inertia` field.
    #[task(field = "Speed inertia", ty = Real32, skip)]
    _speed_inertia: (),

    /// Authored `_floor_down` field.
    #[task(field = "Floor down", ty = VarString, skip)]
    _floor_down: (),

    /// Authored `_floor_up` field.
    #[task(field = "Floor up", ty = VarString, skip)]
    _floor_up: (),

    /// Authored `_can_start` field.
    #[task(field = "Can start", ty = VarString, skip)]
    _can_start: (),

    /// Authored `_wanted_floor_first` field.
    #[task(field = "Wanted floor 0", ty = VarString, skip)]
    _wanted_floor_first: (),

    /// Authored `_wanted_floor_second` field.
    #[task(field = "Wanted floor 1", ty = VarString, skip)]
    _wanted_floor_second: (),

    /// Authored `_wanted_floor_third` field.
    #[task(field = "Wanted floor 2", ty = VarString, skip)]
    _wanted_floor_third: (),

    /// Authored `_wanted_floor_fourth` field.
    #[task(field = "Wanted floor 3", ty = VarString, skip)]
    _wanted_floor_fourth: (),

    /// Authored `_wanted_floor_fifth` field.
    #[task(field = "Wanted floor 4", ty = VarString, skip)]
    _wanted_floor_fifth: (),

    /// Authored `_wanted_floor_sixth` field.
    #[task(field = "Wanted floor 5", ty = VarString, skip)]
    _wanted_floor_sixth: (),

    /// Authored `_wanted_floor_seventh` field.
    #[task(field = "Wanted floor 6", ty = VarString, skip)]
    _wanted_floor_seventh: (),

    /// Authored `_wanted_floor_eighth` field.
    #[task(field = "Wanted floor 7", ty = VarString, skip)]
    _wanted_floor_eighth: (),

    /// Authored `_wanted_floor_ninth` field.
    #[task(field = "Wanted floor 8", ty = VarString, skip)]
    _wanted_floor_ninth: (),

    /// Authored `_wanted_floor_tenth` field.
    #[task(field = "Wanted floor 9", ty = VarString, skip)]
    _wanted_floor_tenth: (),

    /// Authored `_start_sound` field.
    #[task(field = "Start sound", ty = String32, skip)]
    _start_sound: (),

    /// Authored `_stop_sound` field.
    #[task(field = "Stop sound", ty = String32, skip)]
    _stop_sound: (),

    /// Authored `_move_sound` field.
    #[task(field = "Move sound", ty = String32, skip)]
    _move_sound: (),
}

/// Converts one elevator layout into its static model record.
fn convert_elevator(_task_type: TaskType, task: ElevatorTask) -> StaticModelRecord {
    StaticModelRecord::model_pair(
        task.header,
        StaticModelKind::Elevator,
        task.position,
        task.orientation,
        task.model,
    )
}

/// Generic pickup model layout.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [GenericPickup], store = static_models, convert = convert_generic_pickup)]
struct GenericPickupTask {
    /// Generic pickup raw task metadata.
    #[task(header)]
    header: TaskHeader,

    /// Generic pickup placement position.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Generic pickup placement orientation angles.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Generic pickup model stem.
    #[task(field = "Model", ty = String16)]
    model: String,
}

/// Converts one generic pickup layout into its static model record.
fn convert_generic_pickup(_task_type: TaskType, task: GenericPickupTask) -> StaticModelRecord {
    StaticModelRecord::model_pair(
        task.header,
        StaticModelKind::GenericPickup,
        task.position,
        task.orientation,
        task.model,
    )
}
