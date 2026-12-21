//! Animation timing, action channels, clip events and mechanism state machines.

/// Number of AI action channels in the recovered actor state tables.
pub const ACTION_CHANNEL_COUNT: usize = 10;

/// Fixed logic tick in the 4800 units/second animation time base.
const TICK_UNITS: u64 = 160;

/// One active clip on an action channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionChannel {
    /// Currently playing clip id, or `-1` when idle.
    pub clip_id: i32,

    /// Remaining clip time in 4800 Hz units.
    pub remaining_units: u64,

    /// Total clip duration in 4800 Hz units.
    pub duration_units: u64,

    /// Blend weight in 0..=1 during six-tick transitions.
    pub blend_weight: f32,
}

impl ActionChannel {
    /// Creates an idle channel.
    fn idle() -> Self {
        Self {
            clip_id: -1,
            remaining_units: 0,
            duration_units: 0,
            blend_weight: 1.0,
        }
    }
}

/// 30 Hz animation runtime with ten action channels and clip event dispatch.
pub struct AnimationRuntime {
    /// Ten action channels indexed by AI animation channel.
    pub channels: Vec<ActionChannel>,

    /// Emitted completed clip ids for this tick.
    events: Vec<i32>,
}

impl AnimationRuntime {
    /// Creates an idle animation runtime.
    #[must_use]
    pub fn new() -> Self {
        Self {
            channels: vec![ActionChannel::idle(); ACTION_CHANNEL_COUNT],
            events: Vec::new(),
        }
    }

    /// Starts a clip on one channel using duration in 4800 Hz units.
    pub fn play(&mut self, channel: usize, clip_id: i32, duration_units: u64) {
        if let Some(slot) = self.channels.get_mut(channel) {
            slot.clip_id = clip_id;
            slot.remaining_units = duration_units;
            slot.duration_units = duration_units.max(1);
            slot.blend_weight = 0.0;
        }
    }

    /// Advances all channels by one 30 Hz tick.
    pub fn step(&mut self) -> Vec<i32> {
        self.events.clear();

        for channel in &mut self.channels {
            if channel.clip_id >= 0 && channel.remaining_units > 0 {
                channel.remaining_units = channel.remaining_units.saturating_sub(TICK_UNITS);
                channel.blend_weight = (channel.blend_weight + 1.0 / 6.0).min(1.0);

                if channel.remaining_units == 0 {
                    self.events.push(channel.clip_id);
                    channel.clip_id = -1;
                }
            }
        }

        self.events.clone()
    }
}

impl Default for AnimationRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Mechanism families driven by mission task state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechanismKind {
    /// Door or gate interpolation.
    Door,

    /// Switch model/state selector.
    Switch,

    /// Elevator vertical motion.
    Elevator,

    /// Continuous rotating object.
    Rotating,

    /// Destructible object state swap.
    Destructible,
}

/// Mechanism motion and lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechanismState {
    /// Closed/idle.
    Closed,

    /// Opening/moving toward open.
    Opening,

    /// Open/active.
    Open,

    /// Closing/moving toward closed.
    Closing,

    /// Terminal state after destructible trigger; reset never leaves it.
    Destroyed,
}

/// Data-driven mechanism interpolation state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Mechanism {
    /// Mission task identifier.
    pub task_id: i32,

    /// Normalized progress in 0..=1.
    pub progress: f32,

    /// Progress delta per 30 Hz tick.
    pub step_delta: f32,

    /// Mechanism family.
    pub kind: MechanismKind,

    /// Current lifecycle state derived from triggers and interpolation.
    pub state: MechanismState,
}

#[bon::bon]
impl Mechanism {
    /// Creates a closed mechanism with one-tick-safe interpolation delta.
    #[must_use]
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn closed(task_id: i32, kind: MechanismKind, step_delta: f32) -> Self {
        Self {
            task_id,
            progress: 0.0,
            step_delta: step_delta.max(0.001),
            kind,
            state: MechanismState::Closed,
        }
    }

    /// Applies an open/close trigger or destruction state.
    pub fn trigger(&mut self, open: bool) {
        self.state = match (self.kind, open, self.state) {
            (_, _, MechanismState::Destroyed) => MechanismState::Destroyed,
            (MechanismKind::Destructible, true, _) => MechanismState::Destroyed,
            (_, true, MechanismState::Closed | MechanismState::Closing) => MechanismState::Opening,
            (_, false, MechanismState::Open | MechanismState::Opening) => MechanismState::Closing,
            _ => self.state,
        };
    }

    /// Advances interpolation one tick and returns normalized progress.
    pub fn step(&mut self) -> f32 {
        match self.state {
            MechanismState::Opening => {
                self.progress = (self.progress + self.step_delta).min(1.0);

                if self.progress >= 1.0 {
                    self.state = MechanismState::Open;
                }
            }
            MechanismState::Closing => {
                self.progress = (self.progress - self.step_delta).max(0.0);

                if self.progress <= 0.0 {
                    self.state = MechanismState::Closed;
                }
            }
            MechanismState::Destroyed => self.progress = 1.0,
            _ => {}
        }

        self.progress
    }
}
