//! Cutscene camera spline interpolation and basis sampling.

use std::collections::HashMap;

use igix_core::{EnginePosition, RawPosition};

use crate::coords::RawPositionExt;

use super::cutscene::{CutsceneTimeline, EditCameraKeyframe};
use super::cutscene_basis::CutsceneBasis;
use super::types::{CutsceneCameraPose, CutsceneFilterColor};

/// Interpolated raw timeline values at one cutscene playback time.
struct CameraSample {
    /// Interpolated raw z-up camera position.
    position: RawPosition,

    /// Interpolated Alpha Euler angle in radians.
    alpha: f64,

    /// Interpolated Beta Euler angle in radians.
    beta: f64,

    /// Interpolated Gamma Euler angle in radians.
    gamma: f64,

    /// Interpolated field-of-view multiplier.
    fov: f64,

    /// Interpolated line/band filter strength.
    noise: f64,

    /// Interpolated camera-shake strength.
    camera_shake: f64,

    /// Interpolated RGB filter tint.
    filter_color: CutsceneFilterColor,

    /// Selected keyframe used for link and target references.
    current: EditCameraKeyframe,
}

/// Four consecutive keyframe values or times used for camera spline interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SplineSamples {
    /// Value at the first surrounding keyframe.
    first: f64,

    /// Value at the second surrounding keyframe.
    second: f64,

    /// Value at the third surrounding keyframe.
    third: f64,

    /// Value at the fourth surrounding keyframe.
    fourth: f64,
}

/// Four consecutive keyframe values for one interpolated camera property.
type SplineValues = SplineSamples;

/// Four consecutive keyframe start times in seconds for spline tangent scaling.
type SplineTimes = SplineSamples;

/// Ordered four-keyframe window used by camera cubic interpolation.
struct CameraWindow<'a> {
    /// First surrounding keyframe used for the leading tangent.
    first: &'a EditCameraKeyframe,

    /// Current keyframe containing link and target references.
    second: &'a EditCameraKeyframe,

    /// Next surrounding keyframe used for the trailing tangent.
    third: &'a EditCameraKeyframe,

    /// Final surrounding keyframe used for the trailing tangent.
    fourth: &'a EditCameraKeyframe,
}

/// Selected keyframe index and surrounding interpolation window.
struct SelectedKeyframes<'a> {
    /// Index of the keyframe at or before the requested playback time.
    index: usize,

    /// Four surrounding keyframes with smooth neighbors substituted.
    samples: CameraWindow<'a>,
}

/// Applies the reference cubic Hermite interpolation to four timeline samples.
fn interpolate_spline(values: SplineValues, times: SplineTimes, sample_time: f64) -> f64 {
    let curve_outgoing_tangent = if times.third - times.first == 0.0 {
        0.0
    } else {
        (values.third - values.first)
            * 0.5
            * (((times.second - times.first) + (times.second - times.first))
                / (times.third - times.first))
    };
    let curve_incoming_tangent = if times.fourth - times.second == 0.0 {
        0.0
    } else {
        (((times.third - times.second) + (times.third - times.second))
            / (times.fourth - times.second))
            * (values.fourth - values.second)
            * 0.5
    };
    let parameter = if times.third - times.second == 0.0 {
        0.0
    } else {
        (sample_time - times.second) / (times.third - times.second)
    };
    let constant = values.second;
    let linear = curve_outgoing_tangent;
    let quadratic =
        2.0 * values.second - 2.0 * values.third + curve_outgoing_tangent + curve_incoming_tangent;
    let cubic = 3.0 * values.third
        - 3.0 * values.second
        - 2.0 * curve_outgoing_tangent
        - curve_incoming_tangent;

    parameter * linear
        + parameter * parameter * cubic
        + parameter * parameter * parameter * quadratic
        + constant
}

/// Selects the four surrounding keyframes with disabled smooth neighbors substituted.
fn select_samples(cameras: &[EditCameraKeyframe], sample_time: f64) -> SelectedKeyframes<'_> {
    let last = cameras.len().saturating_sub(1);
    let mut selected = 0;

    for (index, camera) in cameras.iter().enumerate() {
        if sample_time < camera.motion.start_time {
            selected = index.saturating_sub(1);
            break;
        }

        selected = index;
    }

    let mut indices = [
        selected.saturating_sub(1).min(last),
        selected.min(last),
        (selected + 1).min(last),
        (selected + 2).min(last),
    ];

    if !cameras[indices[0]].motion.smooth_to_next {
        indices[0] = indices[1];
    }

    if !cameras[indices[1]].motion.smooth_to_next {
        indices[2] = indices[1];
    }

    if !cameras[indices[2]].motion.smooth_to_next {
        indices[3] = indices[2];
    }

    SelectedKeyframes {
        index: selected,
        samples: CameraWindow {
            first: &cameras[indices[0]],
            second: &cameras[indices[1]],
            third: &cameras[indices[2]],
            fourth: &cameras[indices[3]],
        },
    }
}

/// Reads one keyframe field across four selected samples.
fn field_values(samples: &CameraWindow<'_>, field: fn(&EditCameraKeyframe) -> f64) -> SplineValues {
    SplineValues {
        first: field(samples.first),
        second: field(samples.second),
        third: field(samples.third),
        fourth: field(samples.fourth),
    }
}

/// Interpolates the raw camera position from four selected keyframes.
fn interpolate_position(
    samples: &CameraWindow<'_>,
    times: SplineTimes,
    sample_time: f64,
) -> RawPosition {
    let x = field_values(samples, |camera| camera.position.x);
    let y = field_values(samples, |camera| camera.position.y);
    let z = field_values(samples, |camera| camera.position.z);

    RawPosition {
        x: interpolate_spline(x, times, sample_time),
        y: interpolate_spline(y, times, sample_time),
        z: interpolate_spline(z, times, sample_time),
    }
}

/// Interpolates position and camera values from four selected keyframes.
fn interpolate_sample(samples: &CameraWindow<'_>, sample_time: f64) -> CameraSample {
    let times = SplineTimes {
        first: samples.first.motion.start_time,
        second: samples.second.motion.start_time,
        third: samples.third.motion.start_time,
        fourth: samples.fourth.motion.start_time,
    };

    CameraSample {
        position: interpolate_position(samples, times, sample_time),
        alpha: interpolate_spline(
            field_values(samples, |camera| camera.motion.alpha),
            times,
            sample_time,
        ),
        beta: interpolate_spline(
            field_values(samples, |camera| camera.motion.beta),
            times,
            sample_time,
        ),
        gamma: interpolate_spline(
            field_values(samples, |camera| camera.motion.gamma),
            times,
            sample_time,
        ),
        fov: interpolate_spline(
            field_values(samples, |camera| camera.motion.fov),
            times,
            sample_time,
        ),
        noise: interpolate_spline(
            field_values(samples, |camera| camera.motion.noise),
            times,
            sample_time,
        )
        .max(0.0),
        camera_shake: interpolate_spline(
            field_values(samples, |camera| camera.motion.camera_shake),
            times,
            sample_time,
        )
        .max(0.0),
        filter_color: interpolate_filter_color(samples, times, sample_time),
        current: samples.second.clone(),
    }
}

/// Interpolates the authored RGB filter tint across four camera samples.
fn interpolate_filter_color(
    samples: &CameraWindow<'_>,
    times: SplineTimes,
    sample_time: f64,
) -> CutsceneFilterColor {
    let component = |field: fn(&EditCameraKeyframe) -> f64| {
        interpolate_spline(field_values(samples, field), times, sample_time).clamp(0.0, 1.0)
    };

    CutsceneFilterColor {
        red: component(|camera| camera.filter_color.red),
        green: component(|camera| camera.filter_color.green),
        blue: component(|camera| camera.filter_color.blue),
    }
}

/// Resolves linked-task offsets and look-at or Euler basis vectors for one sample.
fn resolve_sample_pose(
    sample: &mut CameraSample,
    task_positions: &HashMap<i32, RawPosition>,
    initial_positions: &HashMap<i32, RawPosition>,
) -> CutsceneBasis {
    if sample.current.motion.link_task_id >= 0
        && let (Some(initial), Some(updated)) = (
            initial_positions.get(&sample.current.motion.link_task_id),
            task_positions.get(&sample.current.motion.link_task_id),
        )
    {
        let linked = if sample.current.motion.update_link_continuously {
            updated
        } else {
            initial
        };

        sample.position.x += linked.x - initial.x;
        sample.position.y += linked.y - initial.y;
        sample.position.z += linked.z - initial.z;
    }

    let target = if sample.current.motion.update_target_continuously {
        task_positions.get(&sample.current.motion.target_task_id)
    } else {
        initial_positions.get(&sample.current.motion.target_task_id)
    };

    if sample.current.motion.target_task_id >= 0
        && let Some(target) = target
    {
        CutsceneBasis::look_at(sample.position, *target)
    } else {
        CutsceneBasis::from_euler(sample.alpha, sample.beta, sample.gamma)
    }
}

impl CutsceneTimeline {
    /// Samples one active cutscene camera pose at its current playback time.
    pub(super) fn sample_camera_pose(
        &self,
        playback_seconds: f64,
        task_positions: &HashMap<i32, RawPosition>,
        initial_positions: &HashMap<i32, RawPosition>,
        origin_engine: EnginePosition,
        filter_mode_number: i32,
    ) -> Option<CutsceneCameraPose> {
        if self.cameras.is_empty() {
            return None;
        }

        let sample_time = playback_seconds.max(0.0);
        let selected = select_samples(&self.cameras, sample_time);
        let mut sample = interpolate_sample(&selected.samples, sample_time);
        let basis = resolve_sample_pose(&mut sample, task_positions, initial_positions);

        Some(CutsceneCameraPose {
            position: sample.position.raw_to_local(origin_engine),
            forward: basis.forward,
            up: basis.up,
            fov_scale: sample.fov.max(0.01),
            viewport_height_factor: self.effective_viewport_height_factor(sample_time),
            noise: sample.noise,
            filter_mode_number,
            camera_shake: sample.camera_shake,
            playback_seconds: sample_time,
            camera_keyframe_index: selected.index,
            filter_mode: sample.current.filter_mode,
            filter_color: sample.filter_color,
        })
    }

    /// Computes the effective viewport height factor after authored fade timing.
    pub(super) fn effective_viewport_height_factor(&self, sample_time: f64) -> f64 {
        let fade_in =
            if self.viewport_fade_in_seconds > 0.0 && sample_time < self.viewport_fade_in_seconds {
                sample_time / self.viewport_fade_in_seconds
            } else {
                1.0
            };
        let remaining = self.duration - sample_time;
        let fade_out = if self.viewport_fade_out_seconds == 0.0
            || remaining >= self.viewport_fade_out_seconds
        {
            1.0
        } else {
            remaining / self.viewport_fade_out_seconds
        };
        let fade = fade_in.min(fade_out).clamp(0.0, 1.0);

        (1.0 - fade) + fade * self.viewport_height_factor
    }
}
