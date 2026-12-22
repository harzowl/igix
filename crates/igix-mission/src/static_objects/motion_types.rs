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

/// Authored optional controls and expressions carried by vehicle tasks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VehicleOptions {
    /// Whether the vehicle ignores vertical movement.
    pub force_z: bool,

    /// Whether vehicle collision detection is enabled.
    pub collision_detection: bool,

    /// Open-door expression or state text from the vehicle task.
    pub open_door: String,

    /// Can-fire expression or state text from the vehicle task.
    pub can_fire: String,

    /// Play-sound expression or state text from the vehicle task.
    pub play_sound: String,

    /// Initial plane gear deployment state.
    pub gear: bool,

    /// Initial plane canopy state.
    pub canopy: bool,

    /// Authored view-cone horizontal angle in degrees.
    pub viewcone_alpha_degrees: f32,

    /// Authored view-cone vertical angle in degrees.
    pub viewcone_gamma_degrees: f32,

    /// Authored view-cone length in metres.
    pub viewcone_length_metres: f32,
}

/// Vehicle thrust, initial velocity and options from a `Car`, `Heli` or `Plane` task.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleMotion {
    /// Authored original thrust scalar.
    pub original_thrust: f32,

    /// Authored speed vector.
    pub speed: MotionAxes,

    /// Authored optional vehicle controls and expressions.
    pub options: VehicleOptions,
}

/// Rotating-object angular velocity, acceleration and runtime gating fields.
#[derive(Debug, Clone, PartialEq)]
pub struct RotatingObjectMotion {
    /// Initial angular velocity around raw model axes.
    pub velocity: MotionAxes,

    /// Angular acceleration around raw model axes.
    pub acceleration: MotionAxes,

    /// Authored rotation sound definition name.
    pub sound_name: String,

    /// Whether the object can enter the destroyed state.
    pub destructable: bool,

    /// Authored runtime `On expression` source.
    pub on_expression: String,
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
