//! Cutscene camera spline interpolation and basis sampling.

use std::collections::HashMap;

use igix_core::{EnginePosition, RawPosition};

use crate::coords::{RawPositionExt, WorldVectorExt};
use crate::player::WorldVector;

use super::cutscene::{CutsceneTimeline, EditCameraKeyframe};
use super::cutscene_basis::CutsceneBasis;
use super::types::{CutsceneCameraEffects, CutsceneCameraPose, CutsceneFilterColor};

/// Engine-space unit quaternion for one cutscene task transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaskRotation {
    /// X component of the quaternion vector part.
    x: f32,

    /// Y component of the quaternion vector part.
    y: f32,

    /// Z component of the quaternion vector part.
    z: f32,

    /// Scalar component of the quaternion.
    w: f32,
}

impl TaskRotation {
    /// Identity rotation used when no task orientation was published.
    pub(super) const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    /// Builds one normalized rotation from ordered quaternion components.
    #[must_use]
    pub fn from_components(x: f32, y: f32, z: f32, w: f32) -> Self {
        let length = (x * x + y * y + z * z + w * w).sqrt();

        if length <= f32::EPSILON {
            return Self::IDENTITY;
        }

        let inverse = length.recip();

        Self {
            x: x * inverse,
            y: y * inverse,
            z: z * inverse,
            w: w * inverse,
        }
    }

    /// Returns the inverse rotation for a unit quaternion.
    pub(in crate::flow) fn inverse(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }

    /// Rotates one engine-space vector by this unit quaternion.
    pub(in crate::flow) fn rotate(self, point: WorldVector) -> WorldVector {
        let qx = f64::from(self.x);
        let qy = f64::from(self.y);
        let qz = f64::from(self.z);
        let qw = f64::from(self.w);
        let xx = 2.0 * qx * qx;
        let yy = 2.0 * qy * qy;
        let zz = 2.0 * qz * qz;
        let xy = 2.0 * qx * qy;
        let xz = 2.0 * qx * qz;
        let yz = 2.0 * qy * qz;
        let wx = 2.0 * qw * qx;
        let wy = 2.0 * qw * qy;
        let wz = 2.0 * qw * qz;

        WorldVector::new(
            (1.0 - yy - zz) * point.x + (xy - wz) * point.y + (xz + wy) * point.z,
            (xy + wz) * point.x + (1.0 - xx - zz) * point.y + (yz - wx) * point.z,
            (xz - wy) * point.x + (yz + wx) * point.y + (1.0 - xx - yy) * point.z,
        )
    }
}

/// Engine-space position and basis resolved for one camera sample.
struct ResolvedCameraPose {
    /// Render-local camera position.
    position: WorldVector,

    /// Camera forward and up basis.
    basis: CutsceneBasis,
}

/// Lookup tables shared while resolving one cutscene camera sample.
struct TaskPoseLookup<'a> {
    /// Engine-space mission origin.
    origin_engine: EnginePosition,

    /// Latest raw positions published by gameplay for moving level tasks, keyed by script id.
    task_positions: &'a HashMap<i32, RawPosition>,

    /// Raw level task positions captured during mission load, keyed by script id.
    initial_positions: &'a HashMap<i32, RawPosition>,

    /// Latest engine-space task orientations published by gameplay, keyed by script id.
    task_rotations: &'a HashMap<i32, TaskRotation>,

    /// Engine-space task orientations captured when the mission loaded, keyed by script id.
    initial_rotations: &'a HashMap<i32, TaskRotation>,
}

/// Rigid link transform resolved for one camera sample.
struct LinkedTaskPose {
    /// Initial task position in render-local space.
    initial_position: WorldVector,

    /// Updated task position in render-local space.
    updated_position: WorldVector,

    /// Current task rotation.
    rotation: TaskRotation,

    /// Inverse initial task rotation.
    inverse_initial: TaskRotation,
}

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

    /// Interpolated time of day in hours after per-keyframe default fallback.
    time_of_day: f64,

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

/// Substitutes the cutscene default for negative camera time-of-day samples.
fn time_of_day_values(samples: &CameraWindow<'_>, default_value: f64) -> SplineValues {
    let value = |camera: &EditCameraKeyframe| {
        if camera.time_of_day < 0.0 {
            default_value
        } else {
            camera.time_of_day
        }
    };

    SplineValues {
        first: value(samples.first),
        second: value(samples.second),
        third: value(samples.third),
        fourth: value(samples.fourth),
    }
}

/// Interpolates position and camera values from four selected keyframes.
fn interpolate_sample(
    samples: &CameraWindow<'_>,
    sample_time: f64,
    default_time_of_day: f64,
) -> CameraSample {
    let times = SplineTimes {
        first: samples.first.motion.start_time,
        second: samples.second.motion.start_time,
        third: samples.third.motion.start_time,
        fourth: samples.fourth.motion.start_time,
    };

    let appearance = interpolate_appearance(samples, times, sample_time, default_time_of_day);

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
        noise: appearance.noise,
        camera_shake: appearance.camera_shake,
        filter_color: appearance.filter_color,
        time_of_day: appearance.time_of_day,
        current: samples.second.clone(),
    }
}

/// Interpolated camera appearance values at one timeline sample.
struct CameraAppearanceSample {
    /// Clamped line/band filter strength.
    noise: f64,

    /// Clamped camera-shake strength.
    camera_shake: f64,

    /// Clamped RGB filter tint.
    filter_color: CutsceneFilterColor,

    /// Interpolated time of day in hours.
    time_of_day: f64,
}

/// Interpolates noise, shake, filter colour and time of day across four samples.
fn interpolate_appearance(
    samples: &CameraWindow<'_>,
    times: SplineTimes,
    sample_time: f64,
    default_time_of_day: f64,
) -> CameraAppearanceSample {
    let noise = interpolate_spline(
        field_values(samples, |camera| camera.motion.noise),
        times,
        sample_time,
    )
    .max(0.0);
    let shake = interpolate_spline(
        field_values(samples, |camera| camera.motion.camera_shake),
        times,
        sample_time,
    )
    .max(0.0);
    let filter_color = interpolate_filter_color(samples, times, sample_time);
    let time_of_day = interpolate_spline(
        time_of_day_values(samples, default_time_of_day),
        times,
        sample_time,
    );

    CameraAppearanceSample {
        noise,
        camera_shake: shake,
        filter_color,
        time_of_day,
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

/// Resolves the rigid link transform for one camera sample when present.
fn linked_task_pose(sample: &CameraSample, lookup: &TaskPoseLookup<'_>) -> Option<LinkedTaskPose> {
    let link_id = sample.current.motion.link_task_id;

    if link_id < 0 {
        return None;
    }

    let initial = lookup.initial_positions.get(&link_id).copied()?;
    let updated = if sample.current.motion.update_link_continuously {
        lookup.task_positions.get(&link_id).copied()?
    } else {
        initial
    };
    let initial_rotation = lookup
        .initial_rotations
        .get(&link_id)
        .copied()
        .unwrap_or(TaskRotation::IDENTITY);
    let rotation = lookup
        .task_rotations
        .get(&link_id)
        .copied()
        .unwrap_or(initial_rotation);

    Some(LinkedTaskPose {
        initial_position: initial.raw_to_local(lookup.origin_engine),
        updated_position: updated.raw_to_local(lookup.origin_engine),
        rotation,
        inverse_initial: initial_rotation.inverse(),
    })
}

/// Applies one rigid link transform to a camera position and basis.
fn apply_linked_task_pose(pose: &mut ResolvedCameraPose, link: LinkedTaskPose) {
    let offset = WorldVector::new(
        pose.position.x - link.initial_position.x,
        pose.position.y - link.initial_position.y,
        pose.position.z - link.initial_position.z,
    );
    let moved = link.rotation.rotate(link.inverse_initial.rotate(offset));

    pose.position = WorldVector::new(
        link.updated_position.x + moved.x,
        link.updated_position.y + moved.y,
        link.updated_position.z + moved.z,
    );
    pose.basis.forward = link
        .rotation
        .rotate(link.inverse_initial.rotate(pose.basis.forward));
    pose.basis.up = link
        .rotation
        .rotate(link.inverse_initial.rotate(pose.basis.up));
}

/// Resolves the look-at target position for one camera sample when present.
fn sample_target(sample: &CameraSample, lookup: &TaskPoseLookup<'_>) -> Option<RawPosition> {
    let target_id = sample.current.motion.target_task_id;

    if target_id < 0 {
        return None;
    }

    if sample.current.motion.update_target_continuously {
        lookup.task_positions.get(&target_id).copied()
    } else {
        lookup.initial_positions.get(&target_id).copied()
    }
}

/// Resolves linked-task transforms and look-at or Euler basis vectors for one sample.
fn resolve_sample_pose(sample: &CameraSample, lookup: &TaskPoseLookup<'_>) -> ResolvedCameraPose {
    let position = sample.position.raw_to_local(lookup.origin_engine);
    let basis = CutsceneBasis::from_euler(sample.alpha, sample.beta, sample.gamma);
    let mut pose = ResolvedCameraPose { position, basis };

    if let Some(link) = linked_task_pose(sample, lookup) {
        apply_linked_task_pose(&mut pose, link);
    }

    if let Some(target) = sample_target(sample, lookup) {
        let camera_raw = pose.position.local_to_raw(lookup.origin_engine);

        pose.basis = CutsceneBasis::look_at(camera_raw, target);
    }

    pose
}

impl CutsceneTimeline {
    /// Samples one active cutscene camera pose at its current playback time.
    pub(super) fn sample_camera_pose(
        &self,
        playback_seconds: f64,
        task_positions: &HashMap<i32, RawPosition>,
        initial_positions: &HashMap<i32, RawPosition>,
        task_rotations: &HashMap<i32, TaskRotation>,
        initial_rotations: &HashMap<i32, TaskRotation>,
        origin_engine: EnginePosition,
        filter_mode_number: i32,
    ) -> Option<CutsceneCameraPose> {
        if self.cameras.is_empty() {
            return None;
        }

        let sample_time = playback_seconds.max(0.0);
        let selected = select_samples(&self.cameras, sample_time);
        let sample = interpolate_sample(&selected.samples, sample_time, self.default_time_of_day);
        let lookup = TaskPoseLookup {
            origin_engine,
            task_positions,
            initial_positions,
            task_rotations,
            initial_rotations,
        };
        let pose = resolve_sample_pose(&sample, &lookup);

        Some(CutsceneCameraPose {
            position: pose.position,
            forward: pose.basis.forward,
            up: pose.basis.up,
            fov_scale: sample.fov.max(0.01),
            viewport_height_factor: self.effective_viewport_height_factor(sample_time),
            effects: CutsceneCameraEffects {
                noise: sample.noise,
                camera_shake: sample.camera_shake,
            },
            filter_mode_number,
            playback_seconds: sample_time,
            camera_keyframe_index: selected.index,
            filter_mode: sample.current.filter_mode,
            filter_color: sample.filter_color,
            time_of_day: sample.time_of_day,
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
