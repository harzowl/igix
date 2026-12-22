//! EA IFF animation-set skeleton and clip orchestration.

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;

use crate::error::{WorldError, WorldErrorKind};

use super::iff::{
    IFF_BALH, IFF_BOAH, IFF_BOAL, IFF_BOAN, IFF_BOBH, IFF_BOBJ, IFF_BORD, IFF_BORH, IFF_BOSH,
    IFF_PLST, IFF_TLST, IffChunk, read_i32_le,
};
use super::tracks::ClipHeader;
use super::{
    AnimationClip, AnimationEvent, AnimationSet, MAX_BONES, ParsedClip, RawVector, RootKey,
    RotationTrack, SkeletonParts,
};

impl AnimationSet {
    /// Parses one EA IFF animation set with root tracks, rotations and events.
    pub(crate) fn parse(bytes: &[u8], input: &str) -> Result<Self, WorldError> {
        let chunks = IffChunk::parse(bytes).map_err(|error| format_parse(input, error))?;
        let root = chunks
            .iter()
            .find(|chunk| chunk.has_form(IFF_BOBJ))
            .ok_or_else(|| {
                WorldError::format_at(input, 0, "animation set has no BOBJ root group")
            })?;
        let hierarchy = root.group(IFF_BOBH).ok_or_else(|| {
            WorldError::format_at(input, 0, "animation set has no BOBH skeleton group")
        })?;
        let skeleton = parse_skeleton(hierarchy, input)?;
        let clips = match root.group(IFF_BOAL) {
            Some(list) => parse_clips(list, skeleton.parents.len(), input)?,
            None => HashMap::new(),
        };

        Ok(Self {
            skeleton_id: skeleton.id,
            parents: skeleton.parents,
            rest_translations: skeleton.rest_translations,
            clips,
        })
    }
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
    let set = Arc::new(AnimationSet::parse(&bytes, &path)?);

    if set.skeleton_id != skeleton_id {
        return Err(WorldError::format_at(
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
    let header = parse_skeleton_header(hierarchy, input)?;
    let bone_count = header.bone_count;
    let parent_chunk = hierarchy
        .child(IFF_PLST)
        .ok_or_else(|| WorldError::format_at(input, 0, "BOBH has no PLST parent list"))?;
    let translation_chunk = hierarchy
        .child(IFF_TLST)
        .ok_or_else(|| WorldError::format_at(input, 0, "BOBH has no TLST rest list"))?;

    if parent_chunk.payload().len() < bone_count * 4 {
        return Err(WorldError::format_at(
            input,
            0,
            "PLST is shorter than its declared bone count",
        ));
    }

    if translation_chunk.payload().len() < bone_count * 12 {
        return Err(WorldError::format_at(
            input,
            0,
            "TLST is shorter than its declared bone count",
        ));
    }

    let parents = parse_parents(parent_chunk.payload(), bone_count, input)?;
    let rest_translations = parse_rest_translations(translation_chunk.payload(), bone_count);

    Ok(SkeletonParts {
        id: header.id,
        parents,
        rest_translations,
    })
}

/// Validated skeleton identifier and bone count from the BOSH header chunk.
struct SkeletonHeader {
    /// Skeleton identifier declared by the animation set.
    id: i32,

    /// Validated number of bones in the skeleton.
    bone_count: usize,
}

/// Reads the BOSH header identifier and validated bone count.
fn parse_skeleton_header(
    hierarchy: &IffChunk<'_>,
    input: &str,
) -> Result<SkeletonHeader, WorldError> {
    let header = hierarchy
        .child(IFF_BOSH)
        .ok_or_else(|| WorldError::format_at(input, 0, "BOBH has no BOSH header"))?;

    if header.payload().len() < 8 {
        return Err(WorldError::format_at(
            input,
            0,
            "BOSH header is shorter than eight bytes",
        ));
    }

    let id = read_i32_le(header.payload(), 0).unwrap_or_default();
    let declared_bones = read_i32_le(header.payload(), 4).unwrap_or_default();
    let bone_count = validate_bone_count(declared_bones, input)?;

    Ok(SkeletonHeader { id, bone_count })
}

/// Validates a declared skeleton bone count into a bounded length.
fn validate_bone_count(declared_bones: i32, input: &str) -> Result<usize, WorldError> {
    if declared_bones <= 0 || declared_bones as usize > MAX_BONES {
        return Err(WorldError::format_at(
            input,
            4,
            format!("skeleton declares {declared_bones} bones"),
        ));
    }

    Ok(declared_bones as usize)
}

/// Validates topological parent ordering and decodes the parent index list.
fn parse_parents(payload: &[u8], bone_count: usize, input: &str) -> Result<Vec<i32>, WorldError> {
    let mut parents = Vec::with_capacity(bone_count);

    for bone in 0..bone_count {
        let parent = read_i32_le(payload, bone * 4).unwrap_or(-1);

        if parent < -1 || parent >= bone as i32 {
            return Err(WorldError::format_at(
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
fn parse_rest_translations(payload: &[u8], bone_count: usize) -> Vec<RawVector> {
    (0..bone_count)
        .map(|bone| RawVector::read_le(payload, bone * 12))
        .collect()
}

/// Parses all animation groups and keeps each clip's full tracks and events.
fn parse_clips(
    list: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<HashMap<i32, AnimationClip>, WorldError> {
    if let Some(header) = list.child(IFF_BALH)
        && header.payload().len() < 8
    {
        return Err(WorldError::format_at(
            input,
            0,
            "BALH header is shorter than eight bytes",
        ));
    }

    let mut clips = HashMap::new();

    for animation in list.groups(IFF_BOAN) {
        let clip = parse_clip(animation, bone_count, input)?;

        clips.insert(clip.id, clip.clip);
    }

    Ok(clips)
}

/// Parses one `BOAN` animation group's header, root, rotation and event data.
fn parse_clip(
    animation: &IffChunk<'_>,
    bone_count: usize,
    input: &str,
) -> Result<ParsedClip, WorldError> {
    let header = animation
        .child(IFF_BOAH)
        .ok_or_else(|| WorldError::format_at(input, 0, "BOAN has no BOAH header"))?;
    let header = ClipHeader::parse(header, input)?;
    let headers: Vec<&IffChunk<'_>> = animation.children_with_id(IFF_BORH);
    let track_chunks: Vec<&IffChunk<'_>> = animation.children_with_id(IFF_BORD);

    validate_clip_tracks(&header, &headers, &track_chunks, bone_count, input)?;

    let mut tracks = Vec::with_capacity(bone_count);

    for bone in 0..bone_count {
        tracks.push(RotationTrack::parse(
            headers[bone],
            track_chunks[bone],
            header.id,
            bone,
            input,
        )?);
    }

    let root_keys = RootKey::parse_track(animation, header.id, input)?;
    let events = AnimationEvent::parse_events(animation, header.id, input)?;

    Ok(ParsedClip {
        id: header.id,
        clip: AnimationClip {
            duration: header.duration,
            cyclic: header.cyclic,
            root_keys,
            tracks,
            events,
        },
    })
}

/// Validates that a clip has one rotation header and data chunk per bone.
fn validate_clip_tracks(
    header: &ClipHeader,
    headers: &[&IffChunk<'_>],
    track_chunks: &[&IffChunk<'_>],
    bone_count: usize,
    input: &str,
) -> Result<(), WorldError> {
    if headers.len() != bone_count || track_chunks.len() != bone_count {
        return Err(WorldError::format_at(
            input,
            0,
            format!(
                "animation {} has {} BORH and {} BORD for {bone_count} bones",
                header.id,
                headers.len(),
                track_chunks.len()
            ),
        ));
    }

    Ok(())
}

/// Maps one internal parse error into a world format failure.
fn format_parse(input: &str, error: super::iff::SkinParseError) -> WorldError {
    WorldError::format(input, Some(error.offset), error.reason)
}
