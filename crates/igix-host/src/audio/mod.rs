//! Host audio resource, conditional sound voice sync and external output.

pub(crate) mod mixer;
mod output;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::audio::{AudioPlayer, PlaybackSettings};
use bevy::prelude::{Commands, Res, ResMut, Resource, Time, Vec3};
use igix_core::RenderPosition;
use igix_gameplay::player::WorldVector;
use igix_gameplay::{
    GameplaySession, SoundChannel, SoundPlaybackFlags, SoundPlaybackParameters,
    SoundPlaybackPlacement, SoundSourceOrientation,
};

use igix_world::{SceneRotation, WorldSoundState};

use crate::gameplay::ViewerGameplay;
use mixer::{DecodedSample, HostVoice, MAX_MIX_FRAMES, MixGains, MusicVoice, mix_chunk};
use output::OUTPUT_SAMPLE_RATE;
pub(crate) use output::{IgixPcmStream, PcmBuffer};

/// Retail software mixer voice ceiling shared by persistent and one-shot voices.
const MAX_HOST_VOICES: usize = 32;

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

/// Cutscene active-state transition observed during one host audio update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CutsceneEdge {
    /// No transition between active and inactive cutscene states.
    None,

    /// Host audio entered an active cutscene.
    Entered,

    /// Host audio exited an active cutscene.
    Exited,
}

/// Identity of one vehicle trigger-once leaf for edge tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct VehicleTriggerKey {
    /// Synthetic negative source task identifier.
    source_task_id: i32,

    /// Leaf index inside the sound group.
    leaf_index: usize,
}

/// Level resource path and mission run revision used to detect resets.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HostSessionKey {
    /// Current manifest level resource path.
    level_path: String,

    /// Monotonic gameplay mission revision.
    mission_revision: u64,
}

impl HostSessionKey {
    /// Creates the initial empty session key before any mission loads.
    fn empty() -> Self {
        Self {
            level_path: String::new(),
            mission_revision: 0,
        }
    }
}

/// Host-side audio mixer state and Bevy streaming output queue.
#[derive(Resource)]
pub(crate) struct HostAudio {
    /// Active conditional sound voices keyed by order of appearance.
    voices: Vec<HostVoice>,

    /// One-shot non-positional UI voices such as status-message sounds.
    one_shots: Vec<HostVoice>,

    /// Last observed status-message send state keyed by task id.
    status_message_sends: HashMap<i32, StatusMessageSendState>,

    /// Decoded sample cache keyed by authored sample key.
    samples: HashMap<String, Option<Arc<DecodedSample>>>,

    /// Previous trigger-once firing state keyed by synthetic source id and leaf index.
    vehicle_trigger_states: HashMap<VehicleTriggerKey, bool>,

    /// Monotonic generation assigned to triggered vehicle one-shot sounds.
    vehicle_trigger_generation: u64,

    /// Looping mission music voice when `game_music.wav` resolves.
    music: Option<MusicVoice>,

    /// Whether the current mission music sample has been probed.
    music_probed: bool,

    /// Current level resource path and mission run revision used to detect resets.
    session_key: HostSessionKey,

    /// Whether the previous update was inside an active cutscene.
    was_cutscene_active: bool,

    /// Shared PCM queue feeding the Bevy streaming audio source.
    buffer: PcmBuffer,

    /// Whether audio output and device initialization are enabled.
    enabled: bool,
}

impl Default for HostAudio {
    fn default() -> Self {
        Self::new(true)
    }
}

impl HostAudio {
    /// Creates host audio with output enabled or explicitly muted.
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            voices: Vec::new(),
            one_shots: Vec::new(),
            status_message_sends: HashMap::new(),
            samples: HashMap::new(),
            vehicle_trigger_states: HashMap::new(),
            vehicle_trigger_generation: 0,
            music: None,
            music_probed: false,
            session_key: HostSessionKey::empty(),
            was_cutscene_active: false,
            buffer: PcmBuffer::new(),
            enabled,
        }
    }

    /// Returns whether audio playback is enabled.
    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Clears transient playback when gameplay is absent.
    fn clear(&mut self) {
        self.voices.clear();
        self.one_shots.clear();
        self.status_message_sends.clear();
        self.vehicle_trigger_states.clear();
        self.session_key = HostSessionKey::empty();
    }

    /// Resets playback state when the level path or mission revision changes.
    fn begin_session(&mut self, level_path: String, mission_revision: u64) -> bool {
        let key = HostSessionKey {
            level_path,
            mission_revision,
        };

        if self.session_key == key {
            return false;
        }

        self.reset_level(key);

        true
    }

    /// Synchronizes active sound requests, mixes one frame chunk and writes it.
    fn sync(
        &mut self,
        session: &mut GameplaySession,
        sounds: &[WorldSoundState],
        listener: WorldVector,
        listener_right: WorldVector,
        delta_seconds: f64,
    ) {
        if !self.enabled {
            return;
        }

        let level_path = session.level_resource_path().to_owned();
        let mission_revision = session.mission_revision();

        self.begin_session(level_path, mission_revision);

        if self.cutscene_edge(session.cutscene_active()) == CutsceneEdge::Exited {
            let _ = session.drain_transient_sound_requests();

            return;
        }

        let transient = session.drain_transient_sound_requests();

        for request in transient {
            self.push_one_shot(session, request);
        }

        self.queue_status_sounds(session);

        let mut requests = session.sound_playback_requests();
        let world_requests = self.collect_world_requests(session, sounds);
        requests.extend(world_requests);

        for request in &requests {
            self.ensure_sample(session, &request.sample_key);
        }

        self.sync_voices(&requests);
        self.ensure_music(session);

        let Some(frames) = mix_frames(delta_seconds) else {
            return;
        };

        let sfx_volume = session.sfx_volume().clamp(0.0, 1.0) as f32;
        let speech_gain = session
            .speech_enabled()
            .then_some(session.speech_volume().clamp(0.0, 1.0));
        let music_gain = session
            .music_enabled()
            .then_some(session.music_volume().clamp(0.0, 1.0) as f32);

        self.one_shots.retain(|voice| !voice.finished);
        cap_voice_pool(&mut self.voices, &mut self.one_shots);

        let audible = self.voices.iter().any(|voice| !voice.finished)
            || !self.one_shots.is_empty()
            || (self.music.is_some() && music_gain.is_some());

        if !audible {
            self.buffer.clear();

            return;
        }

        let voice_count = self.voices.len();

        self.voices.append(&mut self.one_shots);

        let chunk = mix_chunk(
            &mut self.voices,
            self.music.as_mut(),
            listener,
            listener_right,
            MixGains {
                sfx: sfx_volume,
                speech: speech_gain,
                music: music_gain,
            },
            frames,
        );

        self.one_shots = self.voices.split_off(voice_count);
        self.write_output(&chunk);
    }

    /// Reports cutscene entry/exit edges and clears playback on either edge.
    fn cutscene_edge(&mut self, cutscene_active: bool) -> CutsceneEdge {
        let edge = match (self.was_cutscene_active, cutscene_active) {
            (false, true) => CutsceneEdge::Entered,
            (true, false) => CutsceneEdge::Exited,
            _ => CutsceneEdge::None,
        };

        self.was_cutscene_active = cutscene_active;

        if edge != CutsceneEdge::None {
            self.voices.clear();
            self.one_shots.clear();
            self.buffer.clear();
        }

        edge
    }

    /// Resets caches, voices and queued PCM for a new level or mission run.
    fn reset_level(&mut self, session_key: HostSessionKey) {
        self.session_key = session_key;
        self.voices.clear();
        self.one_shots.clear();
        self.status_message_sends.clear();
        self.samples.clear();
        self.vehicle_trigger_states.clear();
        self.vehicle_trigger_generation = 0;
        self.music = None;
        self.music_probed = false;
        self.was_cutscene_active = false;
        self.buffer.clear();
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

    /// Collects persistent world graph voices and edge-triggered one-shot requests.
    fn collect_world_requests(
        &mut self,
        session: &GameplaySession,
        sounds: &[WorldSoundState],
    ) -> Vec<igix_gameplay::SoundPlaybackRequest> {
        let mut requests = Vec::new();
        let mut observed_triggers = HashSet::new();

        for state in sounds {
            if !session.raw_task_container_enabled(state.raw_task_index) {
                continue;
            }

            let source_id = -(1 + state.placement_index as i32);
            let position = WorldVector::new(
                f64::from(state.position.x),
                f64::from(state.position.y),
                f64::from(state.position.z),
            );
            let parameters = SoundPlaybackParameters::from_floats(&state.parameters);
            let specs = session.named_sound_specs(&state.sound_name);
            let placement = SoundPlaybackPlacement::OwnerTransformed {
                orientation: state.orientation.map(sound_source_orientation),
            };

            for (leaf_index, spec) in specs.iter().enumerate() {
                if spec.trigger.is_some() {
                    let fired = spec.triggered_by(&parameters);
                    let key = VehicleTriggerKey {
                        source_task_id: source_id,
                        leaf_index,
                    };
                    let previous = self
                        .vehicle_trigger_states
                        .insert(key, fired)
                        .unwrap_or(fired);
                    observed_triggers.insert(key);

                    if fired && !previous {
                        self.vehicle_trigger_generation =
                            self.vehicle_trigger_generation.wrapping_add(1);

                        if let Some(mut request) = session.sound_playback_request_for_spec(
                            source_id,
                            leaf_index,
                            spec,
                            position,
                            world_sound_flags(placement),
                            &parameters,
                        ) {
                            request.generation = self.vehicle_trigger_generation;
                            self.push_one_shot(session, request);
                        }
                    }

                    continue;
                }

                if !state.active || !spec.triggered_by(&parameters) {
                    continue;
                }

                if let Some(request) = session.sound_playback_request_for_spec(
                    source_id,
                    leaf_index,
                    spec,
                    position,
                    world_sound_flags(placement),
                    &parameters,
                ) {
                    requests.push(request);
                }
            }
        }

        self.vehicle_trigger_states
            .retain(|key, _| observed_triggers.contains(key));

        requests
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

    /// Queues one mixed chunk for Bevy audio output.
    fn write_output(&mut self, chunk: &[i16]) {
        self.buffer.push_i16(chunk);
    }
}

/// Enforces the fixed 32-voice mixer ceiling across persistent and one-shot voices.
pub(crate) fn cap_voice_pool(voices: &mut Vec<HostVoice>, one_shots: &mut Vec<HostVoice>) {
    if voices.len() > MAX_HOST_VOICES {
        voices.truncate(MAX_HOST_VOICES);
    }

    let remaining = MAX_HOST_VOICES.saturating_sub(voices.len());

    if one_shots.len() > remaining {
        one_shots.truncate(remaining);
    }
}

/// Starts the persistent Bevy streaming source when audio output is enabled.
pub(crate) fn start_audio_output(
    audio: Res<HostAudio>,
    streams: Option<ResMut<bevy::asset::Assets<IgixPcmStream>>>,
    mut commands: Commands,
) {
    if !audio.is_enabled() {
        return;
    }

    let Some(mut streams) = streams else {
        return;
    };
    let stream = streams.add(IgixPcmStream::new(audio.buffer.clone()));

    commands.spawn((AudioPlayer(stream), PlaybackSettings::ONCE));
}

/// Converts a real frame delta into stereo output frames bounded per update.
fn mix_frames(delta_seconds: f64) -> Option<usize> {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return None;
    }

    let frames = (delta_seconds * f64::from(OUTPUT_SAMPLE_RATE)).round() as usize;

    Some(frames.clamp(1, MAX_MIX_FRAMES))
}

/// Resets host audio on mission changes and queues new animation trigger sounds.
fn begin_audio_frame(
    gameplay: &mut ViewerGameplay,
    poses: Option<&igix_render::DynamicTaskPoses>,
    view_model_events: Option<&mut igix_render::ViewModelAnimationEvents>,
    listener: WorldVector,
    audio: &mut HostAudio,
) {
    let reset = audio.begin_session(
        gameplay.session.level_resource_path().to_owned(),
        gameplay.session.mission_revision(),
    );

    if !reset && let Some(poses) = poses {
        for event in poses.events() {
            gameplay.session.queue_task_animation_trigger_sound(
                event.raw_task_index,
                event.trigger_id,
                WorldVector::new(
                    f64::from(event.position.x),
                    f64::from(event.position.y),
                    f64::from(event.position.z),
                ),
            );
        }
    }

    if let Some(events) = view_model_events {
        let triggers = events.drain_triggers();

        if !reset {
            for trigger_id in triggers {
                gameplay
                    .session
                    .queue_animation_trigger_sound(trigger_id, listener);
            }
        }
    }
}

/// Synchronizes host audio with gameplay sound requests and music state.
pub(crate) fn update_gameplay_audio(
    gameplay: Option<ResMut<ViewerGameplay>>,
    poses: Option<Res<igix_render::DynamicTaskPoses>>,
    mut view_model_events: Option<ResMut<igix_render::ViewModelAnimationEvents>>,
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
    begin_audio_frame(
        &mut gameplay,
        poses.as_deref(),
        view_model_events.as_deref_mut(),
        listener,
        &mut audio,
    );

    let right = camera.transform.rotation * Vec3::X;
    let listener_right = normalize_listener_right(WorldVector::new(
        f64::from(right.x),
        f64::from(right.y),
        f64::from(right.z),
    ));
    let vehicle_sounds = gameplay.vehicles.sound_states();

    audio.sync(
        &mut gameplay.session,
        &vehicle_sounds,
        listener,
        listener_right,
        time.delta_secs_f64(),
    );
}

/// Builds world-source playback flags with one placement route.
fn world_sound_flags(placement: SoundPlaybackPlacement) -> SoundPlaybackFlags {
    SoundPlaybackFlags {
        simple: false,
        relative_to_microphone: false,
        channel: SoundChannel::Effects,
        placement,
    }
}

/// Converts one world rotation into gameplay sound-offset basis columns.
fn sound_source_orientation(rotation: SceneRotation) -> SoundSourceOrientation {
    let axis = |x: f32, y: f32, z: f32| {
        let point = rotation.rotate_position(RenderPosition::new(x, y, z));

        WorldVector::new(f64::from(point.x), f64::from(point.y), f64::from(point.z))
    };

    SoundSourceOrientation::from_axes(
        axis(1.0, 0.0, 0.0),
        axis(0.0, 1.0, 0.0),
        axis(0.0, 0.0, 1.0),
    )
}

/// Normalizes a listener right vector, falling back to engine +X.
fn normalize_listener_right(vector: WorldVector) -> WorldVector {
    let length = (vector.x * vector.x + vector.y * vector.y + vector.z * vector.z).sqrt();

    if length <= 1.0e-9 {
        return WorldVector::new(1.0, 0.0, 0.0);
    }

    WorldVector::new(vector.x / length, vector.y / length, vector.z / length)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use igix_gameplay::player::WorldVector;
    use igix_gameplay::{SoundChannel, SoundPlaybackRequest};

    use super::*;

    fn request() -> SoundPlaybackRequest {
        SoundPlaybackRequest {
            source_task_id: 42,
            leaf_index: 0,
            generation: 1,
            sample_key: "test".to_owned(),
            mix: igix_gameplay::SoundPlaybackMix {
                channel: SoundChannel::Effects,
                volume: 1.0,
                pitch: 1.0,
            },
            spatial: igix_gameplay::SoundPlaybackSpatial {
                min_distance: 1.0,
                max_distance: 10.0,
                looping: true,
                duration_seconds: None,
                simple: false,
                relative_to_microphone: true,
                position: WorldVector::new(0.0, 0.0, 0.0),
            },
        }
    }

    fn test_audio_state() -> (Arc<DecodedSample>, HostAudio) {
        let sample = Arc::new(DecodedSample::from_stereo_pcm(vec![16_384, 16_384]));

        (sample, HostAudio::new(true))
    }

    fn push_audio_state(audio: &mut HostAudio, sample: &Arc<DecodedSample>, queued_pcm: &[i16]) {
        audio
            .voices
            .push(HostVoice::new(&request(), Some(sample.clone())));
        audio
            .one_shots
            .push(HostVoice::new(&request(), Some(sample.clone())));
        audio.buffer.push_i16(queued_pcm);
    }

    #[test]
    fn mission_revision_resets_audio_state_on_same_level() {
        let (sample, mut audio) = test_audio_state();

        assert!(audio.begin_session("missions/location0/level1".to_owned(), 0));
        push_audio_state(&mut audio, &sample, &[16_384, -16_384]);
        audio.status_message_sends.insert(
            7,
            StatusMessageSendState {
                sent: true,
                sent_tick: 3,
            },
        );
        audio.vehicle_trigger_states.insert(
            VehicleTriggerKey {
                source_task_id: -1,
                leaf_index: 0,
            },
            true,
        );
        audio.vehicle_trigger_generation = 9;
        audio.music = Some(MusicVoice {
            sample: sample.clone(),
            cursor: 4,
        });
        audio.music_probed = true;
        assert!(!audio.begin_session("missions/location0/level1".to_owned(), 0));
        assert!(audio.begin_session("missions/location0/level1".to_owned(), 1));
        assert!(audio.voices.is_empty());
        assert!(audio.one_shots.is_empty());
        assert!(audio.status_message_sends.is_empty());
        assert!(audio.vehicle_trigger_states.is_empty());
        assert_eq!(audio.vehicle_trigger_generation, 0);
        assert!(audio.music.is_none());
        assert!(!audio.music_probed);
        assert_eq!(audio.buffer.queued_samples(), 0);
        assert!(audio.begin_session("missions/location0/level2".to_owned(), 1));
    }

    /// Asserts one cutscene edge drops queued voices, one-shots and PCM.
    fn assert_edge_mutes(
        audio: &mut HostAudio,
        sample: &Arc<DecodedSample>,
        active: bool,
        expected: CutsceneEdge,
    ) {
        push_audio_state(audio, sample, &[16_384, -16_384, 16_384]);
        assert_eq!(audio.cutscene_edge(active), expected);
        assert!(audio.voices.is_empty());
        assert!(audio.one_shots.is_empty());
        assert_eq!(audio.buffer.queued_samples(), 0);
    }

    #[test]
    fn cutscene_edges_mute_host_voices_and_queued_pcm() {
        let (sample, mut audio) = test_audio_state();

        assert_eq!(audio.cutscene_edge(false), CutsceneEdge::None);
        assert_edge_mutes(&mut audio, &sample, true, CutsceneEdge::Entered);
        assert_eq!(audio.cutscene_edge(true), CutsceneEdge::None);
        assert_edge_mutes(&mut audio, &sample, false, CutsceneEdge::Exited);
    }
}
