//! Host audio resampling, spatial voice and music gating tests.

use std::sync::Arc;

use igix_gameplay::flow::FlowStatusMessage;
use igix_gameplay::player::WorldVector;
use igix_gameplay::{SoundChannel, SoundPlaybackRequest};

use crate::audio::PendingStatusSound;
use crate::audio::mixer::{DecodedSample, HostVoice, MixGains, MusicVoice, mix_chunk};

/// Builds one relative conditional sound request for tests.
fn request(source_task_id: i32, generation: u64) -> SoundPlaybackRequest {
    SoundPlaybackRequest {
        source_task_id,
        leaf_index: 0,
        generation,
        sample_key: "test".to_owned(),
        mix: igix_gameplay::SoundPlaybackMix {
            channel: SoundChannel::Effects,
            volume: 0.5,
            pitch: 1.0,
        },
        spatial: igix_gameplay::SoundPlaybackSpatial {
            min_distance: 1.0,
            max_distance: 10.0,
            looping: false,
            duration_seconds: None,
            simple: false,
            relative_to_microphone: true,
            position: WorldVector::new(0.0, 0.0, 0.0),
        },
    }
}

fn listener() -> WorldVector {
    WorldVector::new(0.0, 0.0, 0.0)
}

fn listener_right() -> WorldVector {
    WorldVector::new(1.0, 0.0, 0.0)
}

fn gains(sfx: f32, speech: Option<f32>, music: Option<f32>) -> MixGains {
    MixGains { sfx, speech, music }
}

fn mix_voices(
    voices: &mut [HostVoice],
    music: Option<&mut MusicVoice>,
    gains: MixGains,
    frames: usize,
) -> Vec<i16> {
    mix_chunk(voices, music, listener(), listener_right(), gains, frames)
}

#[test]
fn decoded_sample_resamples_mono_into_stereo_output_rate() {
    let sample = DecodedSample::resample(&[16_384, -16_384], 22_050, 1).expect("resampled");

    assert_eq!(sample.frames(), 4);

    let pcm = sample.pcm_for_test();
    assert_eq!(pcm[0], 16_384);
    assert_eq!(pcm[1], 16_384);
    assert_eq!(pcm[2], 0);
    assert_eq!(pcm[3], 0);
    assert_eq!(pcm[4], -16_384);
    assert_eq!(pcm[5], -16_384);
    assert!(
        pcm.iter()
            .all(|value| *value != i16::MIN && *value != i16::MAX)
    );
}

#[test]
fn relative_voice_plays_exact_stereo_frames_and_finishes() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![
        16_384, -16_384, 16_384, 16_384,
    ]));
    let mut voice = HostVoice::new(&request(96, 1), Some(sample));
    let mut chunk = mix_voices(
        std::slice::from_mut(&mut voice),
        None,
        gains(1.0, Some(1.0), None),
        4,
    );

    assert_eq!(chunk.len(), 8);
    assert!(chunk[0] > 8_000 && chunk[0] < 8_200);
    assert!(chunk[1] < -8_000);
    assert_eq!(chunk[2], chunk[3]);
    assert_eq!(chunk[4], 0);
    assert_eq!(chunk[5], 0);

    chunk = mix_voices(
        std::slice::from_mut(&mut voice),
        None,
        gains(1.0, Some(1.0), None),
        1,
    );

    assert_eq!(chunk, vec![0, 0]);
}

#[test]
fn looping_voice_wraps_and_spatial_voice_attenuates() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![
        16_384, 16_384, 8_192, 8_192,
    ]));
    let mut request = request(97, 2);
    request.spatial.looping = true;

    let relative = HostVoice::new(&request, Some(sample.clone()));
    let mut voices = vec![relative];
    let chunk = mix_voices(&mut voices, None, gains(1.0, Some(1.0), None), 3);

    assert!(chunk[0] > 8_000);
    assert!(chunk[4] > 0);

    request.spatial.simple = true;
    request.spatial.relative_to_microphone = false;
    request.spatial.position = WorldVector::new(6.0, 0.0, 0.0);

    let spatial = HostVoice::new(&request, Some(sample));
    let mut voices = vec![spatial];
    let chunk = mix_voices(&mut voices, None, gains(1.0, Some(1.0), None), 1);

    assert!(chunk[0] > 0);
    assert!(chunk[1] > chunk[0]);
}

#[test]
fn music_gate_pauses_advance_without_moving_cursor() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![
        16_384, 16_384, 8_192, 8_192,
    ]));
    let mut music = MusicVoice { sample, cursor: 0 };
    let muted = mix_voices(&mut [], Some(&mut music), gains(1.0, Some(1.0), None), 2);

    assert_eq!(muted, vec![0, 0, 0, 0]);
    assert_eq!(music.cursor, 0);

    let played = mix_voices(
        &mut [],
        Some(&mut music),
        gains(1.0, Some(1.0), Some(0.5)),
        3,
    );

    assert!(played[0] > 0);
    assert!(played[2] > 0);
    assert_eq!(music.cursor, 1);
}

fn status_message(task_id: i32, sent: bool, sent_tick: u64, sound: &str) -> FlowStatusMessage {
    FlowStatusMessage {
        task_id,
        label: "M1_MSG_1".to_owned(),
        sprite: String::new(),
        sound: sound.to_owned(),
        cutscene_message: false,
        sent,
        sent_tick,
        finished_display: false,
        duration_ticks: 60,
    }
}

#[test]
fn status_message_sounds_play_once_per_send_transition() {
    let mut seen = std::collections::HashMap::new();
    let messages = vec![
        status_message(10, true, 2, "message "),
        status_message(11, false, 0, "fail"),
        status_message(12, true, 2, " "),
    ];
    let pending = PendingStatusSound::collect_transitions(&messages, &mut seen);

    assert_eq!(
        pending,
        vec![PendingStatusSound {
            task_id: 10,
            sound: "message ".to_owned(),
        }]
    );
    assert!(PendingStatusSound::collect_transitions(&messages, &mut seen).is_empty());

    let resent = vec![status_message(10, true, 92, "message ")];
    let pending = PendingStatusSound::collect_transitions(&resent, &mut seen);

    assert_eq!(
        pending,
        vec![PendingStatusSound {
            task_id: 10,
            sound: "message ".to_owned(),
        }]
    );
}

#[test]
fn pcm_buffer_clamps_and_underruns_without_blocking() {
    let buffer = crate::audio::PcmBuffer::new();

    buffer.push_i16(&[i16::MAX, i16::MIN, 0]);
    assert_eq!(buffer.queued_samples(), 3);
    assert!(buffer.pop_sample() > 0.99);
    assert!(buffer.pop_sample() <= -0.99);
    assert_eq!(buffer.pop_sample(), 0.0);
    assert_eq!(buffer.pop_sample(), 0.0);
}

#[test]
fn pcm_buffer_clear_discards_queued_samples() {
    let buffer = crate::audio::PcmBuffer::new();

    buffer.push_i16(&[16_384, -16_384, 16_384]);
    buffer.clear();

    assert_eq!(buffer.queued_samples(), 0);
    assert_eq!(buffer.pop_sample(), 0.0);
}

#[test]
fn speech_voice_uses_speech_profile_gain_independently_of_sfx() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![16_384, 16_384]));
    let mut speech = request(120, 1);
    speech.mix.channel = SoundChannel::Speech;
    speech.spatial.relative_to_microphone = true;

    let mut voice = HostVoice::new(&speech, Some(sample.clone()));
    let mut chunk = mix_voices(
        std::slice::from_mut(&mut voice),
        None,
        gains(0.0, Some(1.0), None),
        1,
    );
    assert!(chunk[0] > 8_000);

    let mut voice = HostVoice::new(&speech, Some(sample));
    chunk = mix_voices(
        std::slice::from_mut(&mut voice),
        None,
        gains(1.0, None, None),
        1,
    );
    assert_eq!(chunk, vec![0, 0]);
}

#[test]
fn muted_host_audio_is_disabled() {
    assert!(!crate::audio::HostAudio::new(false).is_enabled());
    assert!(crate::audio::HostAudio::new(true).is_enabled());
}

fn voice_batch(first_source: i32, count: i32, sample: &Arc<DecodedSample>) -> Vec<HostVoice> {
    (0..count)
        .map(|offset| HostVoice::new(&request(first_source + offset, 1), Some(sample.clone())))
        .collect()
}

#[test]
fn host_voice_pool_caps_persistent_and_one_shot_voices_at_32() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![16_384, 16_384]));
    let mut voices = voice_batch(200, 40, &sample);
    let mut one_shots = voice_batch(300, 40, &sample);

    crate::audio::cap_voice_pool(&mut voices, &mut one_shots);
    assert_eq!(voices.len(), 32);
    assert!(one_shots.is_empty());

    voices.truncate(10);
    one_shots = voice_batch(400, 40, &sample);
    crate::audio::cap_voice_pool(&mut voices, &mut one_shots);
    assert_eq!(voices.len() + one_shots.len(), 32);
    assert_eq!(one_shots.len(), 22);
}
