//! Motion value types shared by vehicle, rotating-object and turret tasks.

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
