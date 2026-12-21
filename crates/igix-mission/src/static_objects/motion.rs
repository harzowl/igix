//! Motion fields for vehicle, rotating-object and turret task families.

use igix_mission_derive::TaskExtractor;

use super::models::StaticModelKind;
use super::models::StaticModelRecord;
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

mod ai_gun_holder;

pub use super::motion_types::{
    MotionAxes, RotatingObjectMotion, StaticModelMotion, TurretMotion, VehicleMotion,
};

/// Vehicle model initial thrust fraction.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct VehicleModelThrust {
    /// Initial thrust fraction for `VehicleModelTask`.
    #[task(field = "Original Thrust")]
    original_thrust: f32,
}

/// Vehicle model stem and skipped optional authored fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct VehicleModelOptions {
    /// Model stem for `VehicleModelTask`.
    #[task(field = "Model", ty = StringShort)]
    model: String,

    /// Skipped collision-detection expression for `VehicleModelTask`.
    #[task(field = "Collision detection", ty = BoolByte, skip)]
    _collision_detection: (),

    /// Skipped force-Z flag for `VehicleModelTask`.
    #[task(field = "Force Z", ty = BoolByte, skip)]
    _force_z: (),

    /// Skipped open-door expression for `VehicleModelTask`.
    #[task(field = "Open door", ty = VarString, skip)]
    _open_door: (),

    /// Skipped can-fire expression for `VehicleModelTask`.
    #[task(field = "Can fire", ty = VarString, skip)]
    _can_fire: (),

    /// Skipped play-sound expression for `VehicleModelTask`.
    #[task(field = "Play sound", ty = VarString, skip)]
    _play_sound: (),

    /// Skipped view-cone alpha for `VehicleModelTask`.
    #[task(field = "ViewCone Alpha (degrees)", ty = Degrees, skip)]
    _viewcone_alpha: (),

    /// Skipped view-cone gamma for `VehicleModelTask`.
    #[task(field = "ViewCone Gamma (degrees)", ty = Degrees, skip)]
    _viewcone_gamma: (),

    /// Skipped view-cone length for `VehicleModelTask`.
    #[task(field = "ViewCone Length (meter)", ty = RealSingle, skip)]
    _viewcone_length: (),
}

/// Shared car/helicopter placement and motion layout.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Car, Heli], store = models::static_models, convert = convert_vehicle)]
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

    /// Vehicle model initial thrust fraction.
    #[task(component)]
    thrust: VehicleModelThrust,

    /// Authored speed vector for `VehicleModelTask`.
    #[task(field = "Speed", ty = RealSingleTriple)]
    speed: ObjectPosition,

    /// Vehicle model stem and skipped optional authored fields.
    #[task(component)]
    options: VehicleModelOptions,
}

/// Builds vehicle motion metadata from authored thrust and speed fields.
fn vehicle_motion(original_thrust: f32, speed: ObjectPosition) -> StaticModelMotion {
    StaticModelMotion::Vehicle {
        motion: VehicleMotion {
            original_thrust,
            speed: MotionAxes {
                x: speed.x,
                y: speed.y,
                z: speed.z,
            },
        },
    }
}

/// Builds a vehicle-family static model record from decoded fields.
fn vehicle_record(
    header: TaskHeader,
    kind: StaticModelKind,
    position: ObjectPosition,
    orientation: OrientationAngles,
    model: String,
    original_thrust: f32,
    speed: ObjectPosition,
) -> StaticModelRecord {
    StaticModelRecord::from_fields(
        header,
        kind,
        position,
        orientation,
        model,
        None,
        vehicle_motion(original_thrust, speed),
    )
}

/// Converts one car/helicopter layout into its static model record.
fn convert_vehicle(task_type: TaskType, task: VehicleModelTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::Car => StaticModelKind::Car,

        _ => StaticModelKind::Heli,
    };

    vehicle_record(
        task.header,
        kind,
        task.position,
        task.orientation,
        task.options.model,
        task.thrust.original_thrust,
        task.speed,
    )
}

/// Plane placement and motion layout.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Plane], store = models::static_models, convert = convert_plane)]
struct PlaneModelTask {
    /// Plane task `header` field.
    #[task(header)]
    header: TaskHeader,

    /// Plane task `position` field.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Plane task `orientation` field.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Plane task `original_thrust` field.
    #[task(field = "Original Thrust")]
    original_thrust: f32,

    /// Plane task `speed` field.
    #[task(field = "Speed", ty = RealSingleTriple)]
    speed: ObjectPosition,

    /// Plane task `model` field.
    #[task(field = "Model", ty = StringShort)]
    model: String,

    /// Plane task `_gear` field.
    #[task(field = "Gear", ty = BoolByte, skip)]
    _gear: (),

    /// Plane task `_canopy` field.
    #[task(field = "Canopy", ty = BoolByte, skip)]
    _canopy: (),

    /// Plane task `_collision_detection` field.
    #[task(field = "Collision detection", ty = BoolByte, skip)]
    _collision_detection: (),

    /// Plane task `_force_z` field.
    #[task(field = "Force Z", ty = BoolByte, skip)]
    _force_z: (),

    /// Plane task `_play_sound` field.
    #[task(field = "Play sound", ty = VarString, skip)]
    _play_sound: (),
}

/// Converts one plane layout into its static model record.
fn convert_plane(_task_type: TaskType, task: PlaneModelTask) -> StaticModelRecord {
    vehicle_record(
        task.header,
        StaticModelKind::Plane,
        task.position,
        task.orientation,
        task.model,
        task.original_thrust,
        task.speed,
    )
}

/// Rotating object model, sound, velocity, acceleration and destruction fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct RotatingObjectSpec {
    /// Model stem for `RotatingObjectTask`.
    #[task(field = "Model", ty = StringShort)]
    model: String,

    /// Skipped rotate-sound field for `RotatingObjectTask`.
    #[task(field = "Rotate sound", ty = StringShort, skip)]
    _rotate_sound: (),

    /// Angular velocity around X for `RotatingObjectTask`.
    #[task(field = "Degrees per second X-axis", ty = Degrees)]
    velocity_x: f32,

    /// Angular velocity around Y for `RotatingObjectTask`.
    #[task(field = "Degrees per second Y-axis", ty = Degrees)]
    velocity_y: f32,

    /// Angular velocity around Z for `RotatingObjectTask`.
    #[task(field = "Degrees per second Z-axis", ty = Degrees)]
    velocity_z: f32,

    /// Angular acceleration around X for `RotatingObjectTask`.
    #[task(field = "Acceleration, degrees per second X-axis", ty = Degrees)]
    acceleration_x: f32,

    /// Angular acceleration around Y for `RotatingObjectTask`.
    #[task(field = "Acceleration, degrees per second Y-axis", ty = Degrees)]
    acceleration_y: f32,

    /// Angular acceleration around Z for `RotatingObjectTask`.
    #[task(field = "Acceleration, degrees per second Z-axis", ty = Degrees)]
    acceleration_z: f32,

    /// Skipped destructible field for `RotatingObjectTask`.
    #[task(field = "Destructable", ty = BoolByte, skip)]
    _destructable: (),

    /// Skipped state expression field for `RotatingObjectTask`.
    #[task(field = "On expression", ty = VarString, skip)]
    _on_expression: (),
}

/// Rotating-object layout with skipped sound, destructibility and expression fields.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [RotatingObject],
    store = models::static_models,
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

    /// Rotating object model, sound, velocity, acceleration and destruction fields.
    #[task(component)]
    spec: RotatingObjectSpec,
}

/// Converts one rotating-object layout into its static model record.
fn convert_rotating(_task_type: TaskType, task: RotatingObjectTask) -> StaticModelRecord {
    StaticModelRecord::from_fields(
        task.header,
        StaticModelKind::RotatingObject,
        task.position,
        task.orientation,
        task.spec.model,
        None,
        StaticModelMotion::Rotating {
            motion: RotatingObjectMotion {
                velocity: MotionAxes {
                    x: task.spec.velocity_x,

                    y: task.spec.velocity_y,

                    z: task.spec.velocity_z,
                },
                acceleration: MotionAxes {
                    x: task.spec.acceleration_x,

                    y: task.spec.acceleration_y,

                    z: task.spec.acceleration_z,
                },
            },
        },
    )
}

/// Stationary gun layout with scan limits and ammunition.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [StationaryGun],
    store = models::static_models,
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
    #[task(field = "Holder model", ty = StringShort)]
    model: String,

    /// Weapon script id for `StationaryGunTask`.
    #[task(field = "Weapon ID", ty = StringMedium)]
    weapon_model: String,

    /// Maximum upward pitch for `StationaryGunTask`.
    #[task(field = "Max up angle", ty = Degrees)]
    max_up_degrees: f32,

    /// Maximum downward pitch for `StationaryGunTask`.
    #[task(field = "Max down angle", ty = Degrees)]
    max_down_degrees: f32,

    /// Maximum sideways scan for `StationaryGunTask`.
    #[task(field = "Max sideways angle", ty = Degrees)]
    max_sideways_degrees: f32,

    /// Initial ammunition count for `StationaryGunTask`.
    #[task(field = "Ammo")]
    ammo: i32,
}

/// Converts one stationary gun layout into its static model record.
fn convert_stationary_gun(_task_type: TaskType, task: StationaryGunTask) -> StaticModelRecord {
    StaticModelRecord::from_fields(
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
