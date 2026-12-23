//! Per-keyframe cutscene camera-filter animation and line-table state.

use bevy::image::Image;
use bevy::prelude::Resource;
use igix_gameplay::flow::{CutsceneCameraPose, CutsceneFilterMode};
use igix_gameplay::random::PseudoRandomState;

use crate::cutscene_filter_line::{CameraFilterRandom, LineTableState};

/// Reference camera-filter mode update rate in hertz.
pub(crate) const FILTER_UPDATE_HZ: f64 = 30.0;

/// Handicam battery level threshold under which the indicator stays hidden.
pub(crate) const HANDICAM_BATTERY_VISIBLE_THRESHOLD: f32 = 0.75;

/// Handicam battery level at which the indicator blink cycle restarts.
pub(crate) const HANDICAM_BATTERY_CYCLE_SECONDS: f32 = 1.5;

/// Band filter block counter wrap limit from the reference task.
const BAND_COUNTER_LIMIT: u32 = 60;

/// Band filter delay counter limit before noise bursts regenerate.
const BAND_DELAY_LIMIT: u32 = 90;

/// Band filter noise decay per update tick.
const BAND_NOISE_DECAY: f32 = 4.0 / BAND_COUNTER_LIMIT as f32;

/// Active keyframe task identity and simulated tick bookkeeping.
#[derive(Debug, Default)]
struct FilterTaskKey {
    /// Active camera keyframe index owning the current filter task.
    entry: Option<usize>,

    /// Active filter mode owning the current task animation state.
    active_mode: Option<CutsceneFilterMode>,

    /// Last simulated 30 Hz tick.
    last_tick: u64,
}

/// Handicam battery blink clock integrated from pose playback time.
#[derive(Debug, Default)]
struct HandicamBlinkState {
    /// Handicam battery blink level in seconds on the task-local clock.
    battery_level: f32,

    /// Last pose playback time used to integrate the handicam battery clock.
    last_playback_seconds: Option<f64>,
}

impl HandicamBlinkState {
    /// Prepares the blink task clock for one new keyframe.
    fn start_task(&mut self, playback_seconds: f64) {
        self.battery_level = 0.0;
        self.last_playback_seconds = Some(playback_seconds);
    }

    /// Advances the task-local blink clock and restarts its cycle past the limit.
    fn advance_to(&mut self, playback_seconds: f64) {
        let elapsed =
            self.last_playback_seconds
                .map_or(0.0, |previous| (playback_seconds - previous).max(0.0)) as f32;

        self.last_playback_seconds = Some(playback_seconds);
        self.battery_level += elapsed;

        if self.battery_level > HANDICAM_BATTERY_CYCLE_SECONDS {
            self.battery_level = 0.0;
        }
    }
}

/// Band-filter per-task noise and counter state.
#[derive(Debug)]
struct BandAnimationState {
    /// Incrementing band counter that triggers half-step staggering after 45.
    counter: u32,

    /// Random delay counter until the next noise burst.
    delay_counter: u32,

    /// Deterministic pseudo-random generator state.
    rng: u32,

    /// Authored QVM noise maximum captured when the task was created.
    noise_max: f32,

    /// Current decaying noise offset used to select darkened texels.
    noise_offset: f32,
}

impl Default for BandAnimationState {
    fn default() -> Self {
        Self {
            counter: 0,
            delay_counter: BAND_DELAY_LIMIT,
            rng: 0,
            noise_max: 0.0,
            noise_offset: 0.0,
        }
    }
}

/// Line-filter streak table layout and shared PRNG state.
#[derive(Debug)]
struct LineFilterState {
    /// Shared camera-filter PRNG used by line streak generation.
    random: PseudoRandomState,

    /// Current line-filter row count for the shader.
    rows: u32,

    /// Current normalized line streak alpha.
    alpha: f32,

    /// Current line row spacing in physical pixels.
    spacing: f32,
}

impl Default for LineFilterState {
    fn default() -> Self {
        Self {
            random: PseudoRandomState::camera_filter(),
            rows: 0,
            alpha: 0.0,
            spacing: 0.0,
        }
    }
}

impl LineFilterState {
    /// Clears generated streak layout while preserving the shared PRNG.
    fn reset_layout(&mut self) {
        self.rows = 0;
        self.alpha = 0.0;
        self.spacing = 0.0;
    }
}

/// Per-keyframe band, handicam and line-filter animation state.
#[derive(Debug, Resource)]
pub(crate) struct CutsceneFilterAnimation {
    /// Current keyframe task identity and tick.
    task: FilterTaskKey,

    /// Handicam battery blink clock and reset state.
    handicam: HandicamBlinkState,

    /// Band filter counters and noise decay state.
    band: BandAnimationState,

    /// Line filter streak layout and PRNG state.
    line: LineFilterState,
}

impl Default for CutsceneFilterAnimation {
    fn default() -> Self {
        Self {
            task: FilterTaskKey::default(),
            handicam: HandicamBlinkState::default(),
            band: BandAnimationState::default(),
            line: LineFilterState::default(),
        }
    }
}

impl CutsceneFilterAnimation {
    /// Clears all per-task animation state while preserving the shared PRNG.
    pub(crate) fn reset(&mut self) {
        self.task = FilterTaskKey::default();
        self.handicam = HandicamBlinkState::default();
        self.band = BandAnimationState::default();
        self.line.reset_layout();
    }

    /// Advances animation state for the active camera keyframe up to one tick.
    pub(crate) fn advance_for_pose(&mut self, pose: &CutsceneCameraPose, tick: u64) {
        match pose.filter_mode {
            CutsceneFilterMode::Band | CutsceneFilterMode::BandUpdate => {
                self.advance_band(pose, tick);
            }
            CutsceneFilterMode::Handicam => self.advance_handicam(pose, tick),
            CutsceneFilterMode::None | CutsceneFilterMode::Line => self.reset(),
        }
    }

    /// Advances the band task's per-keyframe counters and noise decay.
    fn advance_band(&mut self, pose: &CutsceneCameraPose, tick: u64) {
        let new_task = self.task.entry != Some(pose.camera_keyframe_index)
            || self.task.active_mode != Some(pose.filter_mode)
            || tick < self.task.last_tick;

        if new_task {
            self.reset();
            self.task.entry = Some(pose.camera_keyframe_index);
            self.task.active_mode = Some(pose.filter_mode);
            self.band.noise_max = (pose.effects.noise as f32).clamp(0.0, 1.0);
            self.band.rng =
                0xa341_316c ^ (pose.camera_keyframe_index as u32).wrapping_mul(2654435761);
        }

        let steps = tick.saturating_sub(self.task.last_tick);

        for _ in 0..steps {
            self.step();
        }

        self.task.last_tick = tick;
    }

    /// Advances the handicam task's battery blink clock.
    fn advance_handicam(&mut self, pose: &CutsceneCameraPose, tick: u64) {
        let playback_seconds = pose.playback_seconds.max(0.0);
        let new_task = self.task.entry != Some(pose.camera_keyframe_index)
            || self.task.active_mode != Some(pose.filter_mode)
            || self
                .handicam
                .last_playback_seconds
                .is_some_and(|previous| playback_seconds < previous);

        if new_task {
            self.reset();
            self.task.entry = Some(pose.camera_keyframe_index);
            self.task.active_mode = Some(pose.filter_mode);
            self.handicam.start_task(playback_seconds);
        } else {
            self.handicam.advance_to(playback_seconds);
        }

        self.task.last_tick = tick;
    }

    /// Returns whether the handicam battery indicator is currently visible.
    pub(crate) fn handicam_battery_visible(&self) -> bool {
        self.handicam.battery_level >= HANDICAM_BATTERY_VISIBLE_THRESHOLD
    }

    /// Generates the line streak table for one frame using the shared PRNG.
    pub(crate) fn build_line_frame(
        &mut self,
        noise: f32,
        display_width: f32,
        display_height: f32,
        image: &mut Image,
    ) -> LineTableState {
        LineTableState::build(
            noise,
            display_width,
            display_height,
            &mut self.line.random,
            image,
        )
    }

    /// Stores the generated line table layout for uniform upload.
    pub(crate) fn set_line_state(&mut self, state: LineTableState) {
        self.line.rows = state.rows;
        self.line.alpha = state.alpha;
        self.line.spacing = state.spacing;
    }

    /// Returns the generated line row count.
    pub(crate) fn line_rows(&self) -> u32 {
        self.line.rows
    }

    /// Returns the normalized line streak alpha.
    pub(crate) fn line_alpha(&self) -> f32 {
        self.line.alpha
    }

    /// Returns the generated line row spacing in physical pixels.
    pub(crate) fn line_spacing(&self) -> f32 {
        self.line.spacing
    }

    /// Returns the current decaying noise offset.
    pub(crate) fn noise_offset(&self) -> f32 {
        self.band.noise_offset
    }

    /// Returns the zero-to-sixty counter that controls band staggering.
    pub(crate) fn band_counter(&self) -> u32 {
        self.band.counter
    }

    /// Mirrors one reference band-filter slot-one update.
    fn step(&mut self) {
        let value = -self.band.noise_offset;

        if value <= -BAND_NOISE_DECAY {
            self.band.noise_offset -= BAND_NOISE_DECAY;
        } else {
            self.band.noise_offset = 0.0;
        }

        if self.band.counter < BAND_COUNTER_LIMIT {
            self.band.counter += 1;
        } else {
            self.band.counter = 0;
        }

        if self.band.delay_counter < BAND_DELAY_LIMIT {
            self.band.delay_counter += 1;

            return;
        }

        let delay = self.next_random() * BAND_DELAY_LIMIT as f32 * 0.7;

        self.band.delay_counter = (delay + 0.5) as u32;
        self.band.noise_offset = self.next_random() * self.band.noise_max;
    }

    /// Advances the deterministic xorshift state and returns zero..one.
    fn next_random(&mut self) -> f32 {
        let mut value = self.band.rng;

        if value == 0 {
            value = 0x9e37_79b9;
        }

        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.band.rng = value;

        (value >> 8) as f32 / 16_777_216.0
    }
}

/// Converts pose time to the reference 30 Hz filter task tick.
pub(crate) fn playback_tick(playback_seconds: f64) -> u64 {
    ((playback_seconds.max(0.0) * FILTER_UPDATE_HZ) + 1.0e-6).floor() as u64
}
