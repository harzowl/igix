//! Pure PCM sample conversion, spatial voice mixing and music gating.

use std::sync::Arc;

use igix_formats_ilsf::IlsfSample;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{distance_attenuation, lateral_pan};
use igix_gameplay::{SoundChannel, SoundPlaybackRequest};

use super::output::OUTPUT_SAMPLE_RATE;

/// Maximum mixed frames generated for one game update.
pub(crate) const MAX_MIX_FRAMES: usize = 4_410;

/// One decoded stereo PCM frame read from a host output sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StereoSample {
    /// Left-channel signed 16-bit PCM value at the host output sample rate.
    left: i16,

    /// Right-channel signed 16-bit PCM value at the host output sample rate.
    right: i16,
}

/// One mixed stereo output frame before conversion to signed 16-bit PCM.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StereoFrame {
    /// Left-channel mixed sample before conversion to signed 16-bit PCM.
    left: f32,

    /// Right-channel mixed sample before conversion to signed 16-bit PCM.
    right: f32,
}

/// Left and right linear channel gains applied to one spatial voice frame.
#[derive(Debug, Clone, Copy)]
struct StereoGain {
    /// Linear multiplier applied to the left-channel sample.
    left: f32,

    /// Linear multiplier applied to the right-channel sample.
    right: f32,
}

/// Decoded stereo sample resampled to the host output format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecodedSample {
    /// Interleaved stereo signed 16-bit PCM at `OUTPUT_SAMPLE_RATE`.
    pcm: Vec<i16>,

    /// Frame count in `pcm`.
    frames: usize,
}

impl DecodedSample {
    /// Parses ILSF bytes and resamples them into host stereo output PCM.
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let sample = IlsfSample::parse(bytes).ok()?;
        let pcm = sample.decode_pcm().ok()?;

        Self::resample(&pcm, sample.sample_rate(), usize::from(sample.channels()))
    }

    /// Resamples interleaved source PCM into stereo `OUTPUT_SAMPLE_RATE`.
    pub(crate) fn resample(pcm: &[i16], sample_rate: u32, channels: usize) -> Option<Self> {
        if pcm.is_empty() || sample_rate == 0 || !(1..=2).contains(&channels) {
            return None;
        }

        let source_frames = pcm.len() / channels;

        if source_frames == 0 {
            return None;
        }

        let output_frames = ((source_frames as u64 * u64::from(OUTPUT_SAMPLE_RATE))
            / u64::from(sample_rate))
        .max(1) as usize;
        let mut stereo = Vec::with_capacity(output_frames * 2);

        for frame in 0..output_frames {
            let position = frame as f64 * f64::from(sample_rate) / f64::from(OUTPUT_SAMPLE_RATE);
            let first = (position.floor() as usize).min(source_frames - 1);
            let next = (first + 1).min(source_frames - 1);
            let fraction = position - first as f64;

            if channels == 1 {
                let value = to_i16(sample_at(pcm, first, next, 1, 0, fraction));

                stereo.push(value);
                stereo.push(value);
            } else {
                let left = to_i16(sample_at(pcm, first, next, 2, 0, fraction));
                let right = to_i16(sample_at(pcm, first, next, 2, 1, fraction));

                stereo.push(left);
                stereo.push(right);
            }
        }

        let frames = stereo.len() / 2;

        Some(Self {
            pcm: stereo,
            frames,
        })
    }

    /// Builds a decoded sample from stereo host-rate PCM for tests.
    #[cfg(test)]
    pub(crate) fn from_stereo_pcm(pcm: Vec<i16>) -> Self {
        let frames = pcm.len() / 2;

        Self { pcm, frames }
    }

    /// Borrows host-rate stereo PCM for test assertions.
    #[cfg(test)]
    pub(crate) fn pcm_for_test(&self) -> &[i16] {
        &self.pcm
    }

    /// Returns the number of stereo frames.
    pub(crate) fn frames(&self) -> usize {
        self.frames
    }

    /// Returns one stereo frame sample or zeros past the end.
    fn sample(&self, frame: usize) -> StereoSample {
        if frame * 2 + 1 >= self.pcm.len() {
            return StereoSample { left: 0, right: 0 };
        }

        StereoSample {
            left: self.pcm[frame * 2],
            right: self.pcm[frame * 2 + 1],
        }
    }
}

/// One mixed conditional sound voice.
#[derive(Debug, Clone)]
pub(crate) struct HostVoice {
    /// Owning script task id.
    pub(crate) source_task_id: i32,

    /// Leaf index within a sound group.
    pub(crate) leaf_index: usize,

    /// Task playback start generation.
    pub(crate) generation: u64,

    /// Resolved stereo sample when loading succeeded.
    pub(crate) sample: Option<Arc<DecodedSample>>,

    /// Current fractional sample frame cursor.
    pub(crate) cursor: f64,

    /// Maximum played frame count derived from authored duration.
    pub(crate) limit_frames: Option<usize>,

    /// Whether this voice has finished normally.
    pub(crate) finished: bool,

    /// Current playback controls updated from each request.
    gain: VoiceGain,
}

/// Spatial and looping request controls for one active voice.
#[derive(Debug, Clone, Copy)]
struct VoiceGain {
    /// Render-local emitter position.
    position: WorldVector,

    /// Logical channel selecting speech or effect profile gain.
    channel: SoundChannel,

    /// Base linear gain in 0..=1.
    volume: f32,

    /// Playback pitch multiplier in 0.5..=2.0.
    pitch: f32,

    /// Minimum audible distance in metres.
    min_distance: f32,

    /// Maximum audible distance in metres.
    max_distance: f32,

    /// Whether playback loops.
    looping: bool,

    /// Whether listener-relative non-spatial playback is used.
    relative: bool,
}

impl HostVoice {
    /// Creates a voice snapshot for one resolved gameplay request and sample.
    pub(crate) fn new(request: &SoundPlaybackRequest, sample: Option<Arc<DecodedSample>>) -> Self {
        let finished = sample.is_none();

        Self {
            source_task_id: request.source_task_id,
            leaf_index: request.leaf_index,
            generation: request.generation,
            sample,
            cursor: 0.0,
            limit_frames: duration_limit_frames(request),
            finished,
            gain: VoiceGain::from_request(request),
        }
    }

    /// Updates mutable request fields without restarting playback.
    pub(crate) fn update_from(&mut self, request: &SoundPlaybackRequest) {
        self.gain = VoiceGain::from_request(request);
    }

    /// Advances and mixes one stereo frame, returning zero after completion.
    fn next_frame(
        &mut self,
        listener: WorldVector,
        listener_right: WorldVector,
        sfx_volume: f32,
        speech_gain: Option<f32>,
    ) -> StereoFrame {
        if self.finished {
            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        }

        let Some(sample) = self.sample.as_ref() else {
            self.finished = true;

            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        };
        let total_frames = sample.frames();

        if total_frames == 0 {
            self.finished = true;

            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        }

        let cursor_frame = self.cursor.floor() as usize;

        if cursor_frame >= total_frames {
            if self.gain.looping && self.within_limit(cursor_frame) {
                self.cursor = self.cursor.rem_euclid(total_frames as f64);
            } else {
                self.finished = true;

                return StereoFrame {
                    left: 0.0,
                    right: 0.0,
                };
            }
        }

        if !self.within_limit(self.cursor.floor() as usize) {
            self.finished = true;

            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        }

        let base = self.cursor.floor() as usize;
        let next = if self.gain.looping {
            (base + 1) % total_frames
        } else {
            (base + 1).min(total_frames - 1)
        };
        let fraction = (self.cursor - base as f64) as f32;
        let first = sample.sample(base);
        let second = sample.sample(next);
        let left = first.left as f32 + (second.left as f32 - first.left as f32) * fraction;
        let right = first.right as f32 + (second.right as f32 - first.right as f32) * fraction;
        let gain = self
            .gain
            .channel_gains(listener, listener_right, sfx_volume, speech_gain);

        self.cursor += f64::from(self.gain.pitch);

        StereoFrame {
            left: left / 32768.0 * gain.left,
            right: right / 32768.0 * gain.right,
        }
    }

    /// Reports whether the frame cursor remains within the authored duration.
    fn within_limit(&self, cursor: usize) -> bool {
        self.limit_frames.is_none_or(|limit| cursor < limit)
    }
}

impl VoiceGain {
    /// Captures spatial, gain and looping controls from one request snapshot.
    fn from_request(request: &SoundPlaybackRequest) -> Self {
        Self {
            position: request.spatial.position,
            channel: request.mix.channel,
            volume: request.mix.volume,
            pitch: request.mix.pitch.clamp(0.5, 2.0),
            min_distance: request.spatial.min_distance,
            max_distance: request.spatial.max_distance,
            looping: request.spatial.looping,
            relative: request.spatial.relative_to_microphone || request.spatial.simple,
        }
    }

    /// Computes left and right gain including distance rolloff and panning.
    fn channel_gains(
        &self,
        listener: WorldVector,
        listener_right: WorldVector,
        sfx_volume: f32,
        speech_gain: Option<f32>,
    ) -> StereoGain {
        let channel_gain = match self.channel {
            SoundChannel::Speech => speech_gain.unwrap_or(0.0),
            SoundChannel::Effects => sfx_volume,
        };
        let base = self.volume.clamp(0.0, 1.0) * channel_gain;

        if self.relative {
            return StereoGain {
                left: base,
                right: base,
            };
        }

        let delta = self.position.minus(listener);
        let distance = delta.length() as f32;
        let attenuation = distance_attenuation(distance, self.min_distance, self.max_distance);
        let pan = lateral_pan(delta, listener_right, self.min_distance, self.max_distance);
        let gain = (base * attenuation).clamp(0.0, 1.0);
        let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
        let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };

        StereoGain {
            left: gain * left,
            right: gain * right,
        }
    }
}

/// Looping mission music voice gated by scripted enable and volume state.
#[derive(Debug, Clone)]
pub(crate) struct MusicVoice {
    /// Decoded looping mission music sample.
    pub(crate) sample: Arc<DecodedSample>,

    /// Current sample frame cursor.
    pub(crate) cursor: usize,
}

impl MusicVoice {
    /// Advances one stereo music frame when enabled, looping at sample end.
    pub(crate) fn next_frame(&mut self, gain: Option<f32>) -> StereoFrame {
        let Some(gain) = gain else {
            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        };

        let total_frames = self.sample.frames();

        if total_frames == 0 {
            return StereoFrame {
                left: 0.0,
                right: 0.0,
            };
        }

        if self.cursor >= total_frames {
            self.cursor = 0;
        }

        let sample = self.sample.sample(self.cursor);

        self.cursor += 1;

        StereoFrame {
            left: f32::from(sample.left) / 32768.0 * gain,
            right: f32::from(sample.right) / 32768.0 * gain,
        }
    }
}

/// Per-channel linear gains applied while mixing one chunk.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MixGains {
    /// Sound-effect channel gain.
    pub(crate) sfx: f32,

    /// Speech channel gain, or `None` when speech is disabled.
    pub(crate) speech: Option<f32>,

    /// Mission music gain, or `None` when music is disabled.
    pub(crate) music: Option<f32>,
}

/// Mixes all active voices and music into one stereo i16 output chunk.
pub(crate) fn mix_chunk(
    voices: &mut [HostVoice],
    music: Option<&mut MusicVoice>,
    listener: WorldVector,
    listener_right: WorldVector,
    gains: MixGains,
    frames: usize,
) -> Vec<i16> {
    let mut output = vec![0_i16; frames * 2];
    let mut music = music;

    for frame in 0..frames {
        let mut left = 0.0_f32;
        let mut right = 0.0_f32;

        for voice in &mut *voices {
            let frame = voice.next_frame(listener, listener_right, gains.sfx, gains.speech);

            left += frame.left;
            right += frame.right;
        }

        if let Some(music) = music.as_deref_mut() {
            let frame = music.next_frame(gains.music);

            left += frame.left;
            right += frame.right;
        }

        output[frame * 2] = to_i16(f64::from(left));
        output[frame * 2 + 1] = to_i16(f64::from(right));
    }

    output
}

/// Reads one interpolated source sample normalized to `-1..=1` for a channel.
fn sample_at(
    pcm: &[i16],
    first: usize,
    next: usize,
    channels: usize,
    channel: usize,
    fraction: f64,
) -> f64 {
    let left = f64::from(pcm[first * channels + channel]);
    let right = f64::from(pcm[next * channels + channel]);

    (left + (right - left) * fraction) / 32768.0
}

/// Converts one normalized floating-point sample to clamped signed 16-bit PCM.
fn to_i16(value: f64) -> i16 {
    (value.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Converts one authored duration into host sample frames when present.
fn duration_limit_frames(request: &SoundPlaybackRequest) -> Option<usize> {
    let seconds = request.spatial.duration_seconds?;

    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }

    Some((seconds * OUTPUT_SAMPLE_RATE as f32).round() as usize)
}
