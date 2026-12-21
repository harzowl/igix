//! Motion fields for vehicle, rotating-object and turret task families.

use igix_mission_derive::TaskExtractor;

use super::super::value::{ObjectPosition, OrientationAngles, TaskHeader};
use super::models::StaticModelKind;
use super::{models::StaticModelRecord, models::static_model_record};
use crate::TaskType;

/// Three-component motion vector stored by task fields.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MotionAxes {
    /// First axis amount.
    pub x: f32,

    /// Second axis amount.
    pub y: f32,

    /// Third axis amount.
    pub z: f32,
}

/// Vehicle thrust and initial velocity from a `Car`, `Heli` or `Plane` task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleMotion {
    /// Authored original thrust scalar.
    pub original_thrust: f32,

    /// Authored speed vector.
    pub speed: MotionAxes,
}

/// Rotating-object angular velocity and acceleration in degrees per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatingObjectMotion {
    /// Initial angular velocity around raw model axes.
    pub velocity: MotionAxes,

    /// Angular acceleration around raw model axes.
    pub acceleration: MotionAxes,
}

/// Turret scan limits and authoring values from gun-holder tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct TurretMotion {
    /// Model stem shown for the gun itself when supplied.
    pub weapon_model: String,

    /// Maximum upward pitch in degrees.
    pub max_up_degrees: f32,

    /// Maximum downward pitch in degrees.
    pub max_down_degrees: f32,

    /// Maximum sideways scan angle in degrees.
    pub max_sideways_degrees: f32,

    /// View-cone alpha angle in degrees when authored.
    pub viewcone_alpha_degrees: f32,

    /// View-cone gamma angle in degrees when authored.
    pub viewcone_gamma_degrees: f32,

    /// View-cone length in metres when authored.
    pub viewcone_length_metres: f32,

    /// Optional initial ammunition count.
    pub ammo: i32,
}

/// Additional runtime-oriented fields carried by one static model record.
#[derive(Debug, Clone, PartialEq)]
pub enum StaticModelMotion {
    /// No runtime motion metadata on this model family.
    None,

    /// Vehicle thrust and speed fields.
    Vehicle {
        /// Vehicle thrust and initial velocity fields.
        motion: VehicleMotion,
    },

    /// Rotating-object angular fields.
    Rotating {
        /// Initial angular velocity and acceleration fields.
        motion: RotatingObjectMotion,
    },

    /// Stationary or AI gun-holder scan limits.
    Turret {
        /// Turret scan limits and optional weapon metadata.
        motion: TurretMotion,
    },
}

/// Shared vehicle placement and motion layout.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Car, Heli, Plane], store = static_models, convert = convert_vehicle)]
struct VehicleModelTask {
    /// Raw task metadata for `VehicleModelTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `VehicleModelTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `VehicleModelTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Initial thrust fraction for `VehicleModelTask`.
    #[task(field = "Original Thrust")]
    original_thrust: f32,

    /// Speed along X for `VehicleModelTask`.
    #[task(field = "Speed X")]
    speed_x: f32,

    /// Speed along Y for `VehicleModelTask`.
    #[task(field = "Speed Y")]
    speed_y: f32,

    /// Speed along Z for `VehicleModelTask`.
    #[task(field = "Speed Z")]
    speed_z: f32,

    /// Model stem for `VehicleModelTask`.
    #[task(field = "Model", ty = String16)]
    model: String,
}

/// Converts one vehicle layout into its static model record.
fn convert_vehicle(task_type: TaskType, task: VehicleModelTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::Car => StaticModelKind::Car,
        TaskType::Heli => StaticModelKind::Heli,
        _ => StaticModelKind::Plane,
    };

    static_model_record(
        task.header,
        kind,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::Vehicle {
            motion: VehicleMotion {
                original_thrust: task.original_thrust,
                speed: MotionAxes {
                    x: task.speed_x,
                    y: task.speed_y,
                    z: task.speed_z,
                },
            },
        },
    )
}

/// Rotating-object layout with skipped sound, destructibility and expression fields.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [RotatingObject],
    store = static_models,
    convert = convert_rotating
)]
struct RotatingObjectTask {
    /// Raw task metadata for `RotatingObjectTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `RotatingObjectTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `RotatingObjectTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Model stem for `RotatingObjectTask`.
    #[task(field = "Model", ty = String16)]
    model: String,

    /// Skipped rotate-sound field for `RotatingObjectTask`.
    #[task(field = "Rotate sound", ty = String16, skip)]
    _rotate_sound: (),

    /// Angular velocity around X for `RotatingObjectTask`.
    #[task(field = "Degrees per second X-axis")]
    velocity_x: f32,

    /// Angular velocity around Y for `RotatingObjectTask`.
    #[task(field = "Degrees per second Y-axis")]
    velocity_y: f32,

    /// Angular velocity around Z for `RotatingObjectTask`.
    #[task(field = "Degrees per second Z-axis")]
    velocity_z: f32,

    /// Angular acceleration around X for `RotatingObjectTask`.
    #[task(field = "Acceleration X-axis")]
    acceleration_x: f32,

    /// Angular acceleration around Y for `RotatingObjectTask`.
    #[task(field = "Acceleration Y-axis")]
    acceleration_y: f32,

    /// Angular acceleration around Z for `RotatingObjectTask`.
    #[task(field = "Acceleration Z-axis")]
    acceleration_z: f32,

    /// Skipped destructible field for `RotatingObjectTask`.
    #[task(field = "Destructable", ty = Bool8, skip)]
    _destructable: (),

    /// Skipped state expression field for `RotatingObjectTask`.
    #[task(field = "On expression", ty = VarString, skip)]
    _on_expression: (),
}

/// Converts one rotating-object layout into its static model record.
fn convert_rotating(_task_type: TaskType, task: RotatingObjectTask) -> StaticModelRecord {
    static_model_record(
        task.header,
        StaticModelKind::RotatingObject,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::Rotating {
            motion: RotatingObjectMotion {
                velocity: MotionAxes {
                    x: task.velocity_x,
                    y: task.velocity_y,
                    z: task.velocity_z,
                },
                acceleration: MotionAxes {
                    x: task.acceleration_x,
                    y: task.acceleration_y,
                    z: task.acceleration_z,
                },
            },
        },
    )
}

/// Stationary gun layout with scan limits and ammunition.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [StationaryGun],
    store = static_models,
    convert = convert_stationary_gun
)]
struct StationaryGunTask {
    /// Raw task metadata for `StationaryGunTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `StationaryGunTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `StationaryGunTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Holder model stem for `StationaryGunTask`.
    #[task(field = "Holder model", ty = String16)]
    model: String,

    /// Weapon script id for `StationaryGunTask`.
    #[task(field = "Weapon ID", ty = String16)]
    weapon_model: String,

    /// Maximum upward pitch for `StationaryGunTask`.
    #[task(field = "Max up angle")]
    max_up_degrees: f32,

    /// Maximum downward pitch for `StationaryGunTask`.
    #[task(field = "Max down angle")]
    max_down_degrees: f32,

    /// Maximum sideways scan for `StationaryGunTask`.
    #[task(field = "Max sideways angle")]
    max_sideways_degrees: f32,

    /// Initial ammunition count for `StationaryGunTask`.
    #[task(field = "Ammo")]
    ammo: i32,
}

/// Converts one stationary gun layout into its static model record.
fn convert_stationary_gun(_task_type: TaskType, task: StationaryGunTask) -> StaticModelRecord {
    static_model_record(
        task.header,
        StaticModelKind::StationaryGun,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::Turret {
            motion: TurretMotion {
                weapon_model: task.weapon_model,
                max_up_degrees: task.max_up_degrees,
                max_down_degrees: task.max_down_degrees,
                max_sideways_degrees: task.max_sideways_degrees,
                viewcone_alpha_degrees: 180.0,
                viewcone_gamma_degrees: 360.0,
                viewcone_length_metres: 0.0,
                ammo: task.ammo,
            },
        },
    )
}

/// AI gun-holder layout with authored view-cone limits.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [AiStationaryGunHolder],
    store = static_models,
    convert = convert_ai_gun_holder
)]
struct AiStationaryGunHolderTask {
    /// Raw task metadata for `AiStationaryGunHolderTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `AiStationaryGunHolderTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `AiStationaryGunHolderTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Holder model stem for `AiStationaryGunHolderTask`.
    #[task(field = "Holder model", ty = String16)]
    model: String,

    /// View-cone alpha angle for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Alpha")]
    viewcone_alpha: f32,

    /// View-cone gamma angle for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Gamma")]
    viewcone_gamma: f32,

    /// View-cone length for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Length")]
    viewcone_length: f32,

    /// Skipped state expression field for `AiStationaryGunHolderTask`.
    #[task(field = "On expression", ty = VarString, skip)]
    _on_expression: (),

    /// Skipped team expression field for `AiStationaryGunHolderTask`.
    #[task(field = "Team expression", ty = VarString, skip)]
    _team_expression: (),
}

/// Converts one AI gun-holder layout into its static model record.
fn convert_ai_gun_holder(
    _task_type: TaskType,
    task: AiStationaryGunHolderTask,
) -> StaticModelRecord {
    static_model_record(
        task.header,
        StaticModelKind::AiStationaryGunHolder,
        task.position,
        task.orientation,
        task.model,
        None,
        StaticModelMotion::Turret {
            motion: TurretMotion {
                weapon_model: String::new(),
                max_up_degrees: 45.0,
                max_down_degrees: 30.0,
                max_sideways_degrees: task.viewcone_gamma.abs().min(180.0),
                viewcone_alpha_degrees: task.viewcone_alpha,
                viewcone_gamma_degrees: task.viewcone_gamma,
                viewcone_length_metres: task.viewcone_length,
                ammo: -1,
            },
        },
    )
}
