//! Player controller input, camera, interaction and HUD value types.

/// Three-axis world position or direction in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldVector {
    /// X axis coordinate.
    pub x: f64,

    /// Vertical Y axis coordinate.
    pub y: f64,

    /// Z axis coordinate.
    pub z: f64,
}

impl From<igix_core::RenderPosition> for WorldVector {
    /// Converts one render-local position into a gameplay vector.
    fn from(position: igix_core::RenderPosition) -> Self {
        Self {
            x: f64::from(position.x),
            y: f64::from(position.y),
            z: f64::from(position.z),
        }
    }
}

impl WorldVector {
    /// Zero vector identity.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit vector along positive X.
    pub const X_AXIS: Self = Self {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit vector along positive Y.
    pub const Y_AXIS: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Unit vector along positive Z.
    pub const Z_AXIS: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };

    /// Creates a vector from three coordinates.
    #[must_use]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Creates a horizontal vector with zero vertical component.
    #[must_use]
    pub const fn horizontal(x: f64, z: f64) -> Self {
        Self { x, y: 0.0, z }
    }

    /// Creates a vertical vector with zero horizontal components.
    #[must_use]
    pub const fn vertical(y: f64) -> Self {
        Self { x: 0.0, y, z: 0.0 }
    }

    /// Adds another vector.
    #[must_use]
    pub fn offset_by(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    /// Subtracts another vector.
    #[must_use]
    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    /// Scales this vector by a factor.
    #[must_use]
    pub fn scale(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    /// Returns the horizontal length in the XZ plane.
    #[must_use]
    pub fn horizontal_length(self) -> f64 {
        (self.x * self.x + self.z * self.z).sqrt()
    }

    /// Returns the full Euclidean length.
    #[must_use]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// Returns the dot product with another vector.
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Returns the right-handed cross product with another vector.
    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Returns a unit vector or the zero vector for zero input.
    #[must_use]
    pub fn normalized(self) -> Self {
        let length = self.length();

        if length <= f64::EPSILON {
            Self::ZERO
        } else {
            self.scale(1.0 / length)
        }
    }
}

/// Weapon selection and alternate-fire input for one player tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerWeaponInput {
    /// Alternate-fire trigger or weapon aim toggle intent.
    pub alternate_fire: bool,

    /// Toggle the loaded binocular view.
    pub binoculars: bool,

    /// Step the active optic toward its minimum FOV.
    pub zoom_in: bool,

    /// Step the active optic toward its maximum FOV.
    pub zoom_out: bool,

    /// Advance to the next authored weapon cycle entry.
    pub next_weapon: bool,

    /// Move to the previous authored weapon cycle entry.
    pub previous_weapon: bool,

    /// Zero-based player weapon category slot to select, from zero through eight.
    pub weapon_category: Option<u8>,
}

/// Action input snapshot for one 30 Hz player tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerInput {
    /// Forward movement intent.
    pub forward: bool,

    /// Backward movement intent.
    pub backward: bool,

    /// Strafe-left intent.
    pub left: bool,

    /// Strafe-right intent.
    pub right: bool,

    /// Jump intent on a grounded tick.
    pub jump: bool,

    /// Crouch intent.
    pub crouch: bool,

    /// Held interaction intent.
    pub interact: bool,

    /// Held peek/lean intent.
    pub peek: bool,

    /// Held primary weapon fire intent.
    pub fire: bool,

    /// Reload request for the active player weapon.
    pub reload: bool,

    /// Weapon selection and alternate-fire intent.
    pub weapon: PlayerWeaponInput,
}

/// Player body stance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerStance {
    /// Standing upright.
    Standing,

    /// Crouched or action-locked low stance.
    Crouched,

    /// Airborne or falling.
    Falling,
}

/// Contextual camera mode; no normal third-person toggle exists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraMode {
    /// First-person gameplay view.
    FirstPerson {
        /// Eye height above feet in metres.
        eye_height: f64,
    },

    /// Contextual third-person orbit during interaction or traversal.
    ContextOrbit {
        /// Requested orbit distance before occlusion clamping.
        distance: f64,
    },

    /// Stationary-gun view override position offset.
    StationaryGun {
        /// Lateral view offset in metres.
        lateral: f64,

        /// Forward view offset in metres.
        forward: f64,
    },
}

/// Recovered HumanView lean offsets in metres while Peek is held.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraLeanOffset {
    /// Sideways right-positive lean offset in metres.
    pub sideways_metres: f64,

    /// Vertical up-positive lean offset in metres.
    pub up_metres: f64,
}

/// Resolved camera pose for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// Eye or camera world position.
    pub position: WorldVector,

    /// Normalized look direction.
    pub direction: WorldVector,

    /// Active contextual camera mode.
    pub mode: CameraMode,

    /// Camera pitch in degrees clamped to `-89..=89`.
    pub pitch_degrees: f64,

    /// Recovered Peek/lean offsets applied to the camera eye.
    pub lean_offset: CameraLeanOffset,

    /// Additional world-vertical view-model offset beyond the camera eye in metres.
    ///
    /// Recovered landing reaction adds `0.075` times the camera's downward dip
    /// to the first-person rig so the view model drops slightly further than
    /// the camera and returns with it. Negative values move down.
    pub view_model_offset_metres: f64,

    /// Forward view-model shift along the camera look direction in metres.
    ///
    /// Recovered `UpdateHumanTaskAimAndCollision` retracts the first-person rig
    /// along its negative view axis when a wall lies inside the forward probe,
    /// so negative values bring the rig toward the camera.
    pub view_model_forward_offset_metres: f64,

    /// Field-of-view multiplier from the loaded weapon optic state.
    pub fov_scale: f64,
}

/// Data-driven interaction target placed in the mission world.
#[derive(Debug, Clone, PartialEq)]
pub struct InteractionTarget {
    /// Stable target task identifier.
    pub task_id: i32,

    /// Prompt localization key supplied by task data.
    pub prompt_key: String,

    /// Maximum interaction radius in metres.
    pub radius: f64,

    /// Half-angle of the view cone in degrees.
    pub view_angle_degrees: f64,

    /// Hold time required in seconds; zero is immediate.
    pub duration_seconds: f64,

    /// Whether interaction switches to contextual third-person orbit.
    pub contextual_orbit: bool,

    /// Interaction anchor world position.
    pub position: WorldVector,
}

/// Interaction completion event emitted by one tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractionEvent {
    /// Completed target task identifier.
    pub task_id: i32,

    /// Prompt key of the completed target.
    pub prompt_key: String,
}

/// Stationary-gun mounted view state supplied by the mount runtime.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationaryGunView {
    /// Mounted gun position.
    pub position: WorldVector,

    /// Aim yaw in degrees.
    pub yaw_degrees: f64,

    /// Aim pitch in degrees.
    pub pitch_degrees: f64,
}

/// Player HUD snapshot separate from F3 debug overlay state.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerHud {
    /// Displayed health value.
    pub health: f32,

    /// Maximum health value used to clamp damage and healing.
    pub max_health: f32,

    /// Optional interaction prompt key.
    pub interaction_prompt: Option<String>,

    /// Normalized hold progress in 0..=1 for the active prompt.
    pub interaction_progress: f64,

    /// Interaction hold duration in seconds.
    pub interaction_duration: f64,

    /// Whether gameplay is paused for free-fly/debug.
    pub paused: bool,

    /// Current stance for stance indicator.
    pub stance: PlayerStance,
}

/// HUD snapshot for the active player weapon and its ammunition counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponHud {
    /// Loaded weapon display name, or its script constant when unnamed.
    pub name: String,

    /// Rounds currently loaded in the magazine, clamped to non-negative values.
    pub clip: i32,

    /// Reserve rounds for the weapon's ammo record, or `None` when it uses no ammo.
    pub reserve: Option<i32>,

    /// Loaded ammunition display-name token, when an ammo record exists.
    pub ammo_display_name: Option<String>,

    /// Loaded sight-widget mode.
    pub sight_display: crate::definitions::SightDisplayType,

    /// Loaded ammunition-widget mode.
    pub ammo_display: crate::definitions::AmmoDisplayType,
}

/// One grounded footstep or landing movement event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerMotionEventKind {
    /// One normal grounded footstep.
    Footstep {
        /// Whether the step occurred in a crouched stance.
        crouched: bool,
    },

    /// Ground contact after falling or jumping.
    Landing {
        /// Authored `player_fall_1..3` sound tier when impact exceeds damage threshold.
        fall_sound_tier: Option<u8>,
    },

    /// Take-off launch from a grounded jump input edge.
    Jump,
}

/// One material-aware player movement sound event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerMotionEvent {
    /// Render-local feet position of the event.
    pub position: WorldVector,

    /// Collision material identifier under the feet, or `-1` when unknown.
    pub material: i16,

    /// Kind of movement event.
    pub kind: PlayerMotionEventKind,
}

/// Output produced by one player controller step.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerFrame {
    /// Resolved gameplay camera pose.
    pub camera: CameraPose,

    /// Player HUD snapshot.
    pub hud: PlayerHud,

    /// Completed interactions on this tick.
    pub events: Vec<InteractionEvent>,

    /// Material-aware footstep and landing events emitted this tick.
    pub motion_events: Vec<PlayerMotionEvent>,
}

/// Recovered first-person view-model lowering rotation offsets in radians.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewModelRotation {
    /// X-axis rotation offset in radians.
    pub x_radians: f32,

    /// Z-axis rotation offset in radians.
    pub z_radians: f32,
}
