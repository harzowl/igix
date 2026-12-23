//! Fixed 32-voice audio mixer math and sound-definition envelope evaluation.

use std::collections::VecDeque;

use igix_formats_ilsf::{AdpcmDecodeState, IlsfError};

use crate::player::WorldVector;

/// Maximum concurrent retail software mixer voices.
///
/// Recovered engine constant from `InitializeDirectSound`/`GetSoundSlotCount`
/// (`SOUND_SLOT_CAPACITY` = 32), not a QVM-authored field.
pub const MAX_VOICES: usize = 32;

/// Minimum playback pitch multiplier.
///
/// Recovered engine clamp from `UpdateSoundInstanceSpatial`.
pub const MIN_PITCH: f32 = 0.5;

/// Maximum playback pitch multiplier.
///
/// Recovered engine clamp from `UpdateSoundInstanceSpatial`.
pub const MAX_PITCH: f32 = 2.0;

/// One queued sound request occupying a voice.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceRequest {
    /// Logical sound id or definition index.
    pub sound_id: i32,

    /// Base definition gain in 0..=1.
    pub base_gain: f32,

    /// Requested pitch multiplier before clamping.
    pub pitch: f32,

    /// Sample rate in Hz.
    pub sample_rate: u32,

    /// Whether playback loops.
    pub looping: bool,

    /// World sample position in metres.
    pub position: WorldVector,
}

/// Mixed per-voice output values for one audio update.
#[derive(Debug, Clone, PartialEq)]
pub struct MixedVoice {
    /// Source voice index.
    pub voice_index: usize,

    /// Final linear gain after distance and base gain.
    pub gain: f32,

    /// Lateral pan in -1..=1.
    pub pan: f32,

    /// Clamped pitch multiplier.
    pub pitch: f32,

    /// Final playback frequency in Hz.
    pub frequency: u32,

    /// Whether the voice loops.
    pub looping: bool,
}

/// Fixed-capacity 32-voice mixer that drops requests when full.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioMixer {
    /// Active voice requests in allocation order.
    pub voices: Vec<VoiceRequest>,
}

impl AudioMixer {
    /// Creates an empty mixer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Submits a voice request and returns false when all 32 slots are full.
    pub fn submit(&mut self, request: VoiceRequest) -> bool {
        if self.voices.len() >= MAX_VOICES {
            return false;
        }

        self.voices.push(request);

        true
    }

    /// Removes one voice by index while preserving remaining order.
    pub fn release(&mut self, index: usize) {
        if index < self.voices.len() {
            self.voices.remove(index);
        }
    }

    /// Mixes all active voices against one listener transform.
    pub fn mix(
        &self,
        listener_position: WorldVector,
        listener_right: WorldVector,
        min_distance: f32,
        max_distance: f32,
    ) -> Vec<MixedVoice> {
        self.voices
            .iter()
            .enumerate()
            .map(|(index, voice)| {
                let delta = voice.position.minus(listener_position);
                let distance = delta.length() as f32;
                let attenuation = distance_attenuation(distance, min_distance, max_distance);
                let pan = lateral_pan(delta, listener_right, min_distance, max_distance);
                let pitch = voice.pitch.clamp(MIN_PITCH, MAX_PITCH);
                let frequency = (voice.sample_rate as f32 * pitch).round() as u32;

                MixedVoice {
                    voice_index: index,
                    gain: (voice.base_gain.clamp(0.0, 1.0) * attenuation).clamp(0.0, 1.0),
                    pan,
                    pitch,
                    frequency,
                    looping: voice.looping,
                }
            })
            .collect()
    }
}

/// Computes recovered linear distance rolloff between authored min and max range.
///
/// Mirrors `UpdateSoundInstanceSpatial`: full volume up to `min_distance`,
/// linear fade to zero at `max_distance`, then silence beyond it.
#[must_use]
pub fn distance_attenuation(distance: f32, min_distance: f32, max_distance: f32) -> f32 {
    if distance <= min_distance {
        return 1.0;
    }

    if max_distance <= min_distance || distance >= max_distance {
        return 0.0;
    }

    (1.0 - (distance - min_distance) / (max_distance - min_distance)).clamp(0.0, 1.0)
}

/// Computes recovered lateral pan from listener right axis and source offset.
///
/// Mirrors `UpdateSoundInstanceSpatial`: the lateral projection is divided by
/// the sum of the authored min and max distances before clamping to `-1..=1`.
#[must_use]
pub fn lateral_pan(
    delta: WorldVector,
    listener_right: WorldVector,
    min_distance: f32,
    max_distance: f32,
) -> f32 {
    let denominator = min_distance + max_distance;

    if denominator <= 0.0 {
        return 0.0;
    }

    let lateral =
        delta.x * listener_right.x + delta.y * listener_right.y + delta.z * listener_right.z;

    (lateral as f32 / denominator).clamp(-1.0, 1.0)
}

/// Streaming ADPCM ring buffer with retail 4-second capacity and 90% prefill.
#[derive(Debug)]
pub struct StreamRing {
    /// Ring capacity in sample frames (four seconds at sample rate).
    pub capacity_frames: u32,

    /// Interleaved channel count.
    pub channels: u16,

    /// Target prefill frames (90 percent of capacity).
    pub prefill_frames: u32,

    /// Frames currently buffered for playback.
    pub buffered_frames: u32,

    /// Whether end-of-stream rewinds to the payload start.
    pub looping: bool,

    /// Decoded interleaved PCM frames buffered for playback.
    samples: VecDeque<i16>,

    /// Next undecoded source frame index in the payload.
    next_frame: u32,

    /// Decoder state reset on every loop rewind.
    decoder: AdpcmDecodeState,
}

#[bon::bon]
impl StreamRing {
    /// Creates an empty four-second ring buffer for one sample rate.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn open(sample_rate: u32, channels: u16, looping: bool) -> Result<Self, IlsfError> {
        let capacity_frames = sample_rate.saturating_mul(4);
        let prefill_frames = (capacity_frames.saturating_mul(9) / 10).max(1);

        Ok(Self {
            capacity_frames,
            channels,
            prefill_frames,
            buffered_frames: 0,
            looping,
            samples: VecDeque::new(),
            next_frame: 0,
            decoder: AdpcmDecodeState::new(channels)?,
        })
    }

    /// Decodes up to the 90 percent prefill target from a packed ADPCM payload.
    pub fn prefill(&mut self, payload: &[u8], frame_count: u32) -> Result<u32, IlsfError> {
        let target = self.prefill_frames.min(frame_count);

        self.refill_to(target, payload, frame_count)
    }

    /// Consumes frames and refills or rewinds at the loop boundary.
    pub fn consume(
        &mut self,
        frames: u32,
        payload: &[u8],
        frame_count: u32,
    ) -> Result<u32, IlsfError> {
        let consumed = frames.min(self.buffered_frames);
        let channels = usize::from(self.channels);
        let samples_to_remove = (consumed as usize).saturating_mul(channels);

        for _ in 0..samples_to_remove {
            self.samples.pop_front();
        }

        self.buffered_frames -= consumed;

        if self.buffered_frames < self.capacity_frames / 2 {
            let target = self.prefill_frames.min(frame_count);
            let _ = self.refill_to(target, payload, frame_count)?;
        }

        if self.buffered_frames == 0 && self.looping {
            self.reset_loop();
            self.prefill(payload, frame_count)?;
        }

        Ok(consumed)
    }

    /// Resets decoder predictor/index state and buffered PCM for a loop or restart.
    pub fn reset_loop(&mut self) {
        self.decoder.reset();
        self.samples.clear();
        self.next_frame = 0;
        self.buffered_frames = 0;
    }

    /// Decodes enough sequential frames to reach one target buffered count.
    fn refill_to(
        &mut self,
        target_frames: u32,
        payload: &[u8],
        frame_count: u32,
    ) -> Result<u32, IlsfError> {
        let wanted = target_frames.saturating_sub(self.buffered_frames);
        let decoded = self.decode_next(payload, frame_count, wanted as usize)?;
        let frames_decoded = (decoded.len() / usize::from(self.channels).max(1)) as u32;

        self.samples.extend(decoded);
        self.buffered_frames += frames_decoded;

        Ok(frames_decoded)
    }

    /// Decodes the next sequential source frames, rewinding decoder state across loops.
    fn decode_next(
        &mut self,
        payload: &[u8],
        frame_count: u32,
        mut wanted_frames: usize,
    ) -> Result<Vec<i16>, IlsfError> {
        let channels = usize::from(self.channels);
        let mut output = Vec::with_capacity(wanted_frames * channels);

        while wanted_frames > 0 {
            if self.next_frame >= frame_count {
                if self.looping {
                    self.reset_decoder_stream();
                } else {
                    break;
                }
            }

            let remaining_source = frame_count.saturating_sub(self.next_frame) as usize;
            let take = wanted_frames.min(remaining_source);

            if take == 0 {
                break;
            }

            let decoded_nibbles = u64::from(self.next_frame) * u64::from(self.channels);
            let byte_offset = decoded_nibbles.div_ceil(2) as usize;
            let slice = payload.get(byte_offset.min(payload.len())..).unwrap_or(&[]);
            let decoded = self.decoder.decode_frames(slice, take as u32)?;

            output.extend(decoded);
            self.next_frame = self.next_frame.saturating_add(take as u32);
            wanted_frames -= take;
        }

        Ok(output)
    }

    /// Resets only the sequential decoder state at a loop boundary.
    fn reset_decoder_stream(&mut self) {
        self.decoder.reset();
        self.next_frame = 0;
    }
}

/// Evaluates an 11-point linear envelope with clamped endpoints.
#[must_use]
pub fn evaluate_curve(points: &[f32], parameter: f32) -> f32 {
    if points.is_empty() {
        return 0.0;
    }

    if points.len() == 1 || parameter <= 0.0 {
        return points[0];
    }

    let last = points.len() - 1;

    if parameter >= 1.0 {
        return points[last];
    }

    let scaled = parameter * last as f32;
    let index = scaled.floor() as usize;
    let fraction = scaled - index as f32;

    points[index] + (points[index + 1] - points[index]) * fraction
}
