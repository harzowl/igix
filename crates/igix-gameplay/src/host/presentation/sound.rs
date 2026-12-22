//! Conditional sound playback request helpers.

use crate::definitions::SoundPlaybackSpec;
use crate::flow::ConditionalSoundDrive;
use crate::player::WorldVector;
use crate::sound::{
    SoundChannel, SoundPlaybackFlags, SoundPlaybackMix, SoundPlaybackParameters,
    SoundPlaybackRequest, SoundPlaybackSpatial,
};

/// Engine fallback maximum audible distance for unbounded simple material/trail samples.
pub(super) const ENGINE_SIMPLE_SOUND_MAX_DISTANCE: f32 = 60.0;

/// Builds one playback request from an authored sound playback spec.
impl SoundPlaybackRequest {
    /// Builds one configured request for a leaf when its trigger condition fires.
    pub(super) fn build(
        task_id: i32,
        leaf_index: usize,
        spec: &SoundPlaybackSpec,
        position: WorldVector,
        flags: SoundPlaybackFlags,
        parameters: &SoundPlaybackParameters,
    ) -> Option<Self> {
        if !spec.triggered_by(parameters) {
            return None;
        }

        let mut request = Self::from_spec(
            task_id,
            leaf_index,
            spec,
            position.offset_by(spec_offset(spec)),
            flags.simple,
            flags.relative_to_microphone,
            parameters,
        );
        request.mix.channel = flags.channel;

        Some(request)
    }

    /// Builds one playback request from an authored sound playback spec.
    pub(super) fn from_spec(
        task_id: i32,
        leaf_index: usize,
        spec: &SoundPlaybackSpec,
        position: WorldVector,
        simple: bool,
        relative_to_microphone: bool,
        parameters: &SoundPlaybackParameters,
    ) -> SoundPlaybackRequest {
        Self {
            source_task_id: task_id,
            leaf_index,
            generation: 0,
            sample_key: spec.sample_key_with_parameters(parameters),
            mix: SoundPlaybackMix {
                channel: SoundChannel::Effects,
                volume: spec.volume_with_parameters(parameters),
                pitch: spec.pitch_with_parameters(parameters),
            },
            spatial: SoundPlaybackSpatial {
                min_distance: spec.base.min_distance,
                max_distance: spec.base.max_distance,
                looping: spec.looping,
                duration_seconds: spec.duration_seconds,
                simple,
                relative_to_microphone,
                position,
            },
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
    let parameters = SoundPlaybackParameters::default();

    for (leaf_index, spec) in specs.iter().enumerate() {
        let Some(mut request) = SoundPlaybackRequest::build(
            drive.sound_task_id,
            leaf_index,
            spec,
            drive.position,
            SoundPlaybackFlags {
                simple: drive.playback.simple,
                relative_to_microphone: drive.playback.relative_to_microphone,
                channel: if drive.playback.simple {
                    SoundChannel::Speech
                } else {
                    SoundChannel::Effects
                },
            },
            &parameters,
        ) else {
            continue;
        };
        request.generation = drive.playback.generation;
        requests.push(request);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_spec_requests_keep_authored_looping() {
        let mut spec = SoundPlaybackSpec::simple_stream("LOOP_SAMPLE".to_owned());
        spec.looping = true;

        let request = SoundPlaybackRequest::from_spec(
            7,
            0,
            &spec,
            WorldVector::ZERO,
            true,
            false,
            &SoundPlaybackParameters::default(),
        );

        assert!(request.spatial.looping);
        assert_eq!(request.sample_key, "LOOP_SAMPLE");
    }
}
