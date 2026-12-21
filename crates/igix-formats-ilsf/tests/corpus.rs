//! Opt-in retail-corpus tests for ILSF samples and decoded PCM.

use igix_formats_ilff::ResourceArchive;
use igix_formats_ilsf::{IlsfFormat, IlsfSample, SampleCodec};
use igix_test_support::corpus_read;

/// Validates one PCM sound entry and returns its parsed sample for classification.
fn validate_sound_sample<'a>(name: &str, body: &'a [u8]) -> IlsfSample<'a> {
    let sample = IlsfSample::parse(body).unwrap_or_else(|error| panic!("{name}: {error}"));
    let decoded = sample
        .decode_pcm()
        .unwrap_or_else(|error| panic!("{name}: {error}"));

    assert_eq!(sample.codec(), SampleCodec::Pcm);
    assert_eq!(sample.bits_per_sample(), 16);
    assert_eq!(sample.format(), IlsfFormat::PcmResident);
    assert_eq!(
        decoded.len(),
        sample.frame_count() as usize * sample.channels() as usize
    );

    sample
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn common_sound_archive_matches_measured_format_and_rates() {
    let bytes = corpus_read("common/sounds/sounds.res");
    let archive = ResourceArchive::parse(&bytes).expect("parse sounds archive");
    let entries: Vec<_> = archive
        .entries()
        .iter()
        .filter(|entry| entry.value().as_body().is_some())
        .collect();

    assert_eq!(entries.len(), 333);

    let mut rate_22050 = 0_usize;
    let mut rate_44100 = 0_usize;
    let mut mono = 0_usize;
    let mut stereo = 0_usize;

    for entry in entries {
        let body = entry.value().as_body().expect("sound body");
        let sample = validate_sound_sample(entry.name(), body);

        match sample.sample_rate() {
            22_050 => rate_22050 += 1,
            44_100 => rate_44100 += 1,
            other => panic!("{}: unexpected rate {other}", entry.name()),
        }

        match sample.channels() {
            1 => mono += 1,
            2 => stereo += 1,
            other => panic!("{}: unexpected channels {other}", entry.name()),
        }
    }

    assert_eq!(rate_22050, 305);
    assert_eq!(rate_44100, 28);
    assert_eq!(mono, 331);
    assert_eq!(stereo, 2);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn streamed_mission_music_decodes_to_declared_stereo_frames() {
    let bytes = corpus_read("missions/location0/level1/sounds/game_music.wav");
    let sample = IlsfSample::parse(&bytes).expect("parse game music");
    let decoded = sample.decode_pcm().expect("decode game music");

    assert_eq!(sample.format(), IlsfFormat::AdpcmStreamed);
    assert_eq!(sample.codec(), SampleCodec::ImaAdpcm);
    assert_eq!(sample.channels(), 2);
    assert_eq!(sample.sample_rate(), 22_050);
    assert_eq!(
        decoded.len(),
        sample.frame_count() as usize * sample.channels() as usize
    );
}
