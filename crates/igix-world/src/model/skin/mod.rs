//! EA IFF animation-set parsing, keyframe pose evaluation and format-1 skinning.

mod binding;
mod iff;
mod parse;
mod pose;
mod root;
mod tracks;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

pub(crate) use parse::load_animation_set;

pub(crate) use binding::{BonePoseTransform, ModelSkin, PosedSkinnedVertex};

/// Maximum bones accepted from one retail skeleton set.
const MAX_BONES: usize = 1024;

/// Maximum rotation tracks parsed for one animation clip.
const MAX_CLIP_ROTATIONS: usize = 4096;

/// Maximum root translation keys parsed for one animation clip.
const MAX_CLIP_ROOT_KEYS: usize = 4096;

/// Maximum event entries parsed for one animation clip.
const MAX_CLIP_EVENTS: usize = 4096;

/// Fixed stride of one multi-key rotation record in bytes.
const ROTATION_KEY_STRIDE: usize = 52;

/// Minimal stride of a single-key rotation record without auxiliary blocks.
const SINGLE_ROTATION_KEY_STRIDE: usize = 20;

/// Fixed stride of one multi-key root translation record in bytes.
const ROOT_KEY_STRIDE: usize = 40;

/// Minimal stride of a single-key root translation record without tangents.
const SINGLE_ROOT_KEY_STRIDE: usize = 16;

/// Fixed stride of one clip event record in bytes.
const EVENT_STRIDE: usize = 24;

/// Retail clip, rotation-key and root-key time units per second.
const TIME_UNITS_PER_SECOND: f32 = 4800.0;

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

impl RawVector {
    /// Zero raw model vector.
    pub(crate) const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit raw model vector pointing along positive X.
    pub(crate) const X_AXIS: Self = Self {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };

    /// Unit raw model vector pointing along positive Y.
    pub(crate) const Y_AXIS: Self = Self {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    /// Unit raw model vector pointing along positive Z.
    pub(crate) const Z_AXIS: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };

    /// Builds one raw-space vector from scalar components.
    pub(super) const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Decodes one raw-unit float triple starting at a byte offset.
    pub(super) fn read_le(payload: &[u8], offset: usize) -> Self {
        Self {
            x: iff::read_f32_le(payload, offset).unwrap_or_default(),
            y: iff::read_f32_le(payload, offset + 4).unwrap_or_default(),
            z: iff::read_f32_le(payload, offset + 8).unwrap_or_default(),
        }
    }
}

/// Raw four-component vector preserved from auxiliary key blocks.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RawQuaternion {
    /// First stored raw component.
    pub(crate) x: f32,

    /// Second stored raw component.
    pub(crate) y: f32,

    /// Third stored raw component.
    pub(crate) z: f32,

    /// Fourth stored raw component.
    pub(crate) w: f32,
}

/// One stored local rotation key sampled at a clip time in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RotationKey {
    /// Local bone quaternion in engine rotation storage order.
    pub(crate) rotation: crate::geometry::SceneRotation,

    /// Key time in seconds from the start of the clip.
    pub(crate) time: f32,

    /// First auxiliary sixteen-byte block preserved from the record.
    pub(crate) auxiliary_first: RawQuaternion,

    /// Second auxiliary sixteen-byte block preserved from the record.
    pub(crate) auxiliary_second: RawQuaternion,
}

/// One bone's sampled local rotation keys in file order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RotationTrack {
    /// Rotation keys in ascending time order.
    pub(crate) keys: Vec<RotationKey>,
}

/// One clip-level root translation key in raw model units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RootKey {
    /// Root translation at the key time in raw model units.
    pub(crate) position: RawVector,

    /// Key time in seconds from the start of the clip.
    pub(crate) time: f32,

    /// Outgoing Hermite tangent triple stored first in the record.
    pub(crate) outgoing_tangent: RawVector,

    /// Incoming Hermite tangent triple stored second in the record.
    pub(crate) incoming_tangent: RawVector,
}

/// One timestamped clip event with trigger id and local offset payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimationEvent {
    /// Numeric animation trigger identifier.
    pub(crate) trigger_id: i32,

    /// Reserved flag word preserved from the event record.
    pub(crate) reserved: u32,

    /// Event timestamp in seconds from the start of the clip.
    pub(crate) time: f32,

    /// Local event offset in raw model units.
    pub(crate) offset: RawVector,
}

/// One parsed animation clip with root track, rotations and events.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AnimationClip {
    /// Clip duration in seconds.
    pub(crate) duration: f32,

    /// Whether the clip is marked cyclic by its header flag.
    pub(crate) cyclic: bool,

    /// Clip-level root translation keys in file order.
    pub(crate) root_keys: Vec<RootKey>,

    /// Per-bone local rotation tracks in skeleton bone order.
    pub(crate) tracks: Vec<RotationTrack>,

    /// Timestamped animation events in file order.
    pub(crate) events: Vec<AnimationEvent>,
}

/// Parsed animation set skeleton, root, rotation and event data keyed by clip id.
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

/// Reports whether a clip's root track changes horizontal model position.
fn clip_has_planar_root_motion(clip: &AnimationClip) -> bool {
    let (Some(first), Some(last)) = (clip.root_keys.first(), clip.root_keys.last()) else {
        return false;
    };

    (first.position.x - last.position.x).abs() > 1.0e-3
        || (first.position.y - last.position.y).abs() > 1.0e-3
}

impl AnimationSet {
    /// Returns the requested clip id, else a stationary idle or moving fallback.
    pub(crate) fn resolved_clip_id(&self, requested: i32) -> Option<i32> {
        if requested >= 0 && self.clips.contains_key(&requested) {
            return Some(requested);
        }

        if self.clips.get(&2).is_some_and(AnimationClip::has_motion) {
            return Some(2);
        }

        let stationary = self
            .clips
            .iter()
            .filter(|(_, clip)| clip.cyclic && clip.has_motion())
            .filter(|(_, clip)| !clip_has_planar_root_motion(clip))
            .map(|(id, _)| *id)
            .min();

        stationary
            .or_else(|| self.clips.contains_key(&2).then_some(2))
            .or_else(|| {
                self.clips
                    .iter()
                    .filter(|(_, clip)| clip.has_motion())
                    .min_by_key(|(id, clip)| (u8::from(!clip.cyclic), **id))
                    .map(|(id, _)| *id)
            })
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
