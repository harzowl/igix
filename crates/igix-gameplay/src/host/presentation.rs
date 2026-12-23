//! Audio, animation and scripted-object snapshots exposed by gameplay sessions.

use crate::definitions::SoundPlaybackSpec;
use crate::error::GameplayError;
use crate::flow::{
    AnimTaskDrive, ConditionalSoundDrive, CutsceneCameraPose, MissionFlowOutcome, ObjectVisibility,
    ScriptedObjectPose,
};
use crate::player::{CameraPose, CollisionWorld, PlayerHud, WorldVector};
use crate::sound::{
    SoundChannel, SoundPlaybackFlags, SoundPlaybackMix, SoundPlaybackParameters,
    SoundPlaybackPlacement, SoundPlaybackRequest, SoundPlaybackSpatial,
};

use super::GameplaySession;

mod sound;

use sound::{ENGINE_SIMPLE_SOUND_MAX_DISTANCE, append_sound_requests, spec_offset};

impl GameplaySession {
    /// Allocates one positive transient sound source task id.
    fn next_transient_sound_id(&mut self) -> i32 {
        let source_task_id = self.state.sound_state.next_transient_sound_id;

        self.state.sound_state.next_transient_sound_id = self
            .state
            .sound_state
            .next_transient_sound_id
            .wrapping_add(1);

        if self.state.sound_state.next_transient_sound_id == 0 {
            self.state.sound_state.next_transient_sound_id = 1;
        }

        source_task_id
    }

    /// Queues one named one-shot sound at a render-local position.
    pub(super) fn queue_effect_sound(
        &mut self,
        sound_name: &str,
        position: WorldVector,
        relative_to_microphone: bool,
    ) {
        let trimmed = sound_name.trim();

        if trimmed.is_empty() {
            return;
        }

        let specs = self.named_sound_specs(trimmed);

        if specs.is_empty() {
            let source_task_id = self.next_transient_sound_id();

            self.state
                .sound_state
                .pending_sound_requests
                .push(SoundPlaybackRequest {
                    source_task_id,
                    leaf_index: 0,
                    generation: 0,
                    sample_key: trimmed.to_owned(),
                    mix: SoundPlaybackMix {
                        channel: SoundChannel::Effects,
                        volume: 1.0,
                        pitch: 1.0,
                    },
                    spatial: SoundPlaybackSpatial {
                        min_distance: 0.0,
                        max_distance: ENGINE_SIMPLE_SOUND_MAX_DISTANCE,
                        looping: false,
                        duration_seconds: None,
                        simple: true,
                        relative_to_microphone,
                        position,
                    },
                });

            return;
        }

        let parameters = SoundPlaybackParameters::default();

        for (leaf_index, spec) in specs.iter().enumerate() {
            let source_task_id = self.next_transient_sound_id();

            if let Some(mut request) = SoundPlaybackRequest::build(
                source_task_id,
                leaf_index,
                spec,
                position,
                SoundPlaybackFlags {
                    simple: true,
                    relative_to_microphone,
                    channel: SoundChannel::Effects,
                    placement: SoundPlaybackPlacement::Positioned,
                },
                &parameters,
            ) {
                // Event sounds are submitted once and must stop at sample end
                // even if the named definition is authored as a loop.
                request.spatial.looping = false;
                self.state.sound_state.pending_sound_requests.push(request);
            }
        }
    }

    /// Resolves one authored animation-trigger sound name when present.
    #[must_use]
    pub fn animation_trigger_sound(&self, trigger_id: i32) -> Option<&str> {
        self.session_definitions
            .definitions
            .anim_triggers
            .iter()
            .find(|trigger| trigger.trigger_id == trigger_id)
            .and_then(crate::definitions::AnimTriggerDefinition::sound_name)
    }

    /// Queues one animation-trigger sound when its owning task is not container-hidden.
    pub fn queue_task_animation_trigger_sound(
        &mut self,
        raw_task_index: usize,
        trigger_id: i32,
        position: WorldVector,
    ) {
        if !self.raw_task_container_enabled(raw_task_index) {
            return;
        }

        self.queue_animation_trigger_sound(trigger_id, position);
    }

    /// Queues one authored animation-trigger sound at a render-local position.
    pub fn queue_animation_trigger_sound(&mut self, trigger_id: i32, position: WorldVector) {
        let Some(trigger) = self
            .session_definitions
            .definitions
            .anim_triggers
            .iter()
            .find(|trigger| trigger.trigger_id == trigger_id)
        else {
            return;
        };
        let Some(sound_name) = trigger.sound_name().map(str::to_owned) else {
            return;
        };
        let relative = trigger.trigger_flag();

        self.queue_effect_sound(&sound_name, position, relative);
    }

    /// Drains queued one-shot effect sounds for host playback.
    pub fn drain_transient_sound_requests(&mut self) -> Vec<SoundPlaybackRequest> {
        std::mem::take(&mut self.state.sound_state.pending_sound_requests)
    }

    /// Returns current weather overlay fade states in mission order.
    #[must_use]
    pub fn weather_states(&self) -> Vec<crate::flow::WeatherState> {
        self.session_flow.flow.weather_states()
    }

    /// Returns the authored explosion specification for a task id when present.
    #[must_use]
    pub fn explosion_spec(&self, task_id: i32) -> Option<&crate::flow::ExplosionSpec> {
        self.session_flow.flow.explosion_spec(task_id)
    }

    /// Returns current `AnimTask` parameter-stream snapshots.
    #[must_use]
    pub fn anim_task_drives(&self) -> Vec<AnimTaskDrive> {
        self.session_flow.flow.anim_task_drives()
    }

    /// Reports whether every ancestor conditional container enables one raw task.
    #[must_use]
    pub fn raw_task_container_enabled(&self, raw_task_index: usize) -> bool {
        self.session_flow
            .flow
            .raw_task_container_enabled(raw_task_index)
    }

    /// Returns active rotation clocks for loaded rotating objects.
    #[must_use]
    pub fn rotating_object_clocks(&self) -> Vec<crate::flow::RotatingObjectClock> {
        self.session_flow.flow.rotating_object_clocks()
    }

    /// Returns one vehicle task's evaluated `Play sound` gate by raw task index.
    #[must_use]
    pub fn vehicle_play_sound(&self, raw_task_index: usize) -> Option<bool> {
        self.session_flow.flow.vehicle_play_sound(raw_task_index)
    }

    /// Returns one vehicle task's evaluated `Open door` gate by raw task index.
    #[must_use]
    pub fn vehicle_open_door(&self, raw_task_index: usize) -> Option<bool> {
        self.session_flow.flow.vehicle_open_door(raw_task_index)
    }

    /// Returns one vehicle task's evaluated `Can fire` gate by raw task index.
    #[must_use]
    pub fn vehicle_can_fire(&self, raw_task_index: usize) -> Option<bool> {
        self.session_flow.flow.vehicle_can_fire(raw_task_index)
    }

    /// Returns one train task's evaluated `Play Sound` gate by raw task index.
    #[must_use]
    pub fn train_play_sound(&self, raw_task_index: usize) -> Option<bool> {
        self.session_flow.flow.train_play_sound(raw_task_index)
    }

    /// Returns active resolved conditional sound playback requests.
    /// Returns current conditional sound condition latches and configurations.
    #[must_use]
    pub fn conditional_sound_drives(&self) -> Vec<ConditionalSoundDrive> {
        self.session_flow.flow.conditional_sound_drives()
    }

    /// Returns active resolved conditional sound playback requests.
    #[must_use]
    pub fn sound_playback_requests(&self) -> Vec<SoundPlaybackRequest> {
        let drives = self.session_flow.flow.conditional_sound_drives();
        let object_drives = self.session_flow.flow.object_sound_drives();
        let mut requests = Vec::new();

        for drive in drives.into_iter().chain(object_drives) {
            if !drive.running || !drive.playback.started || !drive.playback.playing {
                continue;
            }

            append_sound_requests(&self.resolved_sound_specs(&drive), &drive, &mut requests);
        }

        self.append_ambient_sound_requests(&mut requests);
        self.append_player_fire_loop_requests(&mut requests);

        requests
    }

    /// Appends active ambient-area beds using their authored looping flags.
    fn append_ambient_sound_requests(&self, requests: &mut Vec<SoundPlaybackRequest>) {
        const AMBIENT_SOUND_SOURCE_BASE: i32 = i32::MIN + 1024;

        for ambient in self.session_flow.flow.ambient_area_sounds() {
            let source_id = AMBIENT_SOUND_SOURCE_BASE.wrapping_add(ambient.raw_task_index as i32);
            let specs = self.named_sound_specs(&ambient.sound_name);
            let parameters = SoundPlaybackParameters::default();

            for (leaf_index, spec) in specs.iter().enumerate() {
                let position = ambient
                    .position
                    .offset_by(spec_offset(spec, SoundPlaybackPlacement::Positioned));
                let mut request = SoundPlaybackRequest::from_spec(
                    source_id,
                    leaf_index,
                    spec,
                    position,
                    false,
                    false,
                    &parameters,
                );
                request.generation = ambient.generation;
                request.mix.volume *= ambient.volume;
                requests.push(request);
            }
        }
    }

    /// Appends the active automatic-weapon fire loop as a persistent voice request.
    fn append_player_fire_loop_requests(&self, requests: &mut Vec<SoundPlaybackRequest>) {
        const PLAYER_FIRE_LOOP_SOURCE_ID: i32 = i32::MIN + 1;

        let Some(active) = &self.state.sound_state.player_fire_loop else {
            return;
        };

        let mut specs = self.named_sound_specs(&active.sound_name);
        let fallback = specs.is_empty();

        if fallback {
            specs.push(SoundPlaybackSpec::simple_stream(active.sound_name.clone()));
        }

        let parameters = SoundPlaybackParameters::default();

        for (leaf_index, spec) in specs.iter().enumerate() {
            let position = active
                .position
                .offset_by(spec_offset(spec, SoundPlaybackPlacement::Positioned));
            let mut request = SoundPlaybackRequest::from_spec(
                PLAYER_FIRE_LOOP_SOURCE_ID,
                leaf_index,
                spec,
                position,
                true,
                false,
                &parameters,
            );
            request.generation = active.generation;
            request.spatial.looping = if fallback { true } else { spec.looping };
            requests.push(request);
        }
    }

    /// Resolves leaf playback specs for one conditional sound drive.
    #[must_use]
    pub fn resolved_sound_specs(&self, drive: &ConditionalSoundDrive) -> Vec<SoundPlaybackSpec> {
        if drive.playback.simple {
            return vec![SoundPlaybackSpec::simple_stream(
                drive.playback.sound_name.clone(),
            )];
        }

        let mission = self
            .state
            .dynamic_state
            .mission_context
            .sounds
            .as_ref()
            .map_or_else(Vec::new, |catalog| {
                catalog.playback_specs(&drive.playback.sound_name)
            });

        if !mission.is_empty() {
            return mission;
        }

        self.session_definitions
            .definitions
            .sounds
            .playback_specs(&drive.playback.sound_name)
    }

    /// Resolves one named sound definition into leaf playback specs.
    #[must_use]
    pub fn named_sound_specs(&self, sound_name: &str) -> Vec<SoundPlaybackSpec> {
        let exact = self.sound_specs_with(sound_name, false);

        if !exact.is_empty() {
            return exact;
        }

        let trimmed = sound_name.trim();

        if trimmed.is_empty() {
            return Vec::new();
        }

        if trimmed != sound_name {
            let trimmed_specs = self.sound_specs_with(trimmed, false);

            if !trimmed_specs.is_empty() {
                return trimmed_specs;
            }
        }

        self.sound_specs_with(trimmed, true)
    }

    /// Resolves one sound definition from mission then common catalogs.
    fn sound_specs_with(
        &self,
        sound_name: &str,
        ignore_ascii_case: bool,
    ) -> Vec<SoundPlaybackSpec> {
        let mission = self
            .state
            .dynamic_state
            .mission_context
            .sounds
            .as_ref()
            .map_or_else(Vec::new, |catalog| {
                catalog.playback_specs_matching(sound_name, ignore_ascii_case)
            });

        if !mission.is_empty() {
            return mission;
        }

        self.session_definitions
            .definitions
            .sounds
            .playback_specs_matching(sound_name, ignore_ascii_case)
    }

    /// Builds one-shot non-spatial playback requests for one status sound.
    #[must_use]
    pub fn status_sound_playback_requests(
        &self,
        task_id: i32,
        sound_name: &str,
    ) -> Vec<SoundPlaybackRequest> {
        self.named_sound_requests_with_parameters(
            task_id,
            sound_name,
            WorldVector::new(0.0, 0.0, 0.0),
            true,
            true,
            &SoundPlaybackParameters::default(),
        )
    }

    /// Builds one playback request for an exact leaf spec and runtime parameters.
    #[must_use]
    pub fn sound_playback_request_for_spec(
        &self,
        task_id: i32,
        leaf_index: usize,
        spec: &SoundPlaybackSpec,
        position: WorldVector,
        flags: SoundPlaybackFlags,
        parameters: &SoundPlaybackParameters,
    ) -> Option<SoundPlaybackRequest> {
        SoundPlaybackRequest::build(task_id, leaf_index, spec, position, flags, parameters)
    }

    /// Resolves one named sound definition using runtime sound parameters.
    #[must_use]
    pub fn named_sound_requests_with_parameters(
        &self,
        task_id: i32,
        sound_name: &str,
        position: WorldVector,
        simple: bool,
        relative_to_microphone: bool,
        parameters: &SoundPlaybackParameters,
    ) -> Vec<SoundPlaybackRequest> {
        let specs = self.named_sound_specs(sound_name);
        let mut requests = Vec::with_capacity(specs.len());

        for (leaf_index, spec) in specs.iter().enumerate() {
            let flags = SoundPlaybackFlags {
                simple,
                relative_to_microphone,
                channel: if simple {
                    SoundChannel::Speech
                } else {
                    SoundChannel::Effects
                },
                placement: SoundPlaybackPlacement::Positioned,
            };

            if let Some(request) =
                SoundPlaybackRequest::build(task_id, leaf_index, spec, position, flags, parameters)
            {
                requests.push(request);
            }
        }

        requests
    }

    /// Loads raw ILSF sample bytes for one sound key.
    pub fn load_sound_sample(&self, sample_key: &str) -> Result<Option<Vec<u8>>, GameplayError> {
        Ok(self
            .session_runtime
            .sound_bank
            .sample(sample_key)?
            .map(|bytes| bytes.to_vec()))
    }

    /// Loads raw ILSF bytes for the mission looping music sample when present.
    pub fn load_mission_music_sample(&self) -> Result<Option<Vec<u8>>, GameplayError> {
        self.load_sound_sample("game_music")
    }

    /// Returns the manifest level resource path for the loaded mission.
    #[must_use]
    pub fn level_resource_path(&self) -> &str {
        &self
            .session_mission
            .mission
            .world_state
            .manifest
            .level_resource_path
    }

    /// Returns whether the mission script currently allows menu input.
    #[must_use]
    pub fn menu_enabled(&self) -> bool {
        self.session_flow.flow.menu_enabled()
    }

    /// Returns whether the mission script currently enables music playback.
    #[must_use]
    pub fn music_enabled(&self) -> bool {
        self.session_flow.flow.music_enabled()
    }

    /// Returns the scripted music volume.
    #[must_use]
    pub fn music_volume(&self) -> f64 {
        self.session_flow.flow.music_volume()
    }

    /// Returns the scripted sound-effect volume.
    #[must_use]
    pub fn sfx_volume(&self) -> f64 {
        self.session_flow.flow.sfx_volume()
    }

    /// Returns current scripted door and elevator poses.
    #[must_use]
    pub fn scripted_object_poses(&self) -> Vec<ScriptedObjectPose> {
        self.session_flow.flow.scripted_object_poses()
    }

    /// Returns current script-driven object and overlay visibility states.
    #[must_use]
    pub fn object_visibilities(&self) -> Vec<ObjectVisibility> {
        self.session_flow.flow.object_visibilities()
    }

    /// Returns raw task indices whose scene placement is hidden this frame.
    #[must_use]
    pub fn hidden_raw_tasks(&self) -> Vec<usize> {
        let mut hidden = self.session_flow.flow.container_hidden_raw_tasks();

        hidden.extend(
            self.session_flow
                .flow
                .object_visibilities()
                .into_iter()
                .filter(|visibility| !visibility.visible)
                .map(|visibility| visibility.raw_task_index),
        );
        hidden.sort_unstable();
        hidden.dedup();

        hidden
    }

    /// Reports whether the scripted binocular overlay holder is visible.
    #[must_use]
    pub fn binocular_overlay_visible(&self) -> bool {
        self.session_flow
            .flow
            .object_visibilities()
            .into_iter()
            .any(|visibility| visibility.is_binocular_overlay() && visibility.visible)
    }

    /// Returns the player HUD snapshot.
    #[must_use]
    pub fn hud(&self) -> PlayerHud {
        self.session_player.player.hud()
    }

    /// Returns the last camera pose resolved by a controller step.
    #[must_use]
    pub fn camera_pose(&self) -> CameraPose {
        self.session_camera.last_camera
    }

    /// Returns a fresh camera pose from current player state for frame rendering.
    #[must_use]
    pub fn camera_pose_with_world(&self, world: &CollisionWorld) -> CameraPose {
        self.session_player.player.camera_pose(world)
    }

    /// Pauses or resumes player simulation while preserving state.
    pub fn set_paused(&mut self, paused: bool) {
        self.session_player.player.set_paused(paused);
    }

    /// Applies mouse look deltas to the player camera or mounted stationary gun.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        if self.session_flow.flow.cutscene_active() {
            return;
        }

        if self.session_mount.mount.mounted() {
            self.session_mount.mount.aim(yaw_delta, pitch_delta);
            self.refresh_stationary_gun_view();

            return;
        }

        self.session_player.player.look(yaw_delta, pitch_delta);
    }

    /// Reports whether a scripted cutscene is actively playing.
    #[must_use]
    pub fn cutscene_active(&self) -> bool {
        self.session_flow.flow.cutscene_active()
    }

    /// Returns the current interpolated cutscene camera pose when active.
    #[must_use]
    pub fn cutscene_camera_pose(&self) -> Option<CutsceneCameraPose> {
        self.session_flow.flow.cutscene_camera_pose()
    }

    /// Updates the script-visible cutscene break key state.
    pub fn set_break_cutscene_key(&mut self, pressed: bool) {
        self.session_flow.flow.set_break_cutscene_key(pressed);
    }

    /// Recomputes the active cutscene camera pose from current task positions.
    pub fn refresh_cutscene_camera(&mut self) {
        self.session_flow.flow.refresh_cutscene_camera();
    }

    /// Returns current flow outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.session_flow.flow.outcome()
    }

    /// Returns current mission tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.session_flow.flow.tick()
    }

    /// Returns the monotonic revision incremented by retry and mission advance.
    #[must_use]
    pub fn mission_revision(&self) -> u64 {
        self.state.dynamic_state.runtime_trackers.mission_revision
    }

    /// Returns the current relative mission path.
    #[must_use]
    pub fn mission_path(&self) -> &str {
        &self.state.dynamic_state.mission_context.rel
    }
}
