//! Motion fields for vehicle, rotating-object and turret task families.

use igix_qvm::RecordedCall;

use super::super::error::MissionError;
use super::super::value::{TaskHeader, task_reader};
use super::models::{StaticModelKind, StaticModelRecord, read_pose_prefix, static_model_record};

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

/// Extracts one `Car`, `Heli` or `Plane` task with its vehicle motion fields.
pub(crate) fn extract_static_vehicle(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
    kind: StaticModelKind,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, type_name);
    let (position, orientation) = read_pose_prefix(&mut reader)?;
    let original_thrust = reader.float("Original Thrust")?;
    let speed = MotionAxes {
        x: reader.float("Speed X")?,
        y: reader.float("Speed Y")?,
        z: reader.float("Speed Z")?,
    };
    let model = reader.string("Model")?;

    Ok(static_model_record(
        header,
        kind,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::Vehicle {
            motion: VehicleMotion {
                original_thrust,
                speed,
            },
        },
    ))
}

/// Extracts one `RotatingObject` task with angular velocity and acceleration.
pub(crate) fn extract_rotating_object(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, "RotatingObject");
    let (position, orientation) = read_pose_prefix(&mut reader)?;
    let model = reader.string("Model")?;

    reader.skip("Rotate sound")?;

    let velocity = MotionAxes {
        x: reader.float("Degrees per second X-axis")?,
        y: reader.float("Degrees per second Y-axis")?,
        z: reader.float("Degrees per second Z-axis")?,
    };
    let acceleration = MotionAxes {
        x: reader.float("Acceleration X-axis")?,
        y: reader.float("Acceleration Y-axis")?,
        z: reader.float("Acceleration Z-axis")?,
    };
    reader.skip("Destructable")?;
    reader.skip("On expression")?;

    Ok(static_model_record(
        header,
        StaticModelKind::RotatingObject,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::Rotating {
            motion: RotatingObjectMotion {
                velocity,
                acceleration,
            },
        },
    ))
}

/// Extracts one `StationaryGun` task with scan limits and holder model.
pub(crate) fn extract_stationary_gun(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, "StationaryGun");
    let (position, orientation) = read_pose_prefix(&mut reader)?;
    let model = reader.string("Holder model")?;
    let weapon_model = reader.string("Weapon ID")?;
    let max_up_degrees = reader.float("Max up angle")?;
    let max_down_degrees = reader.float("Max down angle")?;
    let max_sideways_degrees = reader.float("Max sideways angle")?;
    let ammo = reader.int("Ammo")?;

    Ok(static_model_record(
        header,
        StaticModelKind::StationaryGun,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::Turret {
            motion: TurretMotion {
                weapon_model,
                max_up_degrees,
                max_down_degrees,
                max_sideways_degrees,
                viewcone_alpha_degrees: 180.0,
                viewcone_gamma_degrees: 360.0,
                viewcone_length_metres: 0.0,
                ammo,
            },
        },
    ))
}

/// Extracts one `AIStationaryGunHolder` task with its view-cone limits.
pub(crate) fn extract_ai_gun_holder(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, "AIStationaryGunHolder");
    let (position, orientation) = read_pose_prefix(&mut reader)?;
    let model = reader.string("Holder model")?;
    let alpha = reader.float("Viewcone Alpha")?;
    let gamma = reader.float("Viewcone Gamma")?;
    let length = reader.float("Viewcone Length")?;
    reader.skip("On expression")?;
    reader.skip("Team expression")?;

    Ok(static_model_record(
        header,
        StaticModelKind::AiStationaryGunHolder,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::Turret {
            motion: TurretMotion {
                weapon_model: String::new(),
                max_up_degrees: 45.0,
                max_down_degrees: 30.0,
                max_sideways_degrees: gamma.abs().min(180.0),
                viewcone_alpha_degrees: alpha,
                viewcone_gamma_degrees: gamma,
                viewcone_length_metres: length,
                ammo: -1,
            },
        },
    ))
}
