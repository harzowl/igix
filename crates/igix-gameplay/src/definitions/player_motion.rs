//! Retail player locomotion root-motion extraction from animation sets.

use std::collections::HashMap;

use igix_assets::DataRoot;

use crate::error::{GameplayError, GameplayErrorKind};

use super::player_motion_clips::{CROUCH_CLIPS, DirectionalClipSlot, RUN_CLIPS, WALK_CLIPS};

/// Player locomotion animation set path relative to the data root.
const PLAYER_ANIMATION_SET: &str = "common/anims/000.iff";

/// Retail animation time units per second.
const TIME_UNITS_PER_SECOND: f64 = 4800.0;

/// Raw model units per engine metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Highest accepted IFF group recursion depth.
const MAX_IFF_DEPTH: usize = 8;

/// Maximum root translation keys accepted for one clip.
const MAX_ROOT_KEYS: usize = 4096;

/// Maximum clip events accepted for one clip.
const MAX_CLIP_EVENTS: usize = 4096;

/// Fixed byte stride of one clip event record.
const EVENT_STRIDE: usize = 24;

/// Root-motion velocity in the player forward/right local basis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DirectionalVelocity {
    /// Velocity along the player's forward axis in metres per second.
    pub forward: f64,

    /// Velocity along the player's right axis in metres per second.
    pub right: f64,
}

/// Eight-direction root-motion velocities for one locomotion grid.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DirectionalMotion {
    /// Forward movement velocity.
    pub forward: DirectionalVelocity,

    /// Forward-right diagonal movement velocity.
    pub forward_right: DirectionalVelocity,

    /// Forward-left diagonal movement velocity.
    pub forward_left: DirectionalVelocity,

    /// Backward movement velocity.
    pub backward: DirectionalVelocity,

    /// Backward-right diagonal movement velocity.
    pub backward_right: DirectionalVelocity,

    /// Backward-left diagonal movement velocity.
    pub backward_left: DirectionalVelocity,

    /// Right strafe movement velocity.
    pub right: DirectionalVelocity,

    /// Left strafe movement velocity.
    pub left: DirectionalVelocity,
}

impl DirectionalMotion {
    /// Selects the retail root-motion velocity for one discrete input direction.
    #[must_use]
    pub fn velocity(&self, forward_axis: i8, side_axis: i8) -> DirectionalVelocity {
        match (forward_axis.signum(), side_axis.signum()) {
            (1, 0) => self.forward,
            (1, 1) => self.forward_right,
            (1, -1) => self.forward_left,
            (-1, 0) => self.backward,
            (-1, 1) => self.backward_right,
            (-1, -1) => self.backward_left,
            (0, 1) => self.right,
            (0, -1) => self.left,
            _ => DirectionalVelocity::default(),
        }
    }
}

/// One authored clip event retained for player locomotion playback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LocomotionClipEvent {
    /// Numeric animation trigger identifier.
    pub(crate) trigger_id: i32,

    /// Event time in seconds from the start of the clip.
    pub(crate) time_seconds: f64,
}

/// Authored duration and events for one player locomotion clip.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct LocomotionClip {
    /// Clip duration in seconds.
    pub(crate) duration_seconds: f64,

    /// Clip events in authored order.
    pub(crate) events: Vec<LocomotionClipEvent>,
}

/// Player run, alternate-gait and crouched root-motion grids.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerLocomotion {
    /// Default base grid selected by the player action-state table.
    pub run: DirectionalMotion,

    /// Alternate grid selected after the walk/run gait modifier toggles.
    pub walk: DirectionalMotion,

    /// Crouched movement grid.
    pub crouch: DirectionalMotion,

    /// Per-clip durations and events from the loaded animation set.
    clips: HashMap<i32, LocomotionClip>,
}

impl PlayerLocomotion {
    /// Builds a synthetic locomotion table without animation clip events.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn from_motions(
        run: DirectionalMotion,
        walk: DirectionalMotion,
        crouch: DirectionalMotion,
    ) -> Self {
        Self {
            run,
            walk,
            crouch,
            clips: HashMap::new(),
        }
    }

    /// Loads root-motion velocities and clip events from the retail player animation set.
    pub fn load(root: &DataRoot) -> Result<Self, GameplayError> {
        let bytes = root
            .read_relative(PLAYER_ANIMATION_SET)
            .map_err(|error| GameplayError::from_asset(&error))?;
        let parsed = parse_animation_set(&bytes)?;
        let clips: HashMap<i32, LocomotionClip> = parsed
            .iter()
            .map(|(clip_id, clip)| {
                let events = clip
                    .events
                    .iter()
                    .map(|event| LocomotionClipEvent {
                        trigger_id: event.trigger_id,
                        time_seconds: event.time_seconds,
                    })
                    .collect();

                (
                    *clip_id,
                    LocomotionClip {
                        duration_seconds: clip.duration_seconds,
                        events,
                    },
                )
            })
            .collect();

        Ok(Self {
            run: motion_from_clips(&parsed, &RUN_CLIPS)?,
            walk: motion_from_clips(&parsed, &WALK_CLIPS)?,
            crouch: motion_from_clips(&parsed, &CROUCH_CLIPS)?,
            clips,
        })
    }

    /// Returns the authored clip id selected for one grounded movement input.
    pub(crate) fn ground_clip_id(
        &self,
        crouched: bool,
        forward_axis: i8,
        side_axis: i8,
    ) -> Option<i32> {
        let forward = forward_axis.signum();
        let right = side_axis.signum();

        if forward == 0 && right == 0 {
            return None;
        }

        let slots = if crouched {
            &CROUCH_CLIPS[..]
        } else {
            &RUN_CLIPS[..]
        };

        slots
            .iter()
            .find(|slot| slot.forward == forward && slot.right == right)
            .map(|slot| slot.clip_id)
    }

    /// Returns one loaded clip's duration and events.
    pub(crate) fn clip(&self, clip_id: i32) -> Option<&LocomotionClip> {
        self.clips.get(&clip_id)
    }

    /// Selects the root-motion velocity for standing or crouched movement input.
    #[must_use]
    pub fn ground_velocity(
        &self,
        crouched: bool,
        forward_axis: i8,
        side_axis: i8,
    ) -> DirectionalVelocity {
        if crouched {
            self.crouch.velocity(forward_axis, side_axis)
        } else {
            self.run.velocity(forward_axis, side_axis)
        }
    }
}

/// One authored clip event time and trigger identifier in raw parse units.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ParsedClipEvent {
    /// Numeric animation trigger identifier.
    trigger_id: i32,

    /// Event time in seconds from the start of the clip.
    time_seconds: f64,
}

/// One clip's root translation endpoints, duration and events.
#[derive(Debug, Clone, PartialEq, Default)]
struct RootMotionClip {
    /// Horizontal velocity in raw model axes before engine scale conversion.
    raw_forward: f64,

    /// Horizontal velocity across raw model X before engine scale conversion.
    raw_right: f64,

    /// Clip duration in seconds.
    duration_seconds: f64,

    /// Clip events in authored order.
    events: Vec<ParsedClipEvent>,
}

/// Parses every animation clip root translation velocity in one IFF file.
fn parse_animation_set(bytes: &[u8]) -> Result<HashMap<i32, RootMotionClip>, GameplayError> {
    if bytes.len() < 12 || &bytes[0..4] != b"FORM" || &bytes[8..12] != b"BOBJ" {
        return Err(animation_error(0, "animation set is not a FORM BOBJ file"));
    }

    let mut clips = HashMap::new();
    let root_size = read_u32_be(bytes, 4)? as usize;
    let root_end = 8_usize
        .checked_add(root_size)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| animation_error(4, "FORM size exceeds animation set length"))?;

    scan_groups(bytes, 12, root_end, 0, &mut clips)?;

    Ok(clips)
}

/// Walks nested IFF groups and parses direct animation clip groups.
fn scan_groups(
    bytes: &[u8],
    mut offset: usize,
    mut end: usize,
    depth: usize,
    clips: &mut HashMap<i32, RootMotionClip>,
) -> Result<(), GameplayError> {
    while offset.saturating_add(8) <= end {
        let chunk = read_chunk(bytes, offset, &mut end)?;
        let payload_start = offset + 8;

        if chunk.tag == b"FORM" || chunk.tag == b"LIST" {
            if chunk.payload.len() < 4 {
                return Err(animation_error(
                    offset,
                    "group is shorter than its form tag",
                ));
            }

            if depth >= MAX_IFF_DEPTH {
                return Err(animation_error(offset, "IFF group nesting is too deep"));
            }

            let form = &chunk.payload[..4];

            if form == b"BOAN" {
                let children_start = payload_start + 4;
                let children_end = payload_start + chunk.payload.len();

                parse_animation_clip(bytes, children_start, children_end, clips)?;
            } else {
                scan_groups(
                    bytes,
                    payload_start + 4,
                    payload_start + chunk.payload.len(),
                    depth + 1,
                    clips,
                )?;
            }
        }

        offset = chunk.next;
    }

    Ok(())
}

/// One located child chunk payload within a `BOAN` clip group.
#[derive(Debug, Clone, Copy)]
struct LocatedChunk<'a> {
    /// Byte offset of the chunk header in the animation set.
    offset: usize,

    /// Chunk payload bytes.
    payload: &'a [u8],
}

/// Child chunks retained from one `BOAN` clip group.
#[derive(Debug, Default)]
struct ClipChunks<'a> {
    /// `BOAH` header carrying clip duration and id.
    header: Option<LocatedChunk<'a>>,

    /// `BOTH` root translation key count header.
    root_header: Option<LocatedChunk<'a>>,

    /// `BOTD` root translation key payload.
    root_data: Option<LocatedChunk<'a>>,

    /// `BOEH` event count header.
    event_header: Option<LocatedChunk<'a>>,

    /// `BOED` event payload.
    event_data: Option<LocatedChunk<'a>>,
}

/// Parses one `BOAN` group's header, root keys and events.
fn parse_animation_clip(
    bytes: &[u8],
    offset: usize,
    mut end: usize,
    clips: &mut HashMap<i32, RootMotionClip>,
) -> Result<(), GameplayError> {
    let chunks = collect_clip_chunks(bytes, offset, &mut end)?;
    let header_chunk = chunks
        .header
        .ok_or_else(|| animation_error(offset, "animation clip has no BOAH header"))?;
    let header = parse_clip_header(header_chunk)?;
    let clip_id = header.id;
    let duration = header.duration;
    let root_header = chunks
        .root_header
        .ok_or_else(|| animation_error(offset, "animation clip has no BOTH root header"))?;
    let key_count = read_i32_le(root_header.payload, 0)
        .map_err(|_| animation_error(root_header.offset, "root key count missing"))?;
    let velocity = chunks
        .root_data
        .map(|data| root_cycle_velocity(data.offset, data.payload, key_count, duration))
        .transpose()?;
    let events = parse_clip_events(chunks.event_header, chunks.event_data, clip_id, offset)?;
    let mut clip = velocity.unwrap_or_default();

    clip.duration_seconds = clip_duration_seconds(duration);
    clip.events = events;

    insert_animation_clip(clips, clip_id, clip, header_chunk.offset)
}

/// Collects the recognized direct child chunks of one `BOAN` clip group.
fn collect_clip_chunks<'a>(
    bytes: &'a [u8],
    mut offset: usize,
    end: &mut usize,
) -> Result<ClipChunks<'a>, GameplayError> {
    let mut chunks = ClipChunks::default();

    while offset.saturating_add(8) <= *end {
        let chunk = read_chunk(bytes, offset, end)?;
        let located = LocatedChunk {
            offset,
            payload: chunk.payload,
        };

        match chunk.tag {
            b"BOAH" => chunks.header = Some(located),
            b"BOTH" => chunks.root_header = Some(located),
            b"BOTD" => chunks.root_data = Some(located),
            b"BOEH" => chunks.event_header = Some(located),
            b"BOED" => chunks.event_data = Some(located),
            _ => {}
        }

        offset = chunk.next;
    }

    Ok(chunks)
}

/// Decoded `BOAH` clip id and raw duration token.
struct ClipHeader {
    /// Authored animation clip identifier.
    id: i32,

    /// Raw clip duration token in animation time units.
    duration: f32,
}

/// Reads one clip's id and duration from its `BOAH` header.
fn parse_clip_header(header: LocatedChunk<'_>) -> Result<ClipHeader, GameplayError> {
    let clip_id = read_i32_le(header.payload, 8)
        .map_err(|_| animation_error(header.offset + 8, "clip id is missing"))?;
    let duration = read_f32_le(header.payload, 0)
        .map_err(|_| animation_error(header.offset, "clip duration is missing"))?;

    Ok(ClipHeader {
        id: clip_id,
        duration,
    })
}

/// Converts one raw clip duration token into seconds.
fn clip_duration_seconds(duration: f32) -> f64 {
    if duration.is_finite() && duration > 0.0 {
        f64::from(duration) / TIME_UNITS_PER_SECOND
    } else {
        0.0
    }
}

/// Parses optional `BOEH`/`BOED` clip events into seconds and trigger ids.
fn parse_clip_events(
    header: Option<LocatedChunk<'_>>,
    data: Option<LocatedChunk<'_>>,
    clip_id: i32,
    clip_offset: usize,
) -> Result<Vec<ParsedClipEvent>, GameplayError> {
    let Some(header) = header else {
        return Ok(Vec::new());
    };
    let count = parse_event_count(header, clip_id)?;

    if count == 0 {
        return Ok(Vec::new());
    }

    parse_event_data(data, count, clip_id, clip_offset)
}

/// Validates and reads the event count from one `BOEH` header.
fn parse_event_count(header: LocatedChunk<'_>, clip_id: i32) -> Result<usize, GameplayError> {
    let count = read_i32_le(header.payload, 0)
        .map_err(|_| animation_error(header.offset, "clip event count is missing"))?;

    if count < 0 {
        return Err(animation_error(
            header.offset,
            format!("animation {clip_id} event count {count} is negative"),
        ));
    }

    let count = usize::try_from(count).unwrap_or_default();

    if count > MAX_CLIP_EVENTS {
        return Err(animation_error(
            header.offset,
            format!("animation {clip_id} event count {count} is too large"),
        ));
    }

    Ok(count)
}

/// Validates and decodes one non-empty `BOED` event payload.
fn parse_event_data(
    data: Option<LocatedChunk<'_>>,
    count: usize,
    clip_id: i32,
    clip_offset: usize,
) -> Result<Vec<ParsedClipEvent>, GameplayError> {
    let data = data.ok_or_else(|| {
        animation_error(
            clip_offset,
            format!("animation {clip_id} has BOEH without BOED"),
        )
    })?;
    let needed = count
        .checked_mul(EVENT_STRIDE)
        .ok_or_else(|| animation_error(data.offset, "clip event table length overflows"))?;

    if data.payload.len() < needed {
        return Err(animation_error(
            data.offset,
            format!("animation {clip_id} event data is truncated"),
        ));
    }

    let mut events = Vec::with_capacity(count);

    for index in 0..count {
        events.push(parse_clip_event(data, index, clip_id)?);
    }

    Ok(events)
}

/// Decodes one event record from a validated `BOED` payload.
fn parse_clip_event(
    data: LocatedChunk<'_>,
    index: usize,
    clip_id: i32,
) -> Result<ParsedClipEvent, GameplayError> {
    let offset = index * EVENT_STRIDE;
    let trigger_id = read_i32_le(data.payload, offset)?;
    let time = read_f32_le(data.payload, offset + 8)?;

    if !time.is_finite() {
        return Err(animation_error(
            data.offset + offset + 8,
            format!("animation {clip_id} event time is not finite"),
        ));
    }

    Ok(ParsedClipEvent {
        trigger_id,
        time_seconds: f64::from(time) / TIME_UNITS_PER_SECOND,
    })
}

/// Records one parsed clip velocity and rejects duplicate clip ids.
fn insert_animation_clip(
    clips: &mut HashMap<i32, RootMotionClip>,
    clip_id: i32,
    velocity: RootMotionClip,
    header_offset: usize,
) -> Result<(), GameplayError> {
    if clips.insert(clip_id, velocity).is_some() {
        return Err(animation_error(
            header_offset + 8,
            format!("duplicate animation clip id {clip_id}"),
        ));
    }

    Ok(())
}

/// Samples root horizontal displacement over one full clip cycle.
fn root_cycle_velocity(
    data_offset: usize,
    data: &[u8],
    key_count: i32,
    duration: f32,
) -> Result<RootMotionClip, GameplayError> {
    let count = usize::try_from(key_count)
        .map_err(|_| animation_error(data_offset, "root key count is negative"))?;

    if count > MAX_ROOT_KEYS {
        return Err(animation_error(data_offset, "root key count is too large"));
    }

    if count < 2 || !duration.is_finite() || duration <= 0.0 {
        return Ok(RootMotionClip::default());
    }

    let stride = root_key_stride(count, data.len());
    let needed = count
        .checked_mul(stride)
        .ok_or_else(|| animation_error(data_offset, "root key table length overflows"))?;

    if data.len() < needed {
        return Err(animation_error(data_offset, "root key data is truncated"));
    }

    let first = root_key_sample(data, 0, stride)
        .ok_or_else(|| animation_error(data_offset, "first root key is missing"))?;
    let sampled = sample_root_at(data, count, stride, duration);
    let dx = sampled.raw_x - first.raw_x;
    let dy = sampled.raw_y - first.raw_y;
    let duration_seconds = f64::from(duration) / TIME_UNITS_PER_SECOND;

    Ok(RootMotionClip {
        raw_forward: dy / duration_seconds / RAW_UNITS_PER_METRE,
        raw_right: dx / duration_seconds / RAW_UNITS_PER_METRE,
        ..RootMotionClip::default()
    })
}

/// Selects the stored root key stride for a key payload.
fn root_key_stride(count: usize, data_len: usize) -> usize {
    if count == 1 && data_len < 40 { 16 } else { 40 }
}

/// One root translation key's clip time and horizontal raw position.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RootKeySample {
    /// Clip-local key time in raw animation time units.
    time: f32,

    /// Horizontal position along raw model X in project units.
    raw_x: f64,

    /// Horizontal position along raw model Y in project units.
    raw_y: f64,
}

/// Interpolates the root horizontal position at one raw clip time.
fn sample_root_at(data: &[u8], count: usize, stride: usize, target_time: f32) -> RootKeySample {
    let Some(mut previous) = root_key_sample(data, 0, stride) else {
        return RootKeySample {
            time: target_time,
            raw_x: 0.0,
            raw_y: 0.0,
        };
    };

    if target_time <= previous.time {
        return previous;
    }

    for index in 1..count {
        let Some(current) = root_key_sample(data, index, stride) else {
            break;
        };

        if target_time <= current.time {
            let span = current.time - previous.time;
            let ratio = if span.abs() <= 1.0e-6 {
                1.0
            } else {
                f64::from(((target_time - previous.time) / span).clamp(0.0, 1.0))
            };

            return RootKeySample {
                time: target_time,
                raw_x: previous.raw_x + (current.raw_x - previous.raw_x) * ratio,
                raw_y: previous.raw_y + (current.raw_y - previous.raw_y) * ratio,
            };
        }

        previous = current;
    }

    previous
}

/// Reads one root key time and horizontal raw position.
fn root_key_sample(data: &[u8], index: usize, stride: usize) -> Option<RootKeySample> {
    let offset = index.checked_mul(stride)?;
    let time = read_f32_le(data, offset + 12).ok()?;
    let x = read_f32_le(data, offset).ok()?;
    let y = read_f32_le(data, offset + 4).ok()?;

    Some(RootKeySample {
        time,
        raw_x: f64::from(x),
        raw_y: f64::from(y),
    })
}

/// Builds one eight-direction grid from clip ids in the parsed animation set.
fn motion_from_clips(
    clips: &HashMap<i32, RootMotionClip>,
    slots: &[DirectionalClipSlot],
) -> Result<DirectionalMotion, GameplayError> {
    let mut velocities = Vec::with_capacity(slots.len());

    for slot in slots {
        let clip = clips.get(&slot.clip_id).ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                PLAYER_ANIMATION_SET,
                format!("player animation clip {} is absent", slot.clip_id),
            )
        })?;
        let velocity = DirectionalVelocity {
            forward: clip.raw_forward,
            right: clip.raw_right,
        };

        velocities.push((slot.forward, slot.right, velocity));
    }

    let mut motion = DirectionalMotion::default();

    for (forward, right, velocity) in velocities {
        match (forward, right) {
            (1, 0) => motion.forward = velocity,
            (1, 1) => motion.forward_right = velocity,
            (1, -1) => motion.forward_left = velocity,
            (-1, 0) => motion.backward = velocity,
            (-1, 1) => motion.backward_right = velocity,
            (-1, -1) => motion.backward_left = velocity,
            (0, 1) => motion.right = velocity,
            (0, -1) => motion.left = velocity,
            _ => {}
        }
    }

    Ok(motion)
}

/// One IFF chunk's four-byte tag, payload slice and next chunk offset.
#[derive(Debug, Clone, Copy, PartialEq)]
struct IffChunk<'a> {
    /// Four-byte ASCII chunk tag identifying the payload format.
    tag: &'a [u8],

    /// Chunk payload bytes excluding the tag and size header.
    payload: &'a [u8],

    /// Offset of the next chunk including any word-alignment padding byte.
    next: usize,
}

/// Reads one chunk header and payload, expanding a parent range for size patches.
fn read_chunk<'a>(
    bytes: &'a [u8],
    offset: usize,
    end: &mut usize,
) -> Result<IffChunk<'a>, GameplayError> {
    let tag = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| animation_error(offset, "truncated chunk tag"))?;
    let size = read_u32_be(bytes, offset + 4)? as usize;
    let payload_start = offset + 8;
    let payload_end = payload_start
        .checked_add(size)
        .filter(|payload_end| *payload_end <= bytes.len())
        .ok_or_else(|| animation_error(offset + 4, "chunk size exceeds animation length"))?;
    let next = payload_end + (size & 1);

    if next > *end {
        *end = next.min(bytes.len());
    }

    Ok(IffChunk {
        tag,
        payload: &bytes[payload_start..payload_end],
        next,
    })
}

/// Builds one animation format error at a byte offset.
fn animation_error(offset: usize, reason: impl Into<String>) -> GameplayError {
    GameplayError::at(
        GameplayErrorKind::AnimationFormat,
        PLAYER_ANIMATION_SET,
        offset,
        reason,
    )
}

/// Reads one big-endian unsigned 32-bit word.
fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, GameplayError> {
    let bytes = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| animation_error(offset, "truncated big-endian word"))?;

    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Reads one little-endian signed 32-bit word.
fn read_i32_le(bytes: &[u8], offset: usize) -> Result<i32, GameplayError> {
    let bytes = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| animation_error(offset, "truncated little-endian word"))?;

    Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Reads one little-endian 32-bit float.
fn read_f32_le(bytes: &[u8], offset: usize) -> Result<f32, GameplayError> {
    let bytes = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| animation_error(offset, "truncated float word"))?;

    Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}
