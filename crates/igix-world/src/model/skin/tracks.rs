//! Clip header, rotation, root-translation and event record parsers.

use crate::error::WorldError;
use crate::geometry::SceneRotation;

use super::iff::{IFF_BOED, IFF_BOEH, IFF_BOTD, IFF_BOTH, IffChunk, read_f32_le, read_i32_le};
use super::{
    AnimationEvent, EVENT_STRIDE, MAX_CLIP_EVENTS, MAX_CLIP_ROOT_KEYS, MAX_CLIP_ROTATIONS,
    ROOT_KEY_STRIDE, ROTATION_KEY_STRIDE, RawQuaternion, RawVector, RootKey, RotationKey,
    RotationTrack, SINGLE_ROOT_KEY_STRIDE, SINGLE_ROTATION_KEY_STRIDE, TIME_UNITS_PER_SECOND,
};

/// High bit of the `BOAH` flags word marking a cyclic clip.
const CYCLIC_CLIP_FLAG: u32 = 0x8000_0000;

/// Decoded `BOAH` fields used to build one animation clip.
pub(super) struct ClipHeader {
    /// Clip duration in seconds.
    pub(super) duration: f32,

    /// Whether the header flags mark the clip cyclic.
    pub(super) cyclic: bool,

    /// Animation identifier stored by the header.
    pub(super) id: i32,
}

impl ClipHeader {
    /// Reads and validates one `BOAH` clip header.
    pub(super) fn parse(header: &IffChunk<'_>, input: &str) -> Result<Self, WorldError> {
        if header.payload().len() < 12 {
            return Err(WorldError::format_at(
                input,
                0,
                "BOAH header is shorter than twelve bytes",
            ));
        }

        let duration_units = read_f32_le(header.payload(), 0).unwrap_or_default();
        let flags = read_i32_le(header.payload(), 4).unwrap_or_default() as u32;
        let id = read_i32_le(header.payload(), 8).unwrap_or_default();

        if id < 0 {
            return Err(WorldError::format_at(
                input,
                8,
                format!("animation clip id {id} is negative"),
            ));
        }

        Ok(Self {
            duration: (duration_units / TIME_UNITS_PER_SECOND).max(0.0),
            cyclic: flags & CYCLIC_CLIP_FLAG != 0,
            id,
        })
    }
}

impl RotationTrack {
    /// Decodes all rotation keys of one bone track.
    pub(super) fn parse(
        header: &IffChunk<'_>,
        data: &IffChunk<'_>,
        clip_id: i32,
        bone: usize,
        input: &str,
    ) -> Result<Self, WorldError> {
        let key_count = read_track_count(header, "BORH", clip_id, bone, MAX_CLIP_ROTATIONS, input)?;

        if key_count == 0 {
            return Ok(Self { keys: Vec::new() });
        }

        let stride = rotation_key_stride(key_count, data.payload().len());
        let reason =
            format!("animation {clip_id} bone {bone} rotation data is shorter than its keys");
        let payload = validated_track_payload(data.payload(), key_count, stride, input, reason)?;
        let keys = (0..key_count)
            .map(|key| parse_rotation_key(payload, key * stride))
            .collect();

        Ok(Self { keys })
    }
}

/// Validates one track payload length for all keys and returns the payload.
fn validated_track_payload<'a>(
    payload: &'a [u8],
    key_count: usize,
    stride: usize,
    input: &str,
    reason: String,
) -> Result<&'a [u8], WorldError> {
    ensure_payload_length(payload.len(), key_count, stride, input, reason)?;

    Ok(payload)
}

/// Reads an optional child track header and validates its nonzero entry count.
fn optional_track_count(
    animation: &IffChunk<'_>,
    header_id: super::iff::FourCc,
    limit: usize,
    tag: &str,
    input: &str,
) -> Result<Option<usize>, WorldError> {
    let Some(header) = animation.child(header_id) else {
        return Ok(None);
    };
    let count = read_count(header.payload(), limit, input, tag)?;

    if count == 0 {
        return Ok(None);
    }

    Ok(Some(count))
}

impl RootKey {
    /// Parses the optional clip root translation track from `BOTH` and `BOTD`.
    pub(super) fn parse_track(
        animation: &IffChunk<'_>,
        clip_id: i32,
        input: &str,
    ) -> Result<Vec<Self>, WorldError> {
        let Some(key_count) =
            optional_track_count(animation, IFF_BOTH, MAX_CLIP_ROOT_KEYS, "BOTH", input)?
        else {
            return Ok(Vec::new());
        };

        let data = animation.child(IFF_BOTD).ok_or_else(|| {
            WorldError::format_at(
                input,
                0,
                format!("animation {clip_id} has BOTH without BOTD"),
            )
        })?;
        let stride = root_key_stride(key_count, data.payload().len());
        let reason = format!("animation {clip_id} root translation data is shorter than its keys");
        let payload = validated_track_payload(data.payload(), key_count, stride, input, reason)?;
        let keys = (0..key_count)
            .map(|key| parse_root_key(payload, key * stride, stride))
            .collect();

        Ok(keys)
    }
}

impl AnimationEvent {
    /// Parses the optional clip event table from `BOEH` and `BOED`.
    pub(super) fn parse_events(
        animation: &IffChunk<'_>,
        clip_id: i32,
        input: &str,
    ) -> Result<Vec<Self>, WorldError> {
        let Some(event_count) =
            optional_track_count(animation, IFF_BOEH, MAX_CLIP_EVENTS, "BOEH", input)?
        else {
            return Ok(Vec::new());
        };

        let data = animation.child(IFF_BOED).ok_or_else(|| {
            WorldError::format_at(
                input,
                0,
                format!("animation {clip_id} has BOEH without BOED"),
            )
        })?;
        let reason = format!("animation {clip_id} event data is shorter than its entries");

        ensure_payload_length(
            data.payload().len(),
            event_count,
            EVENT_STRIDE,
            input,
            reason,
        )?;

        Ok((0..event_count)
            .map(|event| parse_event(data.payload(), event * EVENT_STRIDE))
            .collect())
    }
}

/// Validates and reads one BORH count header.
fn read_track_count(
    header: &IffChunk<'_>,
    tag: &str,
    clip_id: i32,
    bone: usize,
    limit: usize,
    input: &str,
) -> Result<usize, WorldError> {
    if header.payload().len() < 4 {
        return Err(WorldError::format_at(
            input,
            0,
            format!("{tag} track header is shorter than four bytes"),
        ));
    }

    let count = read_i32_le(header.payload(), 0).unwrap_or_default();

    if count < 0 || count as usize > limit {
        return Err(WorldError::format_at(
            input,
            0,
            format!("animation {clip_id} bone {bone} declares {count} rotation keys"),
        ));
    }

    Ok(count as usize)
}

/// Validates a count-prefixed root or event header payload.
fn read_count(payload: &[u8], limit: usize, input: &str, tag: &str) -> Result<usize, WorldError> {
    if payload.len() < 4 {
        return Err(WorldError::format_at(
            input,
            0,
            format!("{tag} header is shorter than four bytes"),
        ));
    }

    let count = read_i32_le(payload, 0).unwrap_or_default();

    if count < 0 || count as usize > limit {
        return Err(WorldError::format_at(
            input,
            0,
            format!("{tag} declares {count} entries"),
        ));
    }

    Ok(count as usize)
}

/// Validates that a keyed payload can hold every declared record.
fn ensure_payload_length(
    payload_len: usize,
    count: usize,
    stride: usize,
    input: &str,
    reason: String,
) -> Result<(), WorldError> {
    if payload_len < count.saturating_mul(stride) {
        return Err(WorldError::format_at(input, 0, reason));
    }

    Ok(())
}

/// Selects the stored key stride for one rotation track payload.
fn rotation_key_stride(key_count: usize, payload_len: usize) -> usize {
    if key_count == 1 && payload_len < ROTATION_KEY_STRIDE {
        SINGLE_ROTATION_KEY_STRIDE
    } else {
        ROTATION_KEY_STRIDE
    }
}

/// Selects the stored key stride for one root translation payload.
fn root_key_stride(key_count: usize, payload_len: usize) -> usize {
    if key_count == 1 && payload_len < ROOT_KEY_STRIDE {
        SINGLE_ROOT_KEY_STRIDE
    } else {
        ROOT_KEY_STRIDE
    }
}

/// Decodes one rotation key at a byte offset in its selected stride.
fn parse_rotation_key(payload: &[u8], offset: usize) -> RotationKey {
    let vector = RawVector::read_le(payload, offset);
    let has_auxiliary = offset + ROTATION_KEY_STRIDE <= payload.len();

    RotationKey {
        rotation: SceneRotation {
            x: vector.x,
            y: vector.y,
            z: vector.z,
            w: read_f32_le(payload, offset + 12).unwrap_or_default(),
        },
        time: read_f32_le(payload, offset + 16).unwrap_or_default() / TIME_UNITS_PER_SECOND,
        auxiliary_first: read_optional_quaternion(payload, offset + 20, has_auxiliary),
        auxiliary_second: read_optional_quaternion(payload, offset + 36, has_auxiliary),
    }
}

/// Reads one auxiliary raw quaternion block when the record carries it.
fn read_optional_quaternion(payload: &[u8], offset: usize, present: bool) -> RawQuaternion {
    if !present {
        return RawQuaternion::default();
    }

    let vector = RawVector::read_le(payload, offset);

    RawQuaternion {
        x: vector.x,
        y: vector.y,
        z: vector.z,
        w: read_f32_le(payload, offset + 12).unwrap_or_default(),
    }
}

/// Decodes one root translation key with optional Hermite tangent triples.
fn parse_root_key(payload: &[u8], offset: usize, stride: usize) -> RootKey {
    let position = RawVector::read_le(payload, offset);
    let time = read_f32_le(payload, offset + 12).unwrap_or_default() / TIME_UNITS_PER_SECOND;

    if stride == SINGLE_ROOT_KEY_STRIDE {
        return RootKey {
            position,
            time,
            outgoing_tangent: RawVector::default(),
            incoming_tangent: RawVector::default(),
        };
    }

    RootKey {
        position,
        time,
        outgoing_tangent: RawVector::read_le(payload, offset + 16),
        incoming_tangent: RawVector::read_le(payload, offset + 28),
    }
}

/// Decodes one twenty-four-byte clip event record.
fn parse_event(payload: &[u8], offset: usize) -> AnimationEvent {
    AnimationEvent {
        trigger_id: read_i32_le(payload, offset).unwrap_or_default(),
        reserved: read_i32_le(payload, offset + 4).unwrap_or_default() as u32,
        time: read_f32_le(payload, offset + 8).unwrap_or_default() / TIME_UNITS_PER_SECOND,
        offset: RawVector::read_le(payload, offset + 12),
    }
}
