//! Shared AI perception, state and stimulus event types.

use crate::player::WorldVector;

/// One primary or secondary AI view cone with normal and alarm ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiViewCone {
    /// Half-angle of the vertical view cone in degrees.
    pub pitch_half_angle_degrees: f64,

    /// Half-angle of the horizontal view cone in degrees.
    pub yaw_half_angle_degrees: f64,

    /// Normal sight range in metres.
    pub normal_range: f64,

    /// Alarm-state sight range in metres.
    pub alarm_range: f64,
}

impl Default for AiViewCone {
    /// Returns recovered `InitializeHumanAiState` primary-cone defaults.
    ///
    /// Primary cone: 45 degree pitch half-angle, 50 degree yaw half-angle and
    /// 30 m normal/alarm range from the recovered AI initialization.
    fn default() -> Self {
        Self {
            pitch_half_angle_degrees: 45.0,
            yaw_half_angle_degrees: 50.0,
            normal_range: 30.0,
            alarm_range: 30.0,
        }
    }
}

/// Recovered primary and secondary AI view cones with normal and alarm limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiPerceptionViews {
    /// Primary view cone used for normal and alarm-state detection.
    pub primary: AiViewCone,

    /// Secondary extended view cone used alongside the primary cone.
    pub secondary: AiViewCone,
}

impl Default for AiPerceptionViews {
    /// Returns recovered `InitializeHumanAiState` primary and secondary defaults.
    fn default() -> Self {
        Self {
            primary: AiViewCone::default(),
            secondary: AiViewCone {
                pitch_half_angle_degrees: 45.0,
                yaw_half_angle_degrees: 80.0,
                normal_range: 10.0,
                alarm_range: 10.0,
            },
        }
    }
}

impl AiPerceptionViews {
    /// Returns the widest configured sight range across normal and alarm cones.
    #[must_use]
    pub fn max_sight_range(&self) -> f64 {
        self.primary
            .normal_range
            .max(self.primary.alarm_range)
            .max(self.secondary.normal_range)
            .max(self.secondary.alarm_range)
    }
}

/// Perception limits loaded from AI type and difficulty tables.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiPerception {
    /// Half-angle of the forward vision cone in degrees.
    pub cone_half_angle_degrees: f64,

    /// Maximum sight distance in metres.
    pub sight_range: f64,

    /// Hearing radius for noise events in metres.
    pub hearing_range: f64,

    /// Half-angle of the weapon firing cone in degrees.
    pub aim_tolerance_degrees: f64,
}

/// One potential hostile actor offered to an AI perception sweep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerceptionCandidate {
    /// Stable actor id reported when this candidate becomes the selected target.
    pub id: i32,

    /// Script team identifier rejected when it matches the observer team.
    pub team: i32,

    /// Whether the candidate currently has an unobstructed line of sight.
    pub has_line_of_sight: bool,

    /// Render-local actor position in metres.
    pub position: WorldVector,
}

/// AI behaviour state values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAgentState {
    /// Idle without current target.
    Idle,

    /// Following patrol commands.
    Patrol,

    /// Alert and investigating a stimulus.
    Alert,

    /// Engaged with a target.
    Engage,

    /// Dead and inactive.
    Dead,
}

/// Script/event inputs delivered to one AI agent.
#[derive(Debug, Clone, PartialEq)]
pub enum AiEvent {
    /// Noise stimulus at a world position.
    Noise {
        /// Stimulus world position.
        position: WorldVector,

        /// Audible radius in metres.
        radius: f64,
    },

    /// Gunshot stimulus at a world position with the weapon's loaded detection radius.
    Gunshot {
        /// Shooter world position.
        position: WorldVector,

        /// Detection-event radius in metres.
        radius: f64,
    },

    /// Damage stimulus from an attacker.
    Damage {
        /// Damage amount received.
        amount: f32,

        /// Attacker actor id.
        attacker_id: i32,
    },

    /// Alarm state change.
    Alarm {
        /// Whether alarm became active.
        active: bool,
    },

    /// Patrol waypoint command sequence.
    Patrol {
        /// Waypoint indices or node ids in command order.
        nodes: Vec<i32>,
    },

    /// Kill notification.
    Dead,
}

/// Eased evasive combat action selected from authored profile probabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiEvasiveAction {
    /// No active evasive action.
    #[default]
    None,

    /// Standing side-roll movement.
    StandSideRoll,

    /// Kneeling side-roll movement.
    KneelSideRoll,

    /// Standing lie-down action.
    StandLieDown,

    /// Kneeling lie-down action.
    KneelLieDown,
}

impl AiEvasiveAction {
    /// Reports whether this evasive action changes the cover destination.
    #[must_use]
    pub fn moves(self) -> bool {
        matches!(self, Self::StandSideRoll | Self::KneelSideRoll)
    }
}
