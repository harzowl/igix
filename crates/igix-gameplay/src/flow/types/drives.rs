//! Script-driven animation and conditional sound records.

use crate::player::WorldVector;

/// One 30 Hz target-handler dispatch emitted while an `AnimTask` advances.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimTaskDispatch {
    /// Dispatch count supplied to the target handler for this tick.
    pub dispatch_count: u64,

    /// 32-slot parameter block copied at this tick.
    pub parameters: Vec<f32>,
}

/// Current `AnimTask` parameter stream snapshot for a linked target task.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimTaskDrive {
    /// Script task id of the owning `AnimTask`.
    pub anim_task_id: i32,

    /// Linked target task id from the `TargetID` field.
    pub target_task_id: i32,

    /// Raw mission task index of the linked target, when resolved.
    pub target_raw_task_index: Option<usize>,

    /// Whether the task `Run` condition currently latches true.
    pub running: bool,

    /// Processed 30 Hz task tick count.
    pub tick: i64,

    /// Dispatch count supplied to the target handler on the latest update.
    pub dispatch_count: u64,

    /// Current 32-slot parameter block indexed by `AnimData` parameter code.
    pub parameters: Vec<f32>,

    /// Ordered dispatches emitted during the latest frame advance.
    pub dispatches: Vec<AnimTaskDispatch>,
}

/// Shared loaded sound identity and playback latch state for conditional sounds.
#[derive(Debug, Clone, PartialEq)]
pub struct ConditionalSoundPlayback {
    /// Loaded `SoundDef` definition or simple sample name.
    pub sound_name: String,

    /// Whether the sound uses the simple streaming path.
    pub simple: bool,

    /// Whether the condition latches playback only once.
    pub one_shot: bool,

    /// Whether the position is relative to the microphone.
    pub relative_to_microphone: bool,

    /// Whether playback has started since mission load or retry.
    pub started: bool,

    /// Whether the sound is currently marked playing.
    pub playing: bool,

    /// Monotonic start generation used to distinguish replay edges.
    pub generation: u64,
}

/// Current `ConditionalSound` condition latch and sound playback state.
#[derive(Debug, Clone, PartialEq)]
pub struct ConditionalSoundDrive {
    /// Shared playback identity and latch state.
    pub playback: ConditionalSoundPlayback,

    /// Script task id of the owning `ConditionalSound`.
    pub sound_task_id: i32,

    /// Current evaluated condition state (`isRun`).
    pub running: bool,

    /// Render-local authored emitter position.
    pub position: WorldVector,

    /// Engine placement route for authored offset handling.
    pub placement: crate::sound::SoundPlaybackPlacement,
}

/// Active rotation clock snapshot for one loaded rotating object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatingObjectClock {
    /// Raw mission task index owning the rotating object.
    pub raw_task_index: usize,

    /// Elapsed seconds accumulated while the object's On expression is active.
    pub active_seconds: f32,
}
