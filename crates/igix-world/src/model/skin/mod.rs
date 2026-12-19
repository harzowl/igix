//! EA IFF animation-set parsing, keyframe pose evaluation and format-1 skinning.

mod binding;
mod iff;
mod parse;
mod pose;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

pub(crate) use parse::load_animation_set;

#[cfg(test)]
pub(crate) use parse::parse_animation_set;

pub(crate) use binding::{
    ModelSkin, PosedSkinnedVertex, convert_raw_vertex, pose_skinned_vertices,
};

/// Maximum bones accepted from one retail skeleton set.
const MAX_BONES: usize = 1024;

/// Maximum rotation tracks parsed for one animation clip.
const MAX_CLIP_ROTATIONS: usize = 4096;

/// Fixed stride of one rotation key: quaternion, time and two tangents.
const ROTATION_KEY_STRIDE: usize = 52;

/// Raw-space three-dimensional offset or vector used inside skeleton data.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RawVector {
    /// Offset along raw model X.
    pub(crate) x: f32,

    /// Offset along raw model Y.
    pub(crate) y: f32,

    /// Offset along raw model Z.
    pub(crate) z: f32,
}

/// One stored local rotation key sampled at a clip time in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RotationKey {
    /// Local bone quaternion in engine rotation storage order.
    pub(crate) rotation: crate::geometry::SceneRotation,

    /// Key time in seconds from the start of the clip.
    pub(crate) time: f32,
}

/// One bone's sampled local rotation keys in file order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RotationTrack {
    /// Rotation keys in ascending time order.
    pub(crate) keys: Vec<RotationKey>,
}

/// One parsed animation clip with its duration, loop flag and bone tracks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimationClip {
    /// Clip duration in seconds.
    pub(crate) duration: f32,

    /// Whether the clip is marked cyclic by its header flag.
    pub(crate) cyclic: bool,

    /// Per-bone local rotation tracks in skeleton bone order.
    pub(crate) tracks: Vec<RotationTrack>,
}

/// Parsed animation set skeleton and full rotation tracks keyed by clip id.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimationSet {
    /// Skeleton identifier stored by `BOSH`.
    pub(crate) skeleton_id: i32,

    /// Parent bone index per bone, `-1` for the root.
    pub(crate) parents: Vec<i32>,

    /// Rest translation per bone in raw model units.
    pub(crate) rest_translations: Vec<RawVector>,

    /// Full parsed animation clips keyed by clip id.
    pub(crate) clips: HashMap<i32, AnimationClip>,
}

impl AnimationClip {
    /// Reports whether any bone track changes quaternion over multiple keys.
    fn has_motion(&self) -> bool {
        self.tracks.iter().any(|track| {
            let Some(first) = track.keys.first() else {
                return false;
            };

            track.keys.len() > 1
                && track.keys.iter().any(|key| {
                    (first.rotation.x - key.rotation.x).abs() > 1.0e-4
                        || (first.rotation.y - key.rotation.y).abs() > 1.0e-4
                        || (first.rotation.z - key.rotation.z).abs() > 1.0e-4
                        || (first.rotation.w - key.rotation.w).abs() > 1.0e-4
                })
        })
    }
}

impl AnimationSet {
    /// Returns the requested clip id when present, otherwise a moving stand fallback.
    pub(crate) fn resolved_clip_id(&self, requested: i32) -> Option<i32> {
        if requested >= 0 && self.clips.contains_key(&requested) {
            return Some(requested);
        }

        if self.clips.get(&2).is_some_and(AnimationClip::has_motion) {
            return Some(2);
        }

        let moving = self
            .clips
            .iter()
            .filter(|(_, clip)| clip.has_motion())
            .min_by_key(|(id, clip)| (u8::from(!clip.cyclic), **id))
            .map(|(id, _)| *id);

        moving
            .or_else(|| self.clips.contains_key(&2).then_some(2))
            .or_else(|| self.clips.keys().copied().min())
    }

    /// Looks up a parsed clip by its stored identifier, returning `None` when absent.
    pub(crate) fn clip(&self, clip_id: i32) -> Option<&AnimationClip> {
        self.clips.get(&clip_id)
    }
}

/// Parsed skeleton fields extracted from `BOBH`.
struct SkeletonParts {
    /// Skeleton identifier stored by `BOSH`.
    id: i32,

    /// Parent bone index per bone.
    parents: Vec<i32>,

    /// Rest translation per bone in raw units.
    rest_translations: Vec<RawVector>,
}

/// Parsed clip fields before insertion into the animation map.
struct ParsedClip {
    /// Animation identifier stored by `BOAH`.
    id: i32,

    /// Parsed clip payload.
    clip: AnimationClip,
}
