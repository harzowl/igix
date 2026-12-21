//! Host audio resampling, spatial voice and music gating tests.

use std::sync::Arc;

use igix_gameplay::SoundPlaybackRequest;
use igix_gameplay::flow::FlowStatusMessage;
use igix_gameplay::player::WorldVector;

use crate::audio::PendingStatusSound;
use crate::audio::mixer::{DecodedSample, HostVoice, MusicVoice, mix_chunk};

/// Builds one relative conditional sound request for tests.
fn request(source_task_id: i32, generation: u64) -> SoundPlaybackRequest {
    SoundPlaybackRequest {
        source_task_id,
        leaf_index: 0,
        generation,
        sample_key: "test".to_owned(),
        volume: 0.5,
        min_distance: 1.0,
        max_distance: 10.0,
        looping: false,
        duration_seconds: None,
        simple: false,
        relative_to_microphone: true,
        position: WorldVector::new(0.0, 0.0, 0.0),
    }
}

fn listener() -> WorldVector {
    WorldVector::new(0.0, 0.0, 0.0)
}

fn listener_right() -> WorldVector {
    WorldVector::new(1.0, 0.0, 0.0)
}

#[test]
fn decoded_sample_resamples_mono_into_stereo_output_rate() {
    let sample = DecodedSample::resample(&[16_384, -16_384], 22_050, 1).expect("resampled");

    assert_eq!(sample.frames(), 4);
}

#[test]
fn relative_voice_plays_exact_stereo_frames_and_finishes() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![
        16_384, -16_384, 16_384, 16_384,
    ]));
    let mut voice = HostVoice::new(&request(96, 1), Some(sample));
    let mut chunk = mix_chunk(
        std::slice::from_mut(&mut voice),
        None,
        listener(),
        listener_right(),
        1.0,
        None,
        4,
    );

    assert_eq!(chunk.len(), 8);
    assert!(chunk[0] > 8_000 && chunk[0] < 8_200);
    assert!(chunk[1] < -8_000);
    assert_eq!(chunk[2], chunk[3]);
    assert_eq!(chunk[4], 0);
    assert_eq!(chunk[5], 0);

    chunk = mix_chunk(
        std::slice::from_mut(&mut voice),
        None,
        listener(),
        listener_right(),
        1.0,
        None,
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
    request.looping = true;

    let relative = HostVoice::new(&request, Some(sample.clone()));
    let mut voices = vec![relative];
    let chunk = mix_chunk(
        &mut voices,
        None,
        listener(),
        listener_right(),
        1.0,
        None,
        3,
    );

    assert!(chunk[0] > 8_000);
    assert!(chunk[4] > 0);

    request.relative_to_microphone = false;
    request.position = WorldVector::new(6.0, 0.0, 0.0);

    let spatial = HostVoice::new(&request, Some(sample));
    let mut voices = vec![spatial];
    let chunk = mix_chunk(
        &mut voices,
        None,
        listener(),
        listener_right(),
        1.0,
        None,
        1,
    );

    assert!(chunk[0] > 0);
    assert!(chunk[1] > chunk[0]);
}

#[test]
fn music_gate_pauses_advance_without_moving_cursor() {
    let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![
        16_384, 16_384, 8_192, 8_192,
    ]));
    let mut music = MusicVoice { sample, cursor: 0 };
    let muted = mix_chunk(
        &mut [],
        Some(&mut music),
        listener(),
        listener_right(),
        1.0,
        None,
        2,
    );

    assert_eq!(muted, vec![0, 0, 0, 0]);
    assert_eq!(music.cursor, 0);

    let played = mix_chunk(
        &mut [],
        Some(&mut music),
        listener(),
        listener_right(),
        1.0,
        Some(0.5),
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
