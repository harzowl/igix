//! Conditional sound playback request helpers.

use crate::definitions::SoundPlaybackSpec;
use crate::flow::ConditionalSoundDrive;
use crate::player::WorldVector;
use crate::sound::SoundPlaybackRequest;

/// Engine fallback maximum audible distance for unbounded simple material/trail samples.
pub(super) const ENGINE_SIMPLE_SOUND_MAX_DISTANCE: f32 = 60.0;

/// Builds one playback request from an authored sound playback spec.
impl SoundPlaybackRequest {
    /// Builds one playback request from an authored sound playback spec.
    pub(super) fn from_spec(
        task_id: i32,
        leaf_index: usize,
        spec: &SoundPlaybackSpec,
        position: WorldVector,
        simple: bool,
        relative_to_microphone: bool,
    ) -> SoundPlaybackRequest {
        Self {
            source_task_id: task_id,
            leaf_index,
            generation: 0,
            sample_key: spec.base.sample_key.clone(),
            volume: spec.base.volume,
            min_distance: spec.base.min_distance,
            max_distance: spec.base.max_distance,
            looping: false,
            duration_seconds: spec.duration_seconds,
            simple,
            relative_to_microphone,
            position,
        }
    }
}

/// Returns the authored sound offset in render-local world space.
pub(super) fn spec_offset(spec: &SoundPlaybackSpec) -> WorldVector {
    WorldVector::new(
        f64::from(spec.base.offset.x),
        f64::from(spec.base.offset.y),
        f64::from(spec.base.offset.z),
    )
}

/// Converts resolved leaf specs into host-facing playback requests.
pub(super) fn append_sound_requests(
    specs: &[SoundPlaybackSpec],
    drive: &ConditionalSoundDrive,
    requests: &mut Vec<SoundPlaybackRequest>,
) {
    for (leaf_index, spec) in specs.iter().enumerate() {
        let mut request = SoundPlaybackRequest::from_spec(
            drive.sound_task_id,
            leaf_index,
            spec,
            drive.position.offset_by(spec_offset(spec)),
            drive.playback.simple,
            drive.playback.relative_to_microphone,
        );
        request.generation = drive.playback.generation;
        request.looping = spec.looping;
        requests.push(request);
    }
}
