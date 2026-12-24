//! Skeleton hierarchy evaluation and keyframe quaternion sampling.

use crate::geometry::SceneRotation;

use super::{AnimationClip, AnimationSet, RawVector, RotationTrack};

/// Row-major 3x3 rotation matrix with named row vectors.
#[derive(Debug, Clone, Copy)]
pub(super) struct BoneRotation {
    /// Transforms local X components into parent-space components.
    pub(super) x_row: RawVector,

    /// Transforms local Y components into parent-space components.
    pub(super) y_row: RawVector,

    /// Transforms local Z components into parent-space components.
    pub(super) z_row: RawVector,
}

/// One posed bone rotation and translation in model-local raw units.
#[derive(Debug, Clone, Copy)]
pub(super) struct BonePose {
    /// Row-major rotation matrix.
    pub(super) rotation: BoneRotation,

    /// World-space bone origin in raw model units.
    pub(super) position: RawVector,
}

/// Builds one raw-space vector from scalar components.
impl AnimationSet {
    /// Evaluates the skeleton hierarchy for one clip at a clip-local time.
    ///
    /// Root translation keys are root-motion metadata only; the retail pose
    /// builder advances bone rotations and keeps the skeleton origin fixed.
    pub(super) fn evaluate_bone_poses(&self, clip_id: i32, time_seconds: f32) -> Vec<BonePose> {
        evaluate_pose_hierarchy(self, clip_id, time_seconds)
    }

    /// Evaluates the hierarchy at time zero for a requested clip id.
    pub(super) fn evaluate_default_poses(&self, clip_id: i32) -> Vec<BonePose> {
        self.evaluate_bone_poses(clip_id, 0.0)
    }

    /// Evaluates the hierarchy with the clip root translation applied to the root bone.
    ///
    /// The HumanView first-person rig uses this standalone presentation path.
    pub(super) fn evaluate_bone_poses_with_root_motion(
        &self,
        clip_id: i32,
        time_seconds: f32,
    ) -> Vec<BonePose> {
        let rotations = sample_clip_rotations(self, clip_id, time_seconds);
        let root = self.clip(clip_id).map_or(RawVector::ZERO, |clip| {
            clip.sample_root_translation(time_seconds)
        });

        evaluate_with_rotations(self, &rotations, root)
    }

    /// Evaluates the hierarchy at time zero with the clip root translation applied.
    pub(super) fn evaluate_default_poses_with_root_motion(&self, clip_id: i32) -> Vec<BonePose> {
        self.evaluate_bone_poses_with_root_motion(clip_id, 0.0)
    }

    /// Evaluates a blended hierarchy between two clip times with root motion applied.
    ///
    /// The weight follows the recovered bone blend tree: `from_weight` of one is
    /// the outgoing clip and zero is the incoming clip, with per-bone quaternion
    /// spherical interpolation and linear root translation mixing.
    pub(super) fn evaluate_blended_bone_poses_with_root_motion(
        &self,
        from_clip_id: i32,
        from_time_seconds: f32,
        to_clip_id: i32,
        to_time_seconds: f32,
        from_weight: f32,
    ) -> Vec<BonePose> {
        let from_rotations = sample_clip_rotations(self, from_clip_id, from_time_seconds);
        let to_rotations = sample_clip_rotations(self, to_clip_id, to_time_seconds);
        let weight = from_weight.clamp(0.0, 1.0);
        let rotations = from_rotations
            .into_iter()
            .zip(to_rotations)
            .map(|(from, to)| slerp(to, from, weight))
            .collect::<Vec<_>>();
        let from_root = self.clip(from_clip_id).map_or(RawVector::ZERO, |clip| {
            clip.sample_root_translation(from_time_seconds)
        });
        let to_root = self.clip(to_clip_id).map_or(RawVector::ZERO, |clip| {
            clip.sample_root_translation(to_time_seconds)
        });
        let root = RawVector::new(
            from_root.x * weight + to_root.x * (1.0 - weight),
            from_root.y * weight + to_root.y * (1.0 - weight),
            from_root.z * weight + to_root.z * (1.0 - weight),
        );

        evaluate_with_rotations(self, &rotations, root)
    }
}

/// Samples bone rotations into hierarchical raw bone poses.
fn evaluate_pose_hierarchy(set: &AnimationSet, clip_id: i32, time_seconds: f32) -> Vec<BonePose> {
    let rotations = sample_clip_rotations(set, clip_id, time_seconds);

    evaluate_with_rotations(set, &rotations, RawVector::ZERO)
}

/// Samples local rotation quaternions for every bone in one clip.
fn sample_clip_rotations(
    set: &AnimationSet,
    clip_id: i32,
    time_seconds: f32,
) -> Vec<SceneRotation> {
    let Some(clip) = set.clip(clip_id) else {
        return vec![SceneRotation::identity(); set.parents.len()];
    };
    let local_time = clip.local_time(time_seconds);

    clip.tracks
        .iter()
        .map(|track| track.sample(local_time, clip))
        .collect()
}

impl RotationTrack {
    /// Samples this track at clip-local time with retail stereo quaternion interpolation.
    pub(super) fn sample(&self, time: f32, clip: &AnimationClip) -> SceneRotation {
        let keys = &self.keys;

        if keys.is_empty() {
            return SceneRotation::identity();
        }

        let first = keys[0];
        let last = keys[keys.len() - 1];

        if keys.len() == 1 || time <= first.time {
            return first.rotation;
        }

        if time >= last.time {
            return last_key_sample(clip, keys, time);
        }

        for pair in keys.windows(2) {
            let (start, end) = (pair[0], pair[1]);

            if time >= start.time && time <= end.time {
                return interpolate_key_pair(&start, &end, time);
            }
        }

        last.rotation
    }
}

/// Samples a cyclic clip's closing span or clamps at the final key.
fn last_key_sample(clip: &AnimationClip, keys: &[super::RotationKey], time: f32) -> SceneRotation {
    let first = keys[0];
    let last = keys[keys.len() - 1];

    if !clip.cyclic || clip.duration <= last.time || time <= last.time {
        return last.rotation;
    }

    let span = (clip.duration - last.time).max(1.0e-5);
    let alpha = ((time - last.time) / span).clamp(0.0, 1.0);

    interpolate_stereo_keys(&last, &first, alpha)
}

/// Interpolates between two adjacent rotation keys.
fn interpolate_key_pair(
    start: &super::RotationKey,
    end: &super::RotationKey,
    time: f32,
) -> SceneRotation {
    let span = end.time - start.time;

    if span <= 1.0e-6 || time >= end.time {
        return end.rotation;
    }

    if time <= start.time {
        return start.rotation;
    }

    interpolate_stereo_keys(start, end, (time - start.time) / span)
}

/// Blends the primary and auxiliary quaternion streams between two keys.
///
/// Retail evaluates the stored primary quaternion pair and the auxiliary
/// quaternion pair separately, then mixes them with a parabolic weight so
/// sparse body keys and dense auxiliary-chain keys follow the same curve.
fn interpolate_stereo_keys(
    start: &super::RotationKey,
    end: &super::RotationKey,
    alpha: f32,
) -> SceneRotation {
    let primary = slerp(start.rotation, end.rotation, alpha);
    let auxiliary = slerp(start.auxiliary_first, end.auxiliary_second, alpha);
    let blend = 2.0 * alpha * (1.0 - alpha);

    slerp(primary, auxiliary, blend)
}

/// Spherical interpolates two quaternions along the shortest arc.
fn slerp(left: SceneRotation, right: SceneRotation, alpha: f32) -> SceneRotation {
    let left = normalize_quaternion(left);
    let mut right = normalize_quaternion(right);
    let mut dot = left.x * right.x + left.y * right.y + left.z * right.z + left.w * right.w;

    if dot < 0.0 {
        dot = -dot;
        right = SceneRotation {
            x: -right.x,
            y: -right.y,
            z: -right.z,
            w: -right.w,
        };
    }

    if dot > 0.9995 {
        return lerp_quaternion(left, right, alpha);
    }

    let theta = dot.clamp(-1.0, 1.0).acos();
    let sin_theta = theta.sin();
    let scale_left = ((1.0 - alpha) * theta).sin() / sin_theta;
    let scale_right = (alpha * theta).sin() / sin_theta;

    SceneRotation {
        x: left.x * scale_left + right.x * scale_right,
        y: left.y * scale_left + right.y * scale_right,
        z: left.z * scale_left + right.z * scale_right,
        w: left.w * scale_left + right.w * scale_right,
    }
}

/// Linearly blends nearly parallel quaternion keys and normalizes.
fn lerp_quaternion(left: SceneRotation, right: SceneRotation, alpha: f32) -> SceneRotation {
    normalize_quaternion(SceneRotation {
        x: left.x + (right.x - left.x) * alpha,
        y: left.y + (right.y - left.y) * alpha,
        z: left.z + (right.z - left.z) * alpha,
        w: left.w + (right.w - left.w) * alpha,
    })
}

/// Normalizes a quaternion, returning identity for degenerate input.
fn normalize_quaternion(quaternion: SceneRotation) -> SceneRotation {
    let magnitude = (quaternion.x * quaternion.x
        + quaternion.y * quaternion.y
        + quaternion.z * quaternion.z
        + quaternion.w * quaternion.w)
        .sqrt();

    if magnitude <= 1.0e-12 {
        return SceneRotation::identity();
    }

    SceneRotation {
        x: quaternion.x / magnitude,
        y: quaternion.y / magnitude,
        z: quaternion.z / magnitude,
        w: quaternion.w / magnitude,
    }
}

/// Evaluates hierarchical bone poses from sampled local rotations and root offset.
fn evaluate_with_rotations(
    set: &AnimationSet,
    rotations: &[SceneRotation],
    root_translation: RawVector,
) -> Vec<BonePose> {
    let mut poses: Vec<BonePose> = Vec::with_capacity(set.parents.len());

    for (bone, &parent) in set.parents.iter().enumerate() {
        let (parent_rotation, parent_position) = if parent < 0 {
            (BoneRotation::identity(), root_translation)
        } else {
            let parent_pose = poses[parent as usize];

            (parent_pose.rotation, parent_pose.position)
        };
        let translated = parent_rotation.rotate(set.rest_translations[bone]);
        let position = RawVector::new(
            parent_position.x + translated.x,
            parent_position.y + translated.y,
            parent_position.z + translated.z,
        );
        let local = rotations
            .get(bone)
            .copied()
            .map_or_else(BoneRotation::identity, quaternion_to_rotation);

        poses.push(BonePose {
            rotation: multiply_rotation(parent_rotation, local),
            position,
        });
    }

    poses
}

impl BoneRotation {
    /// Returns the identity 3x3 rotation matrix.
    pub(super) fn identity() -> Self {
        Self {
            x_row: RawVector::X_AXIS,
            y_row: RawVector::Y_AXIS,
            z_row: RawVector::Z_AXIS,
        }
    }

    /// Rotates one raw-space vector by this row-major 3x3 matrix.
    pub(super) fn rotate(self, vector: RawVector) -> RawVector {
        RawVector::new(
            dot_vectors(self.x_row, vector),
            dot_vectors(self.y_row, vector),
            dot_vectors(self.z_row, vector),
        )
    }
}

/// Converts one stored quaternion into a row-major rotation matrix.
fn quaternion_to_rotation(quaternion: SceneRotation) -> BoneRotation {
    let q = normalize_quaternion(quaternion);
    let (xx, yy, zz) = (q.x * q.x, q.y * q.y, q.z * q.z);
    let (xy, xz, xw) = (q.x * q.y * 2.0, q.x * q.z * 2.0, q.x * q.w * 2.0);
    let (yz, yw, zw) = (q.y * q.z * 2.0, q.y * q.w * 2.0, q.z * q.w * 2.0);

    BoneRotation {
        x_row: RawVector::new(1.0 - (yy + zz) * 2.0, xy - zw, xz + yw),
        y_row: RawVector::new(xy + zw, 1.0 - (xx + zz) * 2.0, yz - xw),
        z_row: RawVector::new(xz - yw, yz + xw, 1.0 - (xx + yy) * 2.0),
    }
}

/// Multiplies two row-major 3x3 rotation matrices.
fn multiply_rotation(left: BoneRotation, right: BoneRotation) -> BoneRotation {
    let matrix_column_x = RawVector::new(right.x_row.x, right.y_row.x, right.z_row.x);
    let matrix_column_y = RawVector::new(right.x_row.y, right.y_row.y, right.z_row.y);
    let matrix_column_z = RawVector::new(right.x_row.z, right.y_row.z, right.z_row.z);

    BoneRotation {
        x_row: RawVector::new(
            dot_vectors(left.x_row, matrix_column_x),
            dot_vectors(left.x_row, matrix_column_y),
            dot_vectors(left.x_row, matrix_column_z),
        ),
        y_row: RawVector::new(
            dot_vectors(left.y_row, matrix_column_x),
            dot_vectors(left.y_row, matrix_column_y),
            dot_vectors(left.y_row, matrix_column_z),
        ),
        z_row: RawVector::new(
            dot_vectors(left.z_row, matrix_column_x),
            dot_vectors(left.z_row, matrix_column_y),
            dot_vectors(left.z_row, matrix_column_z),
        ),
    }
}

/// Returns the dot product of two raw three-component vectors.
fn dot_vectors(left: RawVector, right: RawVector) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}
