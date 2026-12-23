//! Motion fields for vehicle, rotating-object and turret task families.

use igix_mission_derive::TaskExtractor;

use super::models::StaticModelKind;
use super::models::StaticModelRecord;
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

mod ai_gun_holder;

pub use super::motion_types::{
    MotionAxes, RotatingObjectMotion, StaticModelMotion, TurretMotion, VehicleMotion,
    VehicleOptions,
};

/// Vehicle model initial thrust fraction.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct VehicleModelThrust {
    /// Initial thrust fraction for `VehicleModelTask`.
    #[task(field = "Original Thrust")]
    original_thrust: f32,
}

/// Vehicle model stem and optional authored fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct VehicleModelOptions {
    /// Model stem for `VehicleModelTask`.
    #[task(field = "Model", ty = StringShort)]
    model: String,

    /// Collision-detection expression for `VehicleModelTask`.
    #[task(field = "Collision detection", ty = BoolByte)]
    collision_detection: bool,

    /// Force-Z flag for `VehicleModelTask`.
    #[task(field = "Force Z", ty = BoolByte)]
    force_z: bool,

    /// Open-door expression for `VehicleModelTask`.
    #[task(field = "Open door", ty = VarString)]
    open_door: String,

    /// Can-fire expression for `VehicleModelTask`.
    #[task(field = "Can fire", ty = VarString)]
    can_fire: String,

    /// Play-sound expression for `VehicleModelTask`.
    #[task(field = "Play sound", ty = VarString)]
    play_sound: String,

    /// View-cone alpha for `VehicleModelTask`.
    #[task(field = "ViewCone Alpha (degrees)", ty = Degrees)]
    viewcone_alpha: f32,

    /// View-cone gamma for `VehicleModelTask`.
    #[task(field = "ViewCone Gamma (degrees)", ty = Degrees)]
    viewcone_gamma: f32,

    /// View-cone length for `VehicleModelTask`.
    #[task(field = "ViewCone Length (meter)", ty = RealSingle)]
    viewcone_length: f32,
}

impl VehicleModelOptions {
    /// Builds runtime options from authored car or helicopter fields.
    fn into_options(self) -> VehicleOptions {
        VehicleOptions {
            force_z: self.force_z,
            collision_detection: self.collision_detection,
            open_door: self.open_door,
            can_fire: self.can_fire,
            play_sound: self.play_sound,
            gear: false,
            canopy: false,
            viewcone_alpha_degrees: self.viewcone_alpha,
            viewcone_gamma_degrees: self.viewcone_gamma,
            viewcone_length_metres: self.viewcone_length,
        }
    }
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

/// Builds vehicle motion metadata from authored thrust, speed and options fields.
fn vehicle_motion(
    original_thrust: f32,
    speed: ObjectPosition,
    options: VehicleOptions,
) -> StaticModelMotion {
    StaticModelMotion::Vehicle {
        motion: VehicleMotion {
            original_thrust,
            speed: MotionAxes {
                x: speed.x,
                y: speed.y,
                z: speed.z,
            },
            options,
        },
    }
}

/// Builds a vehicle-family static model record from placement and motion fields.
fn vehicle_record(
    header: TaskHeader,
    kind: StaticModelKind,
    position: ObjectPosition,
    orientation: OrientationAngles,
    model: String,
    motion: StaticModelMotion,
) -> StaticModelRecord {
    StaticModelRecord::from_fields(header, kind, position, orientation, model, None, motion)
}

/// Converts one car/helicopter layout into its static model record.
fn convert_vehicle(task_type: TaskType, task: VehicleModelTask) -> StaticModelRecord {
    let kind = match task_type {
        TaskType::Car => StaticModelKind::Car,

        _ => StaticModelKind::Heli,
    };

    let model = task.options.model.clone();
    let options = task.options.into_options();

    vehicle_record(
        task.header,
        kind,
        task.position,
        task.orientation,
        model,
        vehicle_motion(task.thrust.original_thrust, task.speed, options),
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

    /// Plane task gear field.
    #[task(field = "Gear", ty = BoolByte)]
    gear: bool,

    /// Plane task canopy field.
    #[task(field = "Canopy", ty = BoolByte)]
    canopy: bool,

    /// Plane task collision-detection field.
    #[task(field = "Collision detection", ty = BoolByte)]
    collision_detection: bool,

    /// Plane task force-Z field.
    #[task(field = "Force Z", ty = BoolByte)]
    force_z: bool,

    /// Plane task play-sound field.
    #[task(field = "Play sound", ty = VarString)]
    play_sound: String,
}

/// Converts one plane layout into its static model record.
fn convert_plane(_task_type: TaskType, task: PlaneModelTask) -> StaticModelRecord {
    let options = VehicleOptions {
        force_z: task.force_z,
        collision_detection: task.collision_detection,
        play_sound: task.play_sound,
        gear: task.gear,
        canopy: task.canopy,
        ..VehicleOptions::default()
    };

    vehicle_record(
        task.header,
        StaticModelKind::Plane,
        task.position,
        task.orientation,
        task.model,
        vehicle_motion(task.original_thrust, task.speed, options),
    )
}

/// Rotating object model, sound, velocity, acceleration and destruction fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
struct RotatingObjectSpec {
    /// Model stem for `RotatingObjectTask`.
    #[task(field = "Model", ty = StringShort)]
    model: String,

    /// Rotate-sound field for `RotatingObjectTask`.
    #[task(field = "Rotate sound", ty = StringShort)]
    rotate_sound: String,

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

    /// Destructible field for `RotatingObjectTask`.
    #[task(field = "Destructable", ty = BoolByte)]
    destructable: bool,

    /// State expression field for `RotatingObjectTask`.
    #[task(field = "On expression", ty = VarString)]
    on_expression: String,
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
                sound_name: task.spec.rotate_sound,
                destructable: task.spec.destructable,
                on_expression: task.spec.on_expression,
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

                max_up_degrees: Some(task.max_up_degrees),

                max_down_degrees: Some(task.max_down_degrees),

                max_sideways_degrees: task.max_sideways_degrees,

                viewcone_alpha_degrees: 180.0,

                viewcone_gamma_degrees: 360.0,

                viewcone_length_metres: 0.0,

                ammo: task.ammo,

                on_expression: String::new(),

                team_expression: String::new(),
            },
        },
    )
}
