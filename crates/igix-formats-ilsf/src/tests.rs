//! Unit tests for ILSF sample parsing, raw PCM output and IMA ADPCM decoding.

use igix_test_support::write_u32_le;

use crate::{AdpcmDecodeState, IlsfErrorKind, IlsfFormat, IlsfSample, SampleCodec};

/// Builds a synthetic mono ILSF container with one payload slice.
fn build_sample(format: u16, frames: u32, rate: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 0x14];

    bytes[0..4].copy_from_slice(b"ILSF");
    bytes[4..6].copy_from_slice(&format.to_le_bytes());
    bytes[6..8].copy_from_slice(&16_u16.to_le_bytes());
    bytes[8..10].copy_from_slice(&1_u16.to_le_bytes());
    bytes[10..12].copy_from_slice(&0x1002_u16.to_le_bytes());
    write_u32_le(&mut bytes, 0x0c, rate);
    write_u32_le(&mut bytes, 0x10, frames);
    bytes.extend_from_slice(payload);

    bytes
}

/// Asserts one ILSF parse result fails with the expected error kind.
fn expect_error(sample: Result<IlsfSample<'_>, crate::IlsfError>, expected: IlsfErrorKind) {
    match sample {
        Ok(_) => panic!("expected ILSF error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn raw_pcm_formats_decode_samples_and_preserve_trailing_bytes() {
    let samples = [0x34, 0x12, 0xfe, 0xff, 0x00, 0x80, 0xff, 0x7f];
    let mut payload = samples.to_vec();

    payload.push(0xaa);

    let bytes = build_sample(1, 4, 22_050, &payload);
    let sample = IlsfSample::parse(&bytes).expect("valid sample");

    assert_eq!(sample.format(), IlsfFormat::PcmResident);
    assert_eq!(sample.codec(), SampleCodec::Pcm);
    assert_eq!(sample.bits_per_sample(), 16);
    assert_eq!(sample.channels(), 1);
    assert_eq!(sample.reserved(), 0x1002);
    assert_eq!(sample.sample_rate(), 22_050);
    assert_eq!(sample.frame_count(), 4);
    assert_eq!(sample.payload(), &samples);
    assert_eq!(sample.trailing(), &[0xaa]);
    assert_eq!(
        sample.decode_pcm().expect("decode pcm"),
        vec![0x1234, -2, -32768, 32767]
    );
}

#[test]
fn adpcm_decodes_high_nibble_first_and_resets_on_loop() {
    // Three mono nibbles 0x4, 0x4, 0x4 packed high nibble first.
    let payload = [0x44, 0x44];
    let bytes = build_sample(3, 3, 44_100, &payload);
    let sample = IlsfSample::parse(&bytes).expect("valid adpcm");

    assert_eq!(sample.format(), IlsfFormat::AdpcmResident);
    assert_eq!(sample.codec(), SampleCodec::ImaAdpcm);
    assert_eq!(sample.frame_count(), 3);
    assert_eq!(sample.payload(), &payload);

    let first = sample.decode_pcm().expect("decode adpcm");

    assert_eq!(first, vec![7, 17, 29]);

    let mut state = AdpcmDecodeState::new(1).expect("mono state");
    let first_state = state.decode_frames(&payload, 3).expect("stateful decode");

    assert_eq!(first, first_state);

    let continued = state.decode_frames(&payload, 1).expect("continued decode");

    assert_ne!(continued[0], first[0]);
    state.reset();

    let replay = state
        .decode_frames(&payload, 3)
        .expect("replay after reset");

    assert_eq!(first, replay);
}

#[test]
fn adpcm_stereo_interleaves_channels_and_preserves_reset_predictors() {
    // Two stereo frames: nibbles 0x0, 0x7, 0x0, 0x7 packed into two bytes.
    let payload = [0x07, 0x07];
    let bytes = build_sample(2, 2, 22_050, &payload);
    let mut stereo_bytes = bytes.clone();

    stereo_bytes[8..10].copy_from_slice(&2_u16.to_le_bytes());
    stereo_bytes[0x10..0x14].copy_from_slice(&2_u32.to_le_bytes());

    let sample = IlsfSample::parse(&stereo_bytes).expect("stereo adpcm");
    let decoded = sample.decode_pcm().expect("decode stereo");

    assert_eq!(decoded.len(), 4);

    let mut state = AdpcmDecodeState::new(2).expect("stereo state");

    state.decode_frames(&payload, 1).expect("first frame");
    state.reset();

    let after_reset = state.decode_frames(&payload, 1).expect("reset frame");

    assert_eq!(after_reset, vec![decoded[0], decoded[1]]);
}

#[test]
fn truncated_adpcm_leaves_state_unchanged() {
    let mut state = AdpcmDecodeState::new(1).expect("mono");

    let error = state
        .decode_frames(&[0x00], 3)
        .expect_err("truncated adpcm");

    assert_eq!(error.kind(), IlsfErrorKind::TruncatedAdpcm);
    assert_eq!(state, AdpcmDecodeState::new(1).expect("fresh"));
}

#[test]
fn parser_rejects_bad_magic_headers_and_short_payloads() {
    expect_error(IlsfSample::parse(b"ILSF"), IlsfErrorKind::TooShort);

    let valid = build_sample(1, 1, 22_050, &[0, 0]);

    let mut bad_magic = valid.clone();

    bad_magic[0] = b'X';
    expect_error(IlsfSample::parse(&bad_magic), IlsfErrorKind::BadMagic);

    let mut bad_format = valid.clone();

    bad_format[4] = 9;
    expect_error(
        IlsfSample::parse(&bad_format),
        IlsfErrorKind::UnsupportedFormat,
    );

    let mut bad_bits = valid.clone();

    bad_bits[6] = 8;
    expect_error(IlsfSample::parse(&bad_bits), IlsfErrorKind::UnsupportedBits);

    let mut bad_channels = valid.clone();

    bad_channels[8] = 3;
    expect_error(
        IlsfSample::parse(&bad_channels),
        IlsfErrorKind::InvalidChannels,
    );

    let mut no_rate = valid.clone();

    no_rate[0x0c..0x10].copy_from_slice(&0_u32.to_le_bytes());
    expect_error(
        IlsfSample::parse(&no_rate),
        IlsfErrorKind::InvalidSampleRate,
    );

    let mut no_frames = valid.clone();

    no_frames[0x10..0x14].copy_from_slice(&0_u32.to_le_bytes());
    expect_error(
        IlsfSample::parse(&no_frames),
        IlsfErrorKind::InvalidFrameCount,
    );
    expect_error(
        IlsfSample::parse(&build_sample(1, 2, 22_050, &[0, 0])),
        IlsfErrorKind::InvalidPayloadSize,
    );
}
