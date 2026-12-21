//! Bevy audio streaming bridge for the Bevy-free host mixer.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use bevy::asset::Asset;
use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::reflect::TypePath;

/// Logical PCM sample rate written to Bevy audio.
pub(crate) const OUTPUT_SAMPLE_RATE: u32 = 44_100;

/// Maximum stereo frames buffered ahead of Bevy's audio thread.
const RING_CAPACITY_FRAMES: usize = OUTPUT_SAMPLE_RATE as usize;

/// Shared bounded stereo PCM queue between the game loop and Bevy audio.
#[derive(Debug, Clone, Default)]
pub(crate) struct PcmBuffer {
    /// Shared ring storage.
    inner: Arc<Mutex<PcmQueue>>,
}

/// Interior queue state protected by the shared mutex.
#[derive(Debug)]
struct PcmQueue {
    /// Interleaved stereo samples in `-1..=1`.
    samples: VecDeque<f32>,
}

impl Default for PcmQueue {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(RING_CAPACITY_FRAMES * 2),
        }
    }
}

impl PcmBuffer {
    /// Creates an empty bounded stereo buffer.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Pushes one mixed interleaved stereo i16 chunk, clamping samples and dropping old audio on overflow.
    pub(crate) fn push_i16(&self, chunk: &[i16]) {
        let mut queue = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        for &sample in chunk {
            if queue.samples.len() >= RING_CAPACITY_FRAMES * 2 {
                queue.samples.pop_front();
            }

            let normalized = (f64::from(sample) / 32768.0).clamp(-1.0, 1.0) as f32;

            queue.samples.push_back(normalized);
        }
    }

    /// Pops one sample, returning silence when the game loop has not produced a frame yet.
    pub(crate) fn pop_sample(&self) -> f32 {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .samples
            .pop_front()
            .unwrap_or(0.0)
    }

    /// Drops all queued PCM so output becomes silent on the next audio frame.
    pub(crate) fn clear(&self) {
        let mut queue = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        queue.samples.clear();
    }

    /// Returns the queued sample count for diagnostics and tests.
    #[cfg(test)]
    pub(crate) fn queued_samples(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .samples
            .len()
    }
}

/// Bevy asset carrying one shared PCM queue for an infinite streaming decoder.
#[derive(Asset, TypePath, Clone)]
pub(crate) struct IgixPcmStream {
    /// Shared queue populated by the host mixer.
    buffer: PcmBuffer,
}

impl IgixPcmStream {
    /// Creates an asset backed by one shared PCM queue.
    pub(crate) fn new(buffer: PcmBuffer) -> Self {
        Self { buffer }
    }
}

/// Infinite Bevy audio source reading the host mixer's shared PCM queue.
pub(crate) struct IgixPcmDecoder {
    /// Shared queue populated by the host mixer.
    buffer: PcmBuffer,
}

impl Iterator for IgixPcmDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        Some(self.buffer.pop_sample())
    }
}

impl Source for IgixPcmDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("stereo channel count is nonzero")
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(OUTPUT_SAMPLE_RATE).expect("output sample rate is nonzero")
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

impl Decodable for IgixPcmStream {
    type Decoder = IgixPcmDecoder;

    fn decoder(&self) -> Self::Decoder {
        IgixPcmDecoder {
            buffer: self.buffer.clone(),
        }
    }
}
