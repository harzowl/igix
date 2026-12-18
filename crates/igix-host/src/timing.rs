//! Smoothed frame-time and frames-per-second tracking for the HUD.

/// Weight applied to each new frame sample in the exponential average.
const SMOOTHING_ALPHA: f32 = 0.1;

/// Exponentially smoothed frame timing updated from real frame delta.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FrameTiming {
    /// Smoothed frame duration in seconds, or zero before the first sample.
    smoothed_seconds: f32,

    /// Reciprocal of the smoothed duration.
    fps: f32,

    /// Whether at least one valid frame delta has been sampled.
    initialized: bool,
}

impl FrameTiming {
    /// Creates timing state before the first frame arrives.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds one frame delta and refreshes the smoothed duration and FPS.
    pub(crate) fn sample(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        if self.initialized {
            self.smoothed_seconds += (delta_seconds - self.smoothed_seconds) * SMOOTHING_ALPHA;
        } else {
            self.smoothed_seconds = delta_seconds;
            self.initialized = true;
        }

        if self.smoothed_seconds > 0.0 {
            self.fps = self.smoothed_seconds.recip();
        } else {
            self.fps = 0.0;
        }
    }

    /// Returns the smoothed frame duration in seconds.
    pub(crate) fn frame_time_seconds(&self) -> f32 {
        self.smoothed_seconds
    }

    /// Returns the smoothed frames per second.
    pub(crate) fn frames_per_second(&self) -> f32 {
        self.fps
    }
}
