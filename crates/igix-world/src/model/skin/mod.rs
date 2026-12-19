//! Minimal EA IFF animation-set skeleton reader and static skinning for format-1 models.

mod iff;
mod pose;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;

use crate::error::{WorldError, WorldErrorKind};

use iff::{IffChunk, parse_iff, read_f32_le, read_i32_le};
pub(crate) use pose::PosedSkinnedVertex;
pub(crate) use pose::pose_skinned_vertices;

/// Maximum bones accepted from one retail skeleton set.
const MAX_BONES: usize = 1024;

/// Maximum rotation tracks parsed for one animation clip.
const MAX_CLIP_ROTATIONS: usize = 4096;

/// Fixed stride of one rotation key: quaternion, time and two tangents.
const ROTATION_KEY_STRIDE: usize = 52;

/// One animation rotation track reduced to its first key quaternion.
struct ClipFrame {
    /// First stored local bone quaternions in `[x, y, z, w]` order.
    rotations: Vec<[f32; 4]>,
}

/// Parsed animation set skeleton and first-frame local rotations keyed by clip id.
pub(crate) struct AnimationSet {
    /// Skeleton identifier stored by `BOSH`.
    skeleton_id: i32,

    /// Parent bone index per bone, `-1` for the root.
    parents: Vec<i32>,

    /// Rest translation per bone in raw model units.
    rest_translations: Vec<[f32; 3]>,

    /// First rotation key per bone for each parsed clip id.
    clips: HashMap<i32, ClipFrame>,
}

/// Parsed skeleton fields extracted from `BOBH`.
struct SkeletonParts {
    /// Skeleton identifier stored by `BOSH`.
    id: i32,

    /// Parent bone index per bone.
    parents: Vec<i32>,

    /// Rest translation per bone in raw units.
    rest_translations: Vec<[f32; 3]>,
}

/// Parsed clip fields before insertion into the animation map.
struct ParsedClip {
    /// Animation identifier stored by `BOAH`.
    id: i32,

    /// First local rotation key per bone.
    rotations: Vec<[f32; 4]>,
}

/// Parses one EA IFF animation set and extracts its skeleton and first clip frames.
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

/// Decodes raw-unit rest translation triples for every bone.
fn parse_rest_translations(payload: &[u8], bone_count: usize) -> Vec<[f32; 3]> {
    (0..bone_count)
        .map(|bone| {
            let offset = bone * 12;

            [
                read_f32_le(payload, offset).unwrap_or_default(),
                read_f32_le(payload, offset + 4).unwrap_or_default(),
                read_f32_le(payload, offset + 8).unwrap_or_default(),
            ]
        })
        .collect()
}

/// Parses all animation groups and keeps each clip's first rotation key per bone.
fn parse_clips(
    list: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<HashMap<i32, ClipFrame>, WorldError> {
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

        clips.insert(
            clip.id,
            ClipFrame {
                rotations: clip.rotations,
            },
        );
    }

    Ok(clips)
}

/// Parses one `BOAN` animation group's first rotation key per bone.
fn parse_clip(
    animation: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<ParsedClip, WorldError> {
    let header = animation
        .child(*b"BOAH")
        .ok_or_else(|| format_error(input, 0, "BOAN has no BOAH header"))?;

    if header.payload().len() < 12 {
        return Err(format_error(
            input,
            0,
            "BOAH header is shorter than twelve bytes",
        ));
    }

    let id = read_i32_le(header.payload(), 8).unwrap_or_default();

    if id < 0 {
        return Err(format_error(
            input,
            8,
            format!("animation clip id {id} is negative"),
        ));
    }

    let headers: Vec<&IffChunk<'_>> = animation.children_with_id(*b"BORH");
    let datas: Vec<&IffChunk<'_>> = animation.children_with_id(*b"BORD");

    if headers.len() != bone_count || datas.len() != bone_count {
        return Err(format_error(
            input,
            0,
            format!(
                "animation {id} has {} BORH and {} BORD for {bone_count} bones",
                headers.len(),
                datas.len()
            ),
        ));
    }

    let mut rotations = Vec::with_capacity(bone_count);

    for bone in 0..bone_count {
        rotations.push(parse_rotation_track(
            headers[bone],
            datas[bone],
            id,
            bone,
            input,
        )?);
    }

    Ok(ParsedClip { id, rotations })
}

/// Decodes the first rotation key quaternion of one bone rotation track.
fn parse_rotation_track(
    header: &IffChunk<'_>,
    data: &IffChunk<'_>,
    clip_id: i32,
    bone: usize,
    input: &str,
) -> Result<[f32; 4], WorldError> {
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
        return Ok([0.0, 0.0, 0.0, 1.0]);
    }

    let required = (key_count as usize).saturating_mul(ROTATION_KEY_STRIDE);

    if data.payload().len() < required {
        return Err(format_error(
            input,
            0,
            format!("animation {clip_id} bone {bone} rotation data is shorter than its keys"),
        ));
    }

    Ok([
        read_f32_le(data.payload(), 0).unwrap_or_default(),
        read_f32_le(data.payload(), 4).unwrap_or_default(),
        read_f32_le(data.payload(), 8).unwrap_or_default(),
        read_f32_le(data.payload(), 12).unwrap_or_default(),
    ])
}

/// Maps one internal parse error into a world format failure.
fn format_parse(input: &str, error: iff::SkinParseError) -> WorldError {
    WorldError::format(input, Some(error.offset), error.reason)
}

/// Builds one format failure with an offset inside the animation set.
fn format_error(input: &str, offset: usize, reason: impl Into<String>) -> WorldError {
    WorldError::format(input, Some(offset), reason)
}
