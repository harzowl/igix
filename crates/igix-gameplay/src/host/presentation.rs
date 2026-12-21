//! Audio, animation and scripted-object snapshots exposed by gameplay sessions.

use crate::definitions::{SoundBase, SoundOffset, SoundPlaybackSpec};
use crate::error::GameplayError;
use crate::flow::{
    AnimTaskDrive, ConditionalSoundDrive, CutsceneCameraPose, MissionFlowOutcome, ObjectVisibility,
    ScriptedObjectPose,
};
use crate::player::{CameraPose, CollisionWorld, PlayerHud, WorldVector};
use crate::sound::SoundPlaybackRequest;

use super::GameplaySession;

/// Engine fallback maximum audible distance for unbounded simple material/trail samples.
const ENGINE_SIMPLE_SOUND_MAX_DISTANCE: f32 = 60.0;

/// Builds one playback request from an authored sound playback spec.
fn request_from_spec(
    task_id: i32,
    leaf_index: usize,
    spec: &SoundPlaybackSpec,
    position: WorldVector,
    simple: bool,
    relative_to_microphone: bool,
) -> SoundPlaybackRequest {
    SoundPlaybackRequest {
        source_task_id: task_id,
        leaf_index,
        generation: 0,
        sample_key: spec.base.sample_key.clone(),
        position,
        volume: spec.base.volume,
        min_distance: spec.base.min_distance,
        max_distance: spec.base.max_distance,
        looping: false,
        duration_seconds: spec.duration_seconds,
        simple,
        relative_to_microphone,
    }
}

/// Returns the authored sound offset in render-local world space.
fn spec_offset(spec: &SoundPlaybackSpec) -> WorldVector {
    WorldVector::new(
        f64::from(spec.base.offset.x),
        f64::from(spec.base.offset.y),
        f64::from(spec.base.offset.z),
    )
}

impl GameplaySession {
    /// Allocates one positive transient sound source task id.
    fn next_transient_sound_id(&mut self) -> i32 {
        let source_task_id = self.next_transient_sound_id;

        self.next_transient_sound_id = self.next_transient_sound_id.wrapping_add(1);

        if self.next_transient_sound_id == 0 {
            self.next_transient_sound_id = 1;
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

            self.pending_sound_requests.push(SoundPlaybackRequest {
                source_task_id,
                leaf_index: 0,
                generation: 0,
                sample_key: trimmed.to_owned(),
                position,
                volume: 1.0,
                min_distance: 0.0,
                max_distance: ENGINE_SIMPLE_SOUND_MAX_DISTANCE,
                looping: false,
                duration_seconds: None,
                simple: true,
                relative_to_microphone,
            });

            return;
        }

        for (leaf_index, spec) in specs.iter().enumerate() {
            let source_task_id = self.next_transient_sound_id();

            self.pending_sound_requests.push(request_from_spec(
                source_task_id,
                leaf_index,
                spec,
                position.offset_by(spec_offset(spec)),
                true,
                relative_to_microphone,
            ));
        }
    }

    /// Drains queued one-shot effect sounds for host playback.
    pub fn drain_transient_sound_requests(&mut self) -> Vec<SoundPlaybackRequest> {
        std::mem::take(&mut self.pending_sound_requests)
    }

    /// Returns current weather overlay fade states in mission order.
    #[must_use]
    pub fn weather_states(&self) -> Vec<crate::flow::WeatherState> {
        self.flow.weather_states()
    }

    /// Returns the authored explosion specification for a task id when present.
    #[must_use]
    pub fn explosion_spec(&self, task_id: i32) -> Option<&crate::flow::ExplosionSpec> {
        self.flow.explosion_spec(task_id)
    }

    /// Returns current `AnimTask` parameter-stream snapshots.
    #[must_use]
    pub fn anim_task_drives(&self) -> Vec<AnimTaskDrive> {
        self.flow.anim_task_drives()
    }

    /// Returns active resolved conditional sound playback requests.
    /// Returns current conditional sound condition latches and configurations.
    #[must_use]
    pub fn conditional_sound_drives(&self) -> Vec<ConditionalSoundDrive> {
        self.flow.conditional_sound_drives()
    }

    /// Returns active resolved conditional sound playback requests.
    #[must_use]
    pub fn sound_playback_requests(&self) -> Vec<SoundPlaybackRequest> {
        let drives = self.flow.conditional_sound_drives();
        let mut requests = Vec::new();

        for drive in drives {
            if !drive.running || !drive.started || !drive.playing {
                continue;
            }

            append_sound_requests(&self.resolved_sound_specs(&drive), &drive, &mut requests);
        }

        requests
    }

    /// Resolves leaf playback specs for one conditional sound drive.
    #[must_use]
    pub fn resolved_sound_specs(&self, drive: &ConditionalSoundDrive) -> Vec<SoundPlaybackSpec> {
        let mission = self
            .mission_sounds
            .as_ref()
            .map_or_else(Vec::new, |catalog| {
                catalog.playback_specs(&drive.sound_name)
            });

        if !mission.is_empty() {
            return mission;
        }

        let common = self.definitions.sounds.playback_specs(&drive.sound_name);

        if !common.is_empty() || !drive.simple {
            return common;
        }

        vec![SoundPlaybackSpec {
            base: SoundBase {
                sample_key: drive.sound_name.clone(),
                offset: SoundOffset {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                volume: 1.0,
                min_distance: 0.0,
                max_distance: 0.0,
            },
            looping: false,
            duration_seconds: None,
        }]
    }

    /// Resolves one named sound definition into leaf playback specs.
    #[must_use]
    pub fn named_sound_specs(&self, sound_name: &str) -> Vec<SoundPlaybackSpec> {
        let mission = self
            .mission_sounds
            .as_ref()
            .map_or_else(Vec::new, |catalog| catalog.playback_specs(sound_name));

        if !mission.is_empty() {
            return mission;
        }

        let common = self.definitions.sounds.playback_specs(sound_name);

        if !common.is_empty() {
            return common;
        }

        let trimmed = sound_name.trim();

        if trimmed != sound_name {
            let mission = self
                .mission_sounds
                .as_ref()
                .map_or_else(Vec::new, |catalog| catalog.playback_specs(trimmed));

            if !mission.is_empty() {
                return mission;
            }

            return self.definitions.sounds.playback_specs(trimmed);
        }

        Vec::new()
    }

    /// Builds one-shot non-spatial playback requests for one status sound.
    #[must_use]
    pub fn status_sound_playback_requests(
        &self,
        task_id: i32,
        sound_name: &str,
    ) -> Vec<SoundPlaybackRequest> {
        let specs = self.named_sound_specs(sound_name);
        let mut requests = Vec::with_capacity(specs.len());

        for (leaf_index, spec) in specs.iter().enumerate() {
            requests.push(request_from_spec(
                task_id,
                leaf_index,
                spec,
                spec_offset(spec),
                true,
                true,
            ));
        }

        requests
    }

    /// Loads raw ILSF sample bytes for one sound key.
    pub fn load_sound_sample(&self, sample_key: &str) -> Result<Option<Vec<u8>>, GameplayError> {
        Ok(self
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
        &self.mission.manifest.level_resource_path
    }

    /// Returns whether the mission script currently allows menu input.
    #[must_use]
    pub fn menu_enabled(&self) -> bool {
        self.flow.menu_enabled()
    }

    /// Returns whether the mission script currently enables music playback.
    #[must_use]
    pub fn music_enabled(&self) -> bool {
        self.flow.music_enabled()
    }

    /// Returns the scripted music volume.
    #[must_use]
    pub fn music_volume(&self) -> f64 {
        self.flow.music_volume()
    }

    /// Returns the scripted sound-effect volume.
    #[must_use]
    pub fn sfx_volume(&self) -> f64 {
        self.flow.sfx_volume()
    }

    /// Returns current scripted door and elevator poses.
    #[must_use]
    pub fn scripted_object_poses(&self) -> Vec<ScriptedObjectPose> {
        self.flow.scripted_object_poses()
    }

    /// Returns current script-driven object and overlay visibility states.
    #[must_use]
    pub fn object_visibilities(&self) -> Vec<ObjectVisibility> {
        self.flow.object_visibilities()
    }

    /// Returns raw task indices whose scene placement is hidden this frame.
    #[must_use]
    pub fn hidden_raw_tasks(&self) -> Vec<usize> {
        let mut hidden = self.flow.container_hidden_raw_tasks();

        hidden.extend(
            self.flow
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
        self.flow
            .object_visibilities()
            .into_iter()
            .any(|visibility| visibility.is_binocular_overlay() && visibility.visible)
    }

    /// Returns the player HUD snapshot.
    #[must_use]
    pub fn hud(&self) -> PlayerHud {
        self.player.hud()
    }

    /// Returns the last camera pose resolved by a controller step.
    #[must_use]
    pub fn camera_pose(&self) -> CameraPose {
        self.last_camera
    }

    /// Returns a fresh camera pose from current player state for frame rendering.
    #[must_use]
    pub fn camera_pose_with_world(&self, world: &CollisionWorld) -> CameraPose {
        self.player.camera_pose(world)
    }

    /// Pauses or resumes player simulation while preserving state.
    pub fn set_paused(&mut self, paused: bool) {
        self.player.set_paused(paused);
    }

    /// Applies mouse look deltas to the player camera.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        if self.flow.cutscene_active() {
            return;
        }

        self.player.look(yaw_delta, pitch_delta);
    }

    /// Reports whether a scripted cutscene is actively playing.
    #[must_use]
    pub fn cutscene_active(&self) -> bool {
        self.flow.cutscene_active()
    }

    /// Returns the current interpolated cutscene camera pose when active.
    #[must_use]
    pub fn cutscene_camera_pose(&self) -> Option<CutsceneCameraPose> {
        self.flow.cutscene_camera_pose()
    }

    /// Updates the script-visible cutscene break key state.
    pub fn set_break_cutscene_key(&mut self, pressed: bool) {
        self.flow.set_break_cutscene_key(pressed);
    }

    /// Returns current flow outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.flow.outcome()
    }

    /// Returns current mission tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.flow.tick()
    }

    /// Returns the current relative mission path.
    #[must_use]
    pub fn mission_path(&self) -> &str {
        &self.mission_rel
    }
}

/// Converts resolved leaf specs into host-facing playback requests.
fn append_sound_requests(
    specs: &[SoundPlaybackSpec],
    drive: &ConditionalSoundDrive,
    requests: &mut Vec<SoundPlaybackRequest>,
) {
    for (leaf_index, spec) in specs.iter().enumerate() {
        let mut request = request_from_spec(
            drive.sound_task_id,
            leaf_index,
            spec,
            drive.position.offset_by(spec_offset(spec)),
            drive.simple,
            drive.relative_to_microphone,
        );
        request.generation = drive.generation;
        request.looping = spec.looping;
        requests.push(request);
    }
}
