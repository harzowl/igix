//! Host audio resource, conditional sound voice sync and external output.

pub(crate) mod mixer;
mod output;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::prelude::{Res, ResMut, Resource, Time, Vec3};
use igix_gameplay::GameplaySession;
use igix_gameplay::player::WorldVector;

use crate::gameplay::ViewerGameplay;
use mixer::{DecodedSample, HostVoice, MAX_MIX_FRAMES, MusicVoice, mix_chunk};
use output::{AudioOutput, OUTPUT_SAMPLE_RATE};

/// Last observed send state for one status message task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StatusMessageSendState {
    /// Whether the status message had been sent when the state was observed.
    sent: bool,

    /// Flow tick at which the status message was sent, distinguishing resends.
    sent_tick: u64,
}

/// Status-message sound token queued by a new send transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingStatusSound {
    /// Script task id whose status message entered display.
    pub(crate) task_id: i32,

    /// Authored sound token resolved against the task's sound group.
    pub(crate) sound: String,
}

impl PendingStatusSound {
    /// Collects status-message send transitions that should trigger one-shot sound.
    pub(crate) fn collect_transitions(
        messages: &[igix_gameplay::flow::FlowStatusMessage],
        seen: &mut HashMap<i32, StatusMessageSendState>,
    ) -> Vec<Self> {
        let mut pending = Vec::new();

        for message in messages {
            let state = StatusMessageSendState {
                sent: message.sent,
                sent_tick: message.sent_tick,
            };
            let previous = seen.insert(message.task_id, state);

            if message.sent && previous != Some(state) && !message.sound.trim().is_empty() {
                pending.push(Self {
                    task_id: message.task_id,
                    sound: message.sound.clone(),
                });
            }
        }

        pending
    }
}

/// Host-side audio mixer state and optional external playback process.
#[derive(Resource, Default)]
pub(crate) struct HostAudio {
    /// Active conditional sound voices keyed by order of appearance.
    voices: Vec<HostVoice>,

    /// One-shot non-positional UI voices such as status-message sounds.
    one_shots: Vec<HostVoice>,

    /// Last observed status-message send state keyed by task id.
    status_message_sends: HashMap<i32, StatusMessageSendState>,

    /// Decoded sample cache keyed by authored sample key.
    samples: HashMap<String, Option<Arc<DecodedSample>>>,

    /// Looping mission music voice when `game_music.wav` resolves.
    music: Option<MusicVoice>,

    /// Whether the current mission music sample has been probed.
    music_probed: bool,

    /// Current manifest level resource path used to detect mission changes.
    level_path: String,

    /// External raw PCM playback process when available.
    output: Option<AudioOutput>,

    /// Whether external output startup has been attempted.
    output_attempted: bool,
}

impl HostAudio {
    /// Clears transient playback when gameplay is absent.
    fn clear(&mut self) {
        self.voices.clear();
        self.one_shots.clear();
        self.status_message_sends.clear();
    }

    /// Synchronizes active sound requests, mixes one frame chunk and writes it.
    fn sync(
        &mut self,
        session: &mut GameplaySession,
        listener: WorldVector,
        listener_right: WorldVector,
        delta_seconds: f64,
    ) {
        let level_path = session.level_resource_path().to_owned();

        if self.level_path != level_path {
            self.reset_level(level_path);
        }

        let transient = session.drain_transient_sound_requests();

        for request in transient {
            self.push_one_shot(session, request);
        }

        self.queue_status_sounds(session);

        let requests = session.sound_playback_requests();

        for request in &requests {
            self.ensure_sample(session, &request.sample_key);
        }

        self.sync_voices(&requests);
        self.ensure_music(session);

        let Some(frames) = mix_frames(delta_seconds) else {
            return;
        };

        let sfx_volume = session.sfx_volume().clamp(0.0, 1.0) as f32;
        let music_gain = session
            .music_enabled()
            .then_some(session.music_volume().clamp(0.0, 1.0) as f32);

        self.one_shots.retain(|voice| !voice.finished);

        let audible = self.voices.iter().any(|voice| !voice.finished)
            || !self.one_shots.is_empty()
            || (self.music.is_some() && music_gain.is_some());

        if !audible {
            return;
        }

        let voice_count = self.voices.len();

        self.voices.append(&mut self.one_shots);

        let chunk = mix_chunk(
            &mut self.voices,
            self.music.as_mut(),
            listener,
            listener_right,
            sfx_volume,
            music_gain,
            frames,
        );

        self.one_shots = self.voices.split_off(voice_count);
        self.write_output(&chunk);
    }

    /// Resets caches and voices when a new mission level path is loaded.
    fn reset_level(&mut self, level_path: String) {
        self.level_path = level_path;
        self.voices.clear();
        self.one_shots.clear();
        self.status_message_sends.clear();
        self.samples.clear();
        self.music = None;
        self.music_probed = false;
    }

    /// Queues one-shot sounds for status messages that entered display.
    fn queue_status_sounds(&mut self, session: &GameplaySession) {
        let messages = session.flow_hud().messages;
        let pending =
            PendingStatusSound::collect_transitions(&messages, &mut self.status_message_sends);

        for pending_sound in pending {
            let requests =
                session.status_sound_playback_requests(pending_sound.task_id, &pending_sound.sound);

            for request in requests {
                self.push_one_shot(session, request);
            }
        }
    }

    /// Queues one decoded one-shot request into the voice pool.
    fn push_one_shot(
        &mut self,
        session: &GameplaySession,
        request: igix_gameplay::SoundPlaybackRequest,
    ) {
        self.ensure_sample(session, &request.sample_key);

        let sample = self.samples.get(&request.sample_key).cloned().flatten();

        self.one_shots.push(HostVoice::new(&request, sample));
    }

    /// Loads and caches one sample key, recording misses to avoid re-reading.
    fn ensure_sample(&mut self, session: &GameplaySession, sample_key: &str) {
        if self.samples.contains_key(sample_key) {
            return;
        }

        let decoded = session
            .load_sound_sample(sample_key)
            .ok()
            .flatten()
            .and_then(|bytes| DecodedSample::decode(&bytes))
            .map(Arc::new);

        self.samples.insert(sample_key.to_owned(), decoded);
    }

    /// Rebuilds active voice state against the latest request snapshot.
    fn sync_voices(&mut self, requests: &[igix_gameplay::SoundPlaybackRequest]) {
        let mut next = Vec::with_capacity(requests.len());

        for request in requests {
            let existing = self.voices.iter().position(|voice| {
                voice.source_task_id == request.source_task_id
                    && voice.leaf_index == request.leaf_index
            });

            if let Some(index) = existing {
                let mut voice = self.voices.swap_remove(index);

                if voice.generation == request.generation {
                    voice.update_from(request);
                    next.push(voice);

                    continue;
                }
            }

            let sample = self.samples.get(&request.sample_key).cloned().flatten();

            next.push(HostVoice::new(request, sample));
        }

        self.voices = next;
    }

    /// Loads the current mission music sample once per loaded level.
    fn ensure_music(&mut self, session: &GameplaySession) {
        if self.music_probed {
            return;
        }

        self.music_probed = true;
        self.music = session
            .load_mission_music_sample()
            .ok()
            .flatten()
            .and_then(|bytes| DecodedSample::decode(&bytes))
            .map(|sample| MusicVoice {
                sample: Arc::new(sample),
                cursor: 0,
            });
    }

    /// Starts output lazily and writes one mixed chunk.
    fn write_output(&mut self, chunk: &[i16]) {
        if !self.output_attempted {
            self.output_attempted = true;
            self.output = AudioOutput::start();

            if self.output.is_none() {
                tracing::debug!("external audio player unavailable; audio muted");
            }
        }

        if let Some(output) = &mut self.output
            && !output.write(chunk)
        {
            self.output = None;
            tracing::debug!("external audio player exited; audio muted");
        }
    }
}

/// Converts a real frame delta into stereo output frames bounded per update.
fn mix_frames(delta_seconds: f64) -> Option<usize> {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return None;
    }

    let frames = (delta_seconds * f64::from(OUTPUT_SAMPLE_RATE)).round() as usize;

    Some(frames.clamp(1, MAX_MIX_FRAMES))
}

/// Synchronizes host audio with gameplay sound requests and music state.
pub(crate) fn update_gameplay_audio(
    gameplay: Option<ResMut<ViewerGameplay>>,
    mut audio: ResMut<HostAudio>,
    time: Res<Time>,
) {
    let Some(mut gameplay) = gameplay else {
        audio.clear();

        return;
    };
    let camera = gameplay.render_camera();
    let listener = WorldVector::new(
        f64::from(camera.position.x),
        f64::from(camera.position.y),
        f64::from(camera.position.z),
    );
    let right = camera.transform.rotation * Vec3::X;
    let listener_right = normalize_listener_right(WorldVector::new(
        f64::from(right.x),
        f64::from(right.y),
        f64::from(right.z),
    ));

    audio.sync(
        &mut gameplay.session,
        listener,
        listener_right,
        time.delta_secs_f64(),
    );
}

/// Normalizes a listener right vector, falling back to engine +X.
fn normalize_listener_right(vector: WorldVector) -> WorldVector {
    let length = (vector.x * vector.x + vector.y * vector.y + vector.z * vector.z).sqrt();

    if length <= 1.0e-9 {
        return WorldVector::new(1.0, 0.0, 0.0);
    }

    WorldVector::new(vector.x / length, vector.y / length, vector.z / length)
}
