//! Typed AI script event ids and queued action records.

use crate::player::WorldVector;

/// Script-visible AI event family used to dispatch one mission AI handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiScriptEventType {
    /// Initial actor creation event.
    Create,

    /// Actor deletion event.
    Delete,

    /// Actor death event.
    Dead,

    /// Animation notification event.
    Animation,

    /// Idle dispatch event.
    Idle,

    /// Alert notification event.
    Alert,

    /// Alert response event.
    AlertResponse,

    /// Combat notification event.
    Combat,

    /// Alarm activation event.
    AlarmOn,

    /// Alarm deactivation event.
    AlarmOff,

    /// Walk stimulus event.
    Walk,

    /// Ground impact event.
    GroundImpact,

    /// Door stimulus event.
    Door,

    /// Fence stimulus event.
    Fence,

    /// Ladder stimulus event.
    Ladder,

    /// Damage notification event.
    TakingDamage,

    /// Gunshot heard event.
    Gunshot,

    /// Grenade thrown event.
    GrenadeThrown,

    /// Grenade landing event.
    GrenadeLand,

    /// Flashbang event.
    Flashbang,

    /// Missed gunshot event.
    GunshotMiss,

    /// Explosion event.
    Explosion,

    /// Enemy detection event.
    EnemyDetection,

    /// Friendly detection event.
    FriendlyDetection,
}

impl AiScriptEventType {
    /// Returns the recovered numeric event constant stored by AI scripts.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Create => 0,
            Self::Delete => 1,
            Self::Dead => 2,
            Self::Animation => 3,
            Self::Idle => 4,
            Self::Alert => 5,
            Self::AlertResponse => 6,
            Self::Combat => 7,
            Self::AlarmOn => 8,
            Self::AlarmOff => 9,
            Self::Walk => 10,
            Self::GroundImpact => 11,
            Self::Door => 12,
            Self::Fence => 13,
            Self::Ladder => 14,
            Self::TakingDamage => 15,
            Self::Gunshot => 16,
            Self::GrenadeThrown => 17,
            Self::GrenadeLand => 18,
            Self::Flashbang => 19,
            Self::GunshotMiss => 20,
            Self::Explosion => 21,
            Self::EnemyDetection => 22,
            Self::FriendlyDetection => 23,
        }
    }
}

/// Target selector for scripted fire orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiActionTarget {
    /// Fire toward one navigation graph node.
    Node {
        /// Navigation graph node identifier.
        node_id: i32,
    },

    /// Fire toward one referenced level task.
    Task {
        /// Referenced task identifier.
        task_id: i32,
    },
}

/// One scripted AI action queued by a recovered mission or common AI script.
#[derive(Debug, Clone, PartialEq)]
pub enum AiAction {
    /// Patrol at a graph node with a mode and caller extra value.
    Patrol {
        /// Navigation graph node identifier.
        node_id: i32,

        /// Patrol mode value passed by the script.
        mode: i32,

        /// Pushed-action extra value used for ordering and flag checks.
        extra: i32,
    },

    /// Enter the AI-type combat action with an extra value.
    Combat {
        /// Pushed-action extra value.
        extra: i32,
    },

    /// Enter the dead action with an extra value.
    Dead {
        /// Pushed-action extra value.
        extra: i32,
    },

    /// Fall flat for a scripted duration.
    FallFlat {
        /// Requested duration in seconds.
        duration_seconds: f32,

        /// Pushed-action extra value.
        extra: i32,

        /// Event position copied when the action was queued.
        event_position: WorldVector,
    },

    /// Move to or activate a referenced level task.
    Activate {
        /// Referenced task identifier.
        task_id: i32,

        /// Walk/run mode selector.
        run_mode: i32,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Move to a graph node in walk or run mode.
    MoveToNode {
        /// Navigation graph node identifier.
        node_id: i32,

        /// Whether the move uses run mode instead of walk mode.
        run: bool,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Fire at a graph node or task over scripted timing windows.
    FireAt {
        /// Node or task target selector.
        target: AiActionTarget,

        /// Aim delay converted to 30 Hz ticks.
        aim_ticks: i32,

        /// Fire-window duration converted to 30 Hz ticks.
        fire_ticks: i32,

        /// Script flag byte.
        flags: i32,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Play one character animation clip on the action channel.
    PlayAnimation {
        /// Numeric animation clip identifier.
        clip_id: i32,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Play a named sound at the actor position.
    PlaySound {
        /// Named sound definition.
        sound: String,

        /// Whether the sound lookup uses the global owner.
        global: i32,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Move toward the current event position.
    MoveToEvent {
        /// Walk/run mode selector.
        run_mode: i32,

        /// Pushed-action extra value.
        extra: i32,

        /// Event position copied when the action was queued.
        event_position: WorldVector,
    },

    /// Turn toward the current event position.
    LookAtEvent {
        /// Look tolerance or duration in seconds.
        angle_seconds: f32,

        /// Pushed-action extra value.
        extra: i32,

        /// Event position copied when the action was queued.
        event_position: WorldVector,
    },

    /// Hold a stunned action for a scripted duration.
    Stunned {
        /// Requested duration in seconds.
        duration_seconds: f32,

        /// Pushed-action extra value.
        extra: i32,
    },

    /// Kick the current event grenade.
    KickGrenade {
        /// Pushed-action extra value.
        extra: i32,
    },

    /// Run panicking away from the current event position.
    RunPanicking {
        /// Threshold value passed by the script.
        threshold: f32,

        /// Pushed-action extra value.
        extra: i32,

        /// Event position copied when the action was queued.
        event_position: WorldVector,
    },

    /// Idle or heading-control action.
    Idle {
        /// Pushed-action extra value.
        extra: i32,
    },

    /// Enter the combat-set state.
    SetCombat {
        /// Pushed-action extra value.
        extra: i32,
    },
}
