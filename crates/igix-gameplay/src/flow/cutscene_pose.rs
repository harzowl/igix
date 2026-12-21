//! Cutscene camera spline interpolation and basis sampling.

use std::collections::HashMap;

use igix_core::{EnginePosition, RawPosition};

use crate::coords::raw_to_local;
use crate::player::WorldVector;

use super::cutscene::{CutsceneTimeline, EditCameraKeyframe};
use super::types::{CutsceneCameraPose, CutsceneFilterColor};

/// Interpolated raw timeline values at one cutscene playback time.
struct CameraSample {
    /// Interpolated raw z-up camera position.
    position: [f64; 3],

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

/// Applies the reference cubic Hermite interpolation to four timeline samples.
pub(super) fn interpolate_spline(values: [f64; 4], times: [f64; 4], sample_time: f64) -> f64 {
    let tangent1 = if times[2] - times[0] == 0.0 {
        0.0
    } else {
        (values[2] - values[0])
            * 0.5
            * (((times[1] - times[0]) + (times[1] - times[0])) / (times[2] - times[0]))
    };
    let tangent2 = if times[3] - times[1] == 0.0 {
        0.0
    } else {
        (((times[2] - times[1]) + (times[2] - times[1])) / (times[3] - times[1]))
            * (values[3] - values[1])
            * 0.5
    };
    let parameter = if times[2] - times[1] == 0.0 {
        0.0
    } else {
        (sample_time - times[1]) / (times[2] - times[1])
    };
    let constant = values[1];
    let linear = tangent1;
    let quadratic = 2.0 * values[1] - 2.0 * values[2] + tangent1 + tangent2;
    let cubic = 3.0 * values[2] - 3.0 * values[1] - 2.0 * tangent1 - tangent2;

    parameter * linear
        + parameter * parameter * cubic
        + parameter * parameter * parameter * quadratic
        + constant
}

/// Multiplies two reference nine-float rotation storage blocks.
fn multiply_transform(left: &[f64; 9], right: &[f64; 9]) -> [f64; 9] {
    [
        left[0] * right[0] + left[3] * right[1] + left[6] * right[2],
        left[1] * right[0] + left[4] * right[1] + left[7] * right[2],
        left[2] * right[0] + left[5] * right[1] + left[8] * right[2],
        left[0] * right[3] + left[3] * right[4] + left[6] * right[5],
        left[1] * right[3] + left[4] * right[4] + left[7] * right[5],
        left[2] * right[3] + left[5] * right[4] + left[8] * right[5],
        left[0] * right[6] + left[3] * right[7] + left[6] * right[8],
        left[1] * right[6] + left[4] * right[7] + left[7] * right[8],
        left[2] * right[6] + left[5] * right[7] + left[8] * right[8],
    ]
}

/// Builds the reference X-axis rotation storage block.
fn rotation_x(angle: f64) -> [f64; 9] {
    let (sine, cosine) = angle.sin_cos();

    [1.0, 0.0, 0.0, 0.0, cosine, -sine, 0.0, sine, cosine]
}

/// Builds the reference Y-axis rotation storage block.
fn rotation_y(angle: f64) -> [f64; 9] {
    let (sine, cosine) = angle.sin_cos();

    [cosine, 0.0, sine, 0.0, 1.0, 0.0, -sine, 0.0, cosine]
}

/// Builds the reference Z-axis rotation storage block.
fn rotation_z(angle: f64) -> [f64; 9] {
    let (sine, cosine) = angle.sin_cos();

    [cosine, -sine, 0.0, sine, cosine, 0.0, 0.0, 0.0, 1.0]
}

/// Normalizes one raw vector, replacing zero length with a fallback direction.
fn normalize_raw(vector: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();

    if length <= f64::EPSILON {
        return fallback;
    }

    [vector[0] / length, vector[1] / length, vector[2] / length]
}

/// Derives raw forward and up vectors from authored Alpha/Beta/Gamma angles.
fn euler_forward_up(alpha: f64, beta: f64, gamma: f64) -> ([f64; 3], [f64; 3]) {
    let z = rotation_z(gamma);
    let y = rotation_y(beta);
    let x = rotation_x(alpha);
    let yz = multiply_transform(&y, &z);
    let storage = multiply_transform(&x, &yz);

    (
        [storage[2], storage[5], storage[8]],
        [-storage[1], -storage[4], -storage[7]],
    )
}

/// Derives raw forward and up vectors aimed at one target position.
fn look_at_forward_up(position: [f64; 3], target: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let forward = normalize_raw(
        [
            target[0] - position[0],
            target[1] - position[1],
            target[2] - position[2],
        ],
        [1.0, 0.0, 0.0],
    );
    let side = normalize_raw([forward[1], -forward[0], 0.0], [1.0, 0.0, 0.0]);
    let up = normalize_raw(
        [
            side[1] * forward[2] - side[2] * forward[1],
            -(side[0] * forward[2] - side[2] * forward[0]),
            side[0] * forward[1] - side[1] * forward[0],
        ],
        [0.0, 0.0, 1.0],
    );

    (forward, up)
}

/// Converts one raw z-up direction into engine Y-up coordinates and normalizes it.
fn raw_direction_to_engine(vector: [f64; 3]) -> WorldVector {
    let engine = [vector[0], vector[2], -vector[1]];
    let normalized = normalize_raw(engine, [0.0, 0.0, 1.0]);

    WorldVector::new(normalized[0], normalized[1], normalized[2])
}

/// Converts one raw position into a flat f64 triple.
fn position_triple(position: RawPosition) -> [f64; 3] {
    [position.x, position.y, position.z]
}

/// Selects the four surrounding keyframes with disabled smooth neighbors substituted.
fn select_samples(
    cameras: &[EditCameraKeyframe],
    sample_time: f64,
) -> (usize, [&EditCameraKeyframe; 4]) {
    let last = cameras.len().saturating_sub(1);
    let mut selected = 0;

    for (index, camera) in cameras.iter().enumerate() {
        if sample_time < camera.start_time {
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

    if !cameras[indices[0]].smooth_to_next {
        indices[0] = indices[1];
    }

    if !cameras[indices[1]].smooth_to_next {
        indices[2] = indices[1];
    }

    if !cameras[indices[2]].smooth_to_next {
        indices[3] = indices[2];
    }

    (
        selected,
        [
            &cameras[indices[0]],
            &cameras[indices[1]],
            &cameras[indices[2]],
            &cameras[indices[3]],
        ],
    )
}

/// Reads one keyframe field across four selected samples.
fn field_values(
    samples: [&EditCameraKeyframe; 4],
    field: fn(&EditCameraKeyframe) -> f64,
) -> [f64; 4] {
    [
        field(samples[0]),
        field(samples[1]),
        field(samples[2]),
        field(samples[3]),
    ]
}

/// Interpolates the raw camera position from four selected keyframes.
fn interpolate_position(
    samples: [&EditCameraKeyframe; 4],
    times: [f64; 4],
    sample_time: f64,
) -> [f64; 3] {
    let x = field_values(samples, |camera| camera.position.x);
    let y = field_values(samples, |camera| camera.position.y);
    let z = field_values(samples, |camera| camera.position.z);

    [
        interpolate_spline(x, times, sample_time),
        interpolate_spline(y, times, sample_time),
        interpolate_spline(z, times, sample_time),
    ]
}

/// Interpolates position and camera values from four selected keyframes.
fn interpolate_sample(samples: [&EditCameraKeyframe; 4], sample_time: f64) -> CameraSample {
    let times = [
        samples[0].start_time,
        samples[1].start_time,
        samples[2].start_time,
        samples[3].start_time,
    ];

    CameraSample {
        position: interpolate_position(samples, times, sample_time),
        alpha: interpolate_spline(
            field_values(samples, |camera| camera.alpha),
            times,
            sample_time,
        ),
        beta: interpolate_spline(
            field_values(samples, |camera| camera.beta),
            times,
            sample_time,
        ),
        gamma: interpolate_spline(
            field_values(samples, |camera| camera.gamma),
            times,
            sample_time,
        ),
        fov: interpolate_spline(
            field_values(samples, |camera| camera.fov),
            times,
            sample_time,
        ),
        noise: interpolate_spline(
            field_values(samples, |camera| camera.noise),
            times,
            sample_time,
        )
        .max(0.0),
        camera_shake: interpolate_spline(
            field_values(samples, |camera| camera.camera_shake),
            times,
            sample_time,
        )
        .max(0.0),
        filter_color: interpolate_filter_color(samples, times, sample_time),
        current: samples[1].clone(),
    }
}

/// Interpolates the authored RGB filter tint across four camera samples.
fn interpolate_filter_color(
    samples: [&EditCameraKeyframe; 4],
    times: [f64; 4],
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
) -> (WorldVector, WorldVector) {
    if sample.current.link_task_id >= 0
        && let (Some(initial), Some(updated)) = (
            initial_positions.get(&sample.current.link_task_id),
            task_positions.get(&sample.current.link_task_id),
        )
    {
        let linked = if sample.current.update_link_continuously {
            updated
        } else {
            initial
        };

        sample.position[0] += linked.x - initial.x;
        sample.position[1] += linked.y - initial.y;
        sample.position[2] += linked.z - initial.z;
    }

    let target = if sample.current.update_target_continuously {
        task_positions.get(&sample.current.target_task_id)
    } else {
        initial_positions.get(&sample.current.target_task_id)
    };
    let (forward_raw, up_raw) = if sample.current.target_task_id >= 0
        && let Some(target) = target
    {
        look_at_forward_up(sample.position, position_triple(*target))
    } else {
        euler_forward_up(sample.alpha, sample.beta, sample.gamma)
    };

    (
        raw_direction_to_engine(forward_raw),
        raw_direction_to_engine(up_raw),
    )
}

/// Samples one active cutscene camera pose at its current playback time.
pub(super) fn sample_camera_pose(
    timeline: &CutsceneTimeline,
    playback_seconds: f64,
    task_positions: &HashMap<i32, RawPosition>,
    initial_positions: &HashMap<i32, RawPosition>,
    origin_engine: EnginePosition,
    filter_mode_number: i32,
) -> Option<CutsceneCameraPose> {
    if timeline.cameras.is_empty() {
        return None;
    }

    let sample_time = playback_seconds.max(0.0);
    let (camera_keyframe_index, samples) = select_samples(&timeline.cameras, sample_time);
    let mut sample = interpolate_sample(samples, sample_time);
    let (forward, up) = resolve_sample_pose(&mut sample, task_positions, initial_positions);

    Some(CutsceneCameraPose {
        position: raw_to_local(sample.position, origin_engine),
        forward,
        up,
        fov_scale: sample.fov.max(0.01),
        viewport_height_factor: viewport_height_factor(timeline, sample_time),
        filter_mode: sample.current.filter_mode,
        filter_color: sample.filter_color,
        noise: sample.noise,
        filter_mode_number,
        camera_shake: sample.camera_shake,
        playback_seconds: sample_time,
        camera_keyframe_index,
    })
}

/// Computes the effective viewport height factor after authored fade timing.
pub(super) fn viewport_height_factor(timeline: &CutsceneTimeline, sample_time: f64) -> f64 {
    let fade_in = if timeline.viewport_fade_in_seconds > 0.0
        && sample_time < timeline.viewport_fade_in_seconds
    {
        sample_time / timeline.viewport_fade_in_seconds
    } else {
        1.0
    };
    let remaining = timeline.duration - sample_time;
    let fade_out = if timeline.viewport_fade_out_seconds == 0.0
        || remaining >= timeline.viewport_fade_out_seconds
    {
        1.0
    } else {
        remaining / timeline.viewport_fade_out_seconds
    };
    let fade = fade_in.min(fade_out).clamp(0.0, 1.0);

    (1.0 - fade) + fade * timeline.viewport_height_factor
}
