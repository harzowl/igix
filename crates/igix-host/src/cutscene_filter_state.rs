//! Per-keyframe cutscene camera-filter animation and line-table state.

use bevy::image::Image;
use bevy::prelude::Resource;
use igix_gameplay::flow::{CutsceneCameraPose, CutsceneFilterMode};
use igix_gameplay::random::PseudoRandomState;

use crate::cutscene_filter_line::{LineTableState, build_line_table, camera_filter_random};

/// Reference camera-filter mode update rate in hertz.
pub(crate) const FILTER_UPDATE_HZ: f64 = 30.0;

/// Band filter block counter wrap limit from the reference task.
const BAND_COUNTER_LIMIT: u32 = 60;

/// Band filter delay counter limit before noise bursts regenerate.
const BAND_DELAY_LIMIT: u32 = 90;

/// Band filter noise decay per update tick.
const BAND_NOISE_DECAY: f32 = 4.0 / BAND_COUNTER_LIMIT as f32;

/// Per-keyframe band-filter animation state mirroring the reference task slots.
#[derive(Debug, Resource)]
pub(crate) struct CutsceneFilterAnimation {
    /// Active camera keyframe index owning the current filter task.
    entry: Option<usize>,

    /// Last simulated 30 Hz tick.
    last_tick: u64,

    /// Incrementing band counter that triggers half-step staggering after 45.
    band_counter: u32,

    /// Random delay counter until the next noise burst.
    delay_counter: u32,

    /// Authored QVM noise maximum captured when the task was created.
    noise_max: f32,

    /// Current decaying noise offset used to select darkened texels.
    noise_offset: f32,

    /// Deterministic pseudo-random generator state.
    rng: u32,

    /// Shared camera-filter PRNG used by line streak generation.
    line_random: PseudoRandomState,

    /// Current line-filter row count for the shader.
    line_rows: u32,

    /// Current normalized line streak alpha.
    line_alpha: f32,

    /// Current line row spacing in physical pixels.
    line_spacing: f32,
}

impl Default for CutsceneFilterAnimation {
    fn default() -> Self {
        Self {
            entry: None,
            last_tick: 0,
            band_counter: 0,
            delay_counter: BAND_DELAY_LIMIT,
            noise_max: 0.0,
            noise_offset: 0.0,
            rng: 0,
            line_random: camera_filter_random(),
            line_rows: 0,
            line_alpha: 0.0,
            line_spacing: 0.0,
        }
    }
}

impl CutsceneFilterAnimation {
    /// Clears all per-task animation state while preserving the shared PRNG.
    pub(crate) fn reset(&mut self) {
        self.entry = None;
        self.last_tick = 0;
        self.band_counter = 0;
        self.delay_counter = BAND_DELAY_LIMIT;
        self.noise_max = 0.0;
        self.noise_offset = 0.0;
        self.line_rows = 0;
        self.line_alpha = 0.0;
        self.line_spacing = 0.0;
    }

    /// Advances animation state for the active camera keyframe up to one tick.
    pub(crate) fn advance_for_pose(&mut self, pose: &CutsceneCameraPose, tick: u64) {
        if !matches!(
            pose.filter_mode,
            CutsceneFilterMode::Band | CutsceneFilterMode::BandUpdate
        ) {
            self.reset();

            return;
        }

        if self.entry != Some(pose.camera_keyframe_index) || tick < self.last_tick {
            self.reset();
            self.entry = Some(pose.camera_keyframe_index);
            self.last_tick = tick;
            self.noise_max = (pose.noise as f32).clamp(0.0, 1.0);
            self.rng = 0xa341_316c ^ (pose.camera_keyframe_index as u32).wrapping_mul(2654435761);
        }

        let steps = tick.saturating_sub(self.last_tick);

        for _ in 0..steps {
            self.step();
        }

        self.last_tick = tick;
    }

    /// Generates the line streak table for one frame using the shared PRNG.
    pub(crate) fn build_line_frame(
        &mut self,
        noise: f32,
        display_width: f32,
        display_height: f32,
        image: &mut Image,
    ) -> LineTableState {
        build_line_table(
            noise,
            display_width,
            display_height,
            &mut self.line_random,
            image,
        )
    }

    /// Stores the generated line table layout for uniform upload.
    pub(crate) fn set_line_state(&mut self, state: LineTableState) {
        self.line_rows = state.rows;
        self.line_alpha = state.alpha;
        self.line_spacing = state.spacing;
    }

    /// Returns the generated line row count.
    pub(crate) fn line_rows(&self) -> u32 {
        self.line_rows
    }

    /// Returns the normalized line streak alpha.
    pub(crate) fn line_alpha(&self) -> f32 {
        self.line_alpha
    }

    /// Returns the generated line row spacing in physical pixels.
    pub(crate) fn line_spacing(&self) -> f32 {
        self.line_spacing
    }

    /// Returns the current decaying noise offset.
    pub(crate) fn noise_offset(&self) -> f32 {
        self.noise_offset
    }

    /// Returns the zero-to-sixty counter that controls band staggering.
    pub(crate) fn band_counter(&self) -> u32 {
        self.band_counter
    }

    /// Mirrors one reference band-filter slot-one update.
    fn step(&mut self) {
        let value = -self.noise_offset;

        if value <= -BAND_NOISE_DECAY {
            self.noise_offset -= BAND_NOISE_DECAY;
        } else {
            self.noise_offset = 0.0;
        }

        if self.band_counter < BAND_COUNTER_LIMIT {
            self.band_counter += 1;
        } else {
            self.band_counter = 0;
        }

        if self.delay_counter < BAND_DELAY_LIMIT {
            self.delay_counter += 1;

            return;
        }

        let delay = self.next_random() * BAND_DELAY_LIMIT as f32 * 0.7;
        self.delay_counter = (delay + 0.5) as u32;
        self.noise_offset = self.next_random() * self.noise_max;
    }

    /// Advances the deterministic xorshift state and returns zero..one.
    fn next_random(&mut self) -> f32 {
        let mut value = self.rng;

        if value == 0 {
            value = 0x9e37_79b9;
        }

        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.rng = value;

        (value >> 8) as f32 / 16_777_216.0
    }
}

/// Converts pose time to the reference 30 Hz filter task tick.
pub(crate) fn playback_tick(playback_seconds: f64) -> u64 {
    ((playback_seconds.max(0.0) * FILTER_UPDATE_HZ) + 1.0e-6).floor() as u64
}
