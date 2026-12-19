//! EA IFF animation-set skeleton and full keyframe track parsing.

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;

use crate::error::{WorldError, WorldErrorKind};

use super::iff::{IffChunk, parse_iff, read_f32_le, read_i32_le};
use crate::geometry::SceneRotation;

use super::{
    AnimationClip, AnimationSet, MAX_BONES, MAX_CLIP_ROTATIONS, ParsedClip, ROTATION_KEY_STRIDE,
    RawVector, RotationKey, RotationTrack, SkeletonParts,
};

/// Converts stored clip and key times from milliseconds into seconds.
const TIME_MILLISECONDS_PER_SECOND: f32 = 1000.0;

/// High bit of the `BOAH` flags word marking a cyclic clip.
const CYCLIC_CLIP_FLAG: u32 = 0x8000_0000;

/// Parses one EA IFF animation set with all rotation keyframes.
pub(crate) fn parse_animation_set(bytes: &[u8], input: &str) -> Result<AnimationSet, WorldError> {
    let chunks = parse_iff(bytes).map_err(|error| format_parse(input, error))?;
    let root = chunks
        .iter()
        .find(|chunk| chunk.has_form(b"BOBJ"))
        .ok_or_else(|| format_error(input, 0, "animation set has no BOBJ root group"))?;
    let hierarchy = root
        .group(*b"BOBH")
        .ok_or_else(|| format_error(input, 0, "animation set has no BOBH skeleton group"))?;
    let skeleton = parse_skeleton(hierarchy, input)?;
    let clips = match root.group(*b"BOAL") {
        Some(list) => parse_clips(list, skeleton.parents.len(), input)?,
        None => HashMap::new(),
    };

    Ok(AnimationSet {
        skeleton_id: skeleton.id,
        parents: skeleton.parents,
        rest_translations: skeleton.rest_translations,
        clips,
    })
}

/// Loads one skeleton animation set from the shared loose animation directory.
pub(crate) fn load_animation_set(
    store: &ResourceStore,
    cache: &mut HashMap<i32, Arc<AnimationSet>>,
    skeleton_id: i32,
) -> Result<Arc<AnimationSet>, WorldError> {
    if let Some(set) = cache.get(&skeleton_id) {
        return Ok(Arc::clone(set));
    }

    if skeleton_id < 0 {
        return Err(WorldError::context(
            WorldErrorKind::MissingContext,
            "character",
            format!("negative skeleton identifier {skeleton_id}"),
        ));
    }

    let path = format!("common/anims/{skeleton_id:03}.iff");
    let bytes = store
        .read_loose_optional(&path)
        .map_err(|error| WorldError::from_asset(&error))?
        .ok_or_else(|| {
            WorldError::context(
                WorldErrorKind::MissingContext,
                &path,
                "character skeleton animation set is absent",
            )
        })?;
    let set = Arc::new(parse_animation_set(&bytes, &path)?);

    if set.skeleton_id != skeleton_id {
        return Err(format_error(
            &path,
            0,
            format!(
                "animation set declares skeleton {} but was resolved for skeleton {}",
                set.skeleton_id, skeleton_id
            ),
        ));
    }

    cache.insert(skeleton_id, Arc::clone(&set));

    Ok(set)
}

/// Parses the skeleton header, parent list and rest translations.
fn parse_skeleton(hierarchy: &IffChunk<'_>, input: &str) -> Result<SkeletonParts, WorldError> {
    let header = hierarchy
        .child(*b"BOSH")
        .ok_or_else(|| format_error(input, 0, "BOBH has no BOSH header"))?;

    if header.payload().len() < 8 {
        return Err(format_error(
            input,
            0,
            "BOSH header is shorter than eight bytes",
        ));
    }

    let id = read_i32_le(header.payload(), 0).unwrap_or_default();
    let bone_count = read_i32_le(header.payload(), 4).unwrap_or_default();

    if bone_count <= 0 || bone_count as usize > MAX_BONES {
        return Err(format_error(
            input,
            4,
            format!("skeleton declares {bone_count} bones"),
        ));
    }

    let bone_count = bone_count as usize;
    let parent_chunk = hierarchy
        .child(*b"PLST")
        .ok_or_else(|| format_error(input, 0, "BOBH has no PLST parent list"))?;
    let translation_chunk = hierarchy
        .child(*b"TLST")
        .ok_or_else(|| format_error(input, 0, "BOBH has no TLST rest list"))?;

    if parent_chunk.payload().len() < bone_count * 4 {
        return Err(format_error(
            input,
            0,
            "PLST is shorter than its declared bone count",
        ));
    }

    if translation_chunk.payload().len() < bone_count * 12 {
        return Err(format_error(
            input,
            0,
            "TLST is shorter than its declared bone count",
        ));
    }

    let parents = parse_parents(parent_chunk.payload(), bone_count, input)?;
    let rest_translations = parse_rest_translations(translation_chunk.payload(), bone_count);

    Ok(SkeletonParts {
        id,
        parents,
        rest_translations,
    })
}

/// Validates topological parent ordering and decodes the parent index list.
fn parse_parents(payload: &[u8], bone_count: usize, input: &str) -> Result<Vec<i32>, WorldError> {
    let mut parents = Vec::with_capacity(bone_count);

    for bone in 0..bone_count {
        let parent = read_i32_le(payload, bone * 4).unwrap_or(-1);

        if parent < -1 || parent >= bone as i32 {
            return Err(format_error(
                input,
                bone * 4,
                format!("bone {bone} parent {parent} is not topologically earlier"),
            ));
        }

        parents.push(parent);
    }

    Ok(parents)
}

/// Decodes one raw-unit float triple starting at a byte offset.
fn read_raw_vector(payload: &[u8], offset: usize) -> RawVector {
    RawVector {
        x: read_f32_le(payload, offset).unwrap_or_default(),
        y: read_f32_le(payload, offset + 4).unwrap_or_default(),
        z: read_f32_le(payload, offset + 8).unwrap_or_default(),
    }
}

/// Decodes raw-unit rest translation triples for every bone.
fn parse_rest_translations(payload: &[u8], bone_count: usize) -> Vec<RawVector> {
    (0..bone_count)
        .map(|bone| read_raw_vector(payload, bone * 12))
        .collect()
}

/// Parses all animation groups and keeps each clip's complete rotation tracks.
fn parse_clips(
    list: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<HashMap<i32, AnimationClip>, WorldError> {
    if let Some(header) = list.child(*b"BALH")
        && header.payload().len() < 8
    {
        return Err(format_error(
            input,
            0,
            "BALH header is shorter than eight bytes",
        ));
    }

    let mut clips = HashMap::new();

    for animation in list.groups(*b"BOAN") {
        let clip = parse_clip(animation, bone_count, input)?;

        clips.insert(clip.id, clip.clip);
    }

    Ok(clips)
}

/// Decoded `BOAH` fields used to build one animation clip.
struct ClipHeader {
    /// Clip duration in seconds.
    duration: f32,

    /// Whether the header flags mark the clip cyclic.
    cyclic: bool,

    /// Animation identifier stored by the header.
    id: i32,
}

/// Parses one `BOAN` animation group's duration, flags and bone rotation tracks.
fn parse_clip(
    animation: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<ParsedClip, WorldError> {
    let header = animation
        .child(*b"BOAH")
        .ok_or_else(|| format_error(input, 0, "BOAN has no BOAH header"))?;
    let header = parse_clip_header(header, input)?;
    let headers: Vec<&IffChunk<'_>> = animation.children_with_id(*b"BORH");
    let datas: Vec<&IffChunk<'_>> = animation.children_with_id(*b"BORD");

    if headers.len() != bone_count || datas.len() != bone_count {
        return Err(format_error(
            input,
            0,
            format!(
                "animation {} has {} BORH and {} BORD for {bone_count} bones",
                header.id,
                headers.len(),
                datas.len()
            ),
        ));
    }

    let mut tracks = Vec::with_capacity(bone_count);

    for bone in 0..bone_count {
        tracks.push(parse_rotation_track(
            headers[bone],
            datas[bone],
            header.id,
            bone,
            input,
        )?);
    }

    Ok(ParsedClip {
        id: header.id,
        clip: AnimationClip {
            duration: header.duration,
            cyclic: header.cyclic,
            tracks,
        },
    })
}

/// Reads and validates one `BOAH` clip header.
fn parse_clip_header(header: &IffChunk<'_>, input: &str) -> Result<ClipHeader, WorldError> {
    if header.payload().len() < 12 {
        return Err(format_error(
            input,
            0,
            "BOAH header is shorter than twelve bytes",
        ));
    }

    let duration_ms = read_f32_le(header.payload(), 0).unwrap_or_default();
    let flags = read_i32_le(header.payload(), 4).unwrap_or_default() as u32;
    let id = read_i32_le(header.payload(), 8).unwrap_or_default();

    if id < 0 {
        return Err(format_error(
            input,
            8,
            format!("animation clip id {id} is negative"),
        ));
    }

    Ok(ClipHeader {
        duration: (duration_ms / TIME_MILLISECONDS_PER_SECOND).max(0.0),
        cyclic: flags & CYCLIC_CLIP_FLAG != 0,
        id,
    })
}

/// Decodes all rotation keys of one bone track.
fn parse_rotation_track(
    header: &IffChunk<'_>,
    data: &IffChunk<'_>,
    clip_id: i32,
    bone: usize,
    input: &str,
) -> Result<RotationTrack, WorldError> {
    if header.payload().len() < 4 {
        return Err(format_error(
            input,
            0,
            "BORH track header is shorter than four bytes",
        ));
    }

    let key_count = read_i32_le(header.payload(), 0).unwrap_or_default();

    if !(0..=MAX_CLIP_ROTATIONS as i32).contains(&key_count) {
        return Err(format_error(
            input,
            0,
            format!("animation {clip_id} bone {bone} declares {key_count} rotation keys"),
        ));
    }

    if key_count == 0 {
        return Ok(RotationTrack { keys: Vec::new() });
    }

    let required = (key_count as usize).saturating_mul(ROTATION_KEY_STRIDE);

    if data.payload().len() < required {
        return Err(format_error(
            input,
            0,
            format!("animation {clip_id} bone {bone} rotation data is shorter than its keys"),
        ));
    }

    let keys = (0..key_count as usize)
        .map(|key| parse_rotation_key(data.payload(), key))
        .collect();

    Ok(RotationTrack { keys })
}

/// Decodes one 52-byte rotation key with its stored time.
fn parse_rotation_key(payload: &[u8], key: usize) -> RotationKey {
    let offset = key * ROTATION_KEY_STRIDE;
    let vector = read_raw_vector(payload, offset);

    RotationKey {
        rotation: SceneRotation {
            x: vector.x,
            y: vector.y,
            z: vector.z,
            w: read_f32_le(payload, offset + 12).unwrap_or_default(),
        },
        time: read_f32_le(payload, offset + 16).unwrap_or_default() / TIME_MILLISECONDS_PER_SECOND,
    }
}

/// Maps one internal parse error into a world format failure.
fn format_parse(input: &str, error: super::iff::SkinParseError) -> WorldError {
    WorldError::format(input, Some(error.offset), error.reason)
}

/// Builds one format failure with an offset inside the animation set.
fn format_error(input: &str, offset: usize, reason: impl Into<String>) -> WorldError {
    WorldError::format(input, Some(offset), reason)
}
