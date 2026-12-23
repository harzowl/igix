//! Conditional sound playback request helpers.

use crate::definitions::SoundPlaybackSpec;
use crate::flow::ConditionalSoundDrive;
use crate::player::WorldVector;
use crate::sound::{
    SoundChannel, SoundPlaybackFlags, SoundPlaybackMix, SoundPlaybackParameters,
    SoundPlaybackPlacement, SoundPlaybackRequest, SoundPlaybackSpatial,
};

/// Engine fallback maximum audible distance for unbounded simple material/trail samples.
pub(super) const ENGINE_SIMPLE_SOUND_MAX_DISTANCE: f32 = 60.0;

/// Raw project units per metre used by authored `DefineSound` offsets.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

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
            position.offset_by(spec_offset(spec, flags.placement)),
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

/// Converts one authored raw z-up offset into render-local metres.
pub(super) fn raw_offset_local(spec: &SoundPlaybackSpec) -> WorldVector {
    WorldVector::new(
        f64::from(spec.base.offset.x) / RAW_UNITS_PER_METRE,
        f64::from(spec.base.offset.z) / RAW_UNITS_PER_METRE,
        -f64::from(spec.base.offset.y) / RAW_UNITS_PER_METRE,
    )
}

/// Resolves the effective authored offset for one placement route.
pub(super) fn spec_offset(
    spec: &SoundPlaybackSpec,
    placement: SoundPlaybackPlacement,
) -> WorldVector {
    match placement {
        SoundPlaybackPlacement::Positioned => {
            if spec.offset_is_group_local {
                raw_offset_local(spec)
            } else {
                WorldVector::ZERO
            }
        }
        SoundPlaybackPlacement::OwnerTransformed { orientation } => {
            let offset = raw_offset_local(spec);

            orientation.map_or(offset, |orientation| orientation.rotate(offset))
        }
    }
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
                placement: drive.placement,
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
    use crate::definitions::{SoundBase, SoundOffset};
    use crate::sound::SoundSourceOrientation;

    fn spec(offset: SoundOffset, offset_is_group_local: bool) -> SoundPlaybackSpec {
        SoundPlaybackSpec {
            base: SoundBase {
                sample_key: "TEST".to_owned(),
                volume: 1.0,
                min_distance: 0.0,
                max_distance: 10.0,
                offset,
            },
            offset_is_group_local,
            looping: false,
            duration_seconds: None,
            graph: None,
            trigger: None,
            volume_param: -1,
            pitch_param: -1,
            key_param: -1,
        }
    }

    fn flags(placement: SoundPlaybackPlacement) -> SoundPlaybackFlags {
        SoundPlaybackFlags {
            simple: false,
            relative_to_microphone: false,
            channel: SoundChannel::Effects,
            placement,
        }
    }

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

    #[test]
    fn positioned_root_leaf_ignores_authored_offset() {
        let spec = spec(
            SoundOffset {
                x: 24_260_572.0,
                y: -56_117_744.0,
                z: 174_477_020.0,
            },
            false,
        );

        let request = SoundPlaybackRequest::build(
            1,
            0,
            &spec,
            WorldVector::new(2.0, 3.0, 4.0),
            flags(SoundPlaybackPlacement::Positioned),
            &SoundPlaybackParameters::default(),
        )
        .expect("request");

        assert_eq!(request.spatial.position, WorldVector::new(2.0, 3.0, 4.0));
    }

    #[test]
    fn group_child_offset_converts_raw_axes_and_metres() {
        let spec = spec(
            SoundOffset {
                x: 29_519.0,
                y: -479.049_68,
                z: 1_523.862_4,
            },
            true,
        );

        let request = SoundPlaybackRequest::build(
            1,
            0,
            &spec,
            WorldVector::new(10.0, 20.0, 30.0),
            flags(SoundPlaybackPlacement::Positioned),
            &SoundPlaybackParameters::default(),
        )
        .expect("request");

        assert!((request.spatial.position.x - (10.0 + 29_519.0 / 4096.0)).abs() < 1e-6);
        assert!((request.spatial.position.y - (20.0 + 1_523.862_4 / 4096.0)).abs() < 1e-6);
        assert!((request.spatial.position.z - (30.0 + 479.049_68 / 4096.0)).abs() < 1e-6);
    }

    #[test]
    fn owner_transform_rotates_authored_offset() {
        let spec = spec(
            SoundOffset {
                x: 4096.0,
                y: 0.0,
                z: 0.0,
            },
            false,
        );
        let orientation = SoundSourceOrientation::from_raw_angles(
            igix_mission::OrientationAngles::yaw(std::f32::consts::FRAC_PI_2),
        );

        let request = SoundPlaybackRequest::build(
            1,
            0,
            &spec,
            WorldVector::new(10.0, 0.0, 0.0),
            flags(SoundPlaybackPlacement::OwnerTransformed {
                orientation: Some(orientation),
            }),
            &SoundPlaybackParameters::default(),
        )
        .expect("request");

        assert!((request.spatial.position.x - 10.0).abs() < 1e-6);
        assert!(request.spatial.position.y.abs() < 1e-6);
        assert!((request.spatial.position.z + 1.0).abs() < 1e-6);
    }
}
