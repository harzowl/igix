//! Standard 4-bit IMA ADPCM decode with reset-able per-channel state.

use crate::error::{IlsfError, IlsfErrorKind};

/// IMA step-index adjustment values selected by each nibble.
const INDEX_TABLE: [i8; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

/// IMA step-size table for indices zero through 88.
const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// Mutable predictor and step-table position for one IMA ADPCM channel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AdpcmChannelState {
    /// Signed predictor value reconstructed from decoded nibbles.
    predictor: i32,

    /// Step-table index in the inclusive range zero through 88.
    step_index: u8,
}

impl AdpcmChannelState {
    /// Creates a zeroed channel state at the start of an ADPCM stream.
    const fn zeroed() -> Self {
        Self {
            predictor: 0,
            step_index: 0,
        }
    }
}

/// Mutable per-channel IMA ADPCM decoder state.
///
/// A fresh state or a call to [`Self::reset`] starts predictors, step indices
/// and nibble packing at the beginning of the stream, matching retail loop and
/// restart semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdpcmDecodeState {
    /// Interleaved channel count, one or two.
    channels: u8,

    /// Low nibble saved from the previous packed byte, if any.
    pending_nibble: Option<u8>,

    /// Predictor and step state for the first interleaved channel.
    first_channel: AdpcmChannelState,

    /// Predictor and step state for the second interleaved channel when stereo.
    second_channel: AdpcmChannelState,
}

impl AdpcmDecodeState {
    /// Creates a zeroed decoder state for mono or stereo audio.
    pub fn new(channels: u16) -> Result<Self, IlsfError> {
        if !(1..=2).contains(&channels) {
            return Err(IlsfError::at_start(IlsfErrorKind::InvalidChannels));
        }

        Ok(Self {
            channels: channels as u8,
            pending_nibble: None,
            first_channel: AdpcmChannelState::zeroed(),
            second_channel: AdpcmChannelState::zeroed(),
        })
    }

    /// Returns the interleaved channel count.
    #[must_use]
    pub fn channels(&self) -> u8 {
        self.channels
    }

    /// Resets predictors, step indices and nibble state for loop or restart.
    pub fn reset(&mut self) {
        self.first_channel = AdpcmChannelState::zeroed();
        self.second_channel = AdpcmChannelState::zeroed();
        self.pending_nibble = None;
    }

    /// Decodes interleaved frames while advancing this state.
    ///
    /// The state is updated only when the full frame count succeeds; a
    /// truncated input leaves it unchanged and returns an error.
    pub fn decode_frames(&mut self, input: &[u8], frame_count: u32) -> Result<Vec<i16>, IlsfError> {
        let mut next = self.clone();
        let sample_count = usize::try_from(frame_count)
            .ok()
            .and_then(|frames| frames.checked_mul(usize::from(next.channels)))
            .ok_or_else(|| IlsfError::invalid_payload_size(0))?;
        let mut output = Vec::with_capacity(sample_count);
        let mut bytes = input;

        for _ in 0..frame_count {
            next.decode_frame(&mut bytes, &mut output)?;
        }

        *self = next;

        Ok(output)
    }

    /// Decodes one interleaved frame into the output buffer.
    fn decode_frame(&mut self, bytes: &mut &[u8], output: &mut Vec<i16>) -> Result<(), IlsfError> {
        for channel in 0..self.channels {
            let nibble = self.next_nibble(bytes)?;
            let sample = self.decode_nibble(usize::from(channel), nibble);

            output.push(sample);
        }

        Ok(())
    }

    /// Reads the next high-first nibble from the packed input bytes.
    fn next_nibble(&mut self, bytes: &mut &[u8]) -> Result<u8, IlsfError> {
        if let Some(nibble) = self.pending_nibble.take() {
            return Ok(nibble);
        }

        let Some((&byte, rest)) = bytes.split_first() else {
            return Err(IlsfError::at_start(IlsfErrorKind::TruncatedAdpcm));
        };

        *bytes = rest;
        self.pending_nibble = Some(byte & 0x0f);

        Ok((byte >> 4) & 0x0f)
    }

    /// Applies one ADPCM nibble to a channel predictor and step index.
    fn decode_nibble(&mut self, channel: usize, nibble: u8) -> i16 {
        let channel_state = if channel == 0 {
            &mut self.first_channel
        } else {
            &mut self.second_channel
        };
        let step = STEP_TABLE[usize::from(channel_state.step_index)];
        let mut diff = step >> 3;

        if nibble & 4 != 0 {
            diff += step;
        }

        if nibble & 2 != 0 {
            diff += step >> 1;
        }

        if nibble & 1 != 0 {
            diff += step >> 2;
        }

        if nibble & 8 != 0 {
            diff = -diff;
        }

        let predictor = (channel_state.predictor + diff).clamp(-32768, 32767);

        channel_state.predictor = predictor;
        channel_state.step_index = next_index(channel_state.step_index, nibble);

        predictor as i16
    }
}

/// Applies the nibble index adjustment and clamps to the step table.
fn next_index(index: u8, nibble: u8) -> u8 {
    let adjusted = i32::from(index) + i32::from(INDEX_TABLE[usize::from(nibble)]);

    adjusted.clamp(0, 88) as u8
}
