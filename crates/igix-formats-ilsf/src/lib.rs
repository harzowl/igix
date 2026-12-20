#![deny(unsafe_code)]

//! ILSF audio sample metadata and PCM/IMA ADPCM decoding.
//!
//! ILSF files carry a 20-byte little-endian header followed by raw 16-bit PCM
//! or 4-bit IMA ADPCM nibbles, each either resident or streamed. The crate
//! borrows input bytes, validates declared payload bounds, preserves trailing
//! bytes and exposes mixer-ready interleaved signed 16-bit PCM with reset-able
//! ADPCM state for loop and restart handling.

mod adpcm;
mod error;
mod format;
mod sample;

pub use adpcm::AdpcmDecodeState;
pub use error::{IlsfError, IlsfErrorKind};
pub use format::{IlsfFormat, SampleCodec};
pub use sample::IlsfSample;

#[cfg(test)]
mod tests;
