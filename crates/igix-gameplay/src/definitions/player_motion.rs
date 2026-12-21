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

/// Player run, alternate-gait and crouched root-motion grids.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerLocomotion {
    /// Default base grid selected by the player action-state table.
    pub run: DirectionalMotion,

    /// Alternate grid selected after the walk/run gait modifier toggles.
    pub walk: DirectionalMotion,

    /// Crouched movement grid.
    pub crouch: DirectionalMotion,
}

impl PlayerLocomotion {
    /// Loads root-motion velocities from the retail player animation set.
    pub fn load(root: &DataRoot) -> Result<Self, GameplayError> {
        let bytes = root
            .read_relative(PLAYER_ANIMATION_SET)
            .map_err(|error| GameplayError::from_asset(&error))?;
        let clips = parse_clip_velocities(&bytes)?;

        Ok(Self {
            run: motion_from_clips(&clips, &RUN_CLIPS)?,
            walk: motion_from_clips(&clips, &WALK_CLIPS)?,
            crouch: motion_from_clips(&clips, &CROUCH_CLIPS)?,
        })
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

/// One clip's root translation endpoints used to compute cycle velocity.
#[derive(Debug, Clone, Copy, Default)]
struct RootMotionClip {
    /// Horizontal velocity in raw model axes before engine scale conversion.
    raw_forward: f64,

    /// Horizontal velocity across raw model X before engine scale conversion.
    raw_right: f64,
}

/// Parses every animation clip root translation velocity in one IFF file.
fn parse_clip_velocities(bytes: &[u8]) -> Result<HashMap<i32, RootMotionClip>, GameplayError> {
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

/// Parses one `BOAN` group's header and root translation keys.
fn parse_animation_clip(
    bytes: &[u8],
    mut offset: usize,
    mut end: usize,
    clips: &mut HashMap<i32, RootMotionClip>,
) -> Result<(), GameplayError> {
    let mut header = None;
    let mut root_header = None;
    let mut root_data = None;

    while offset.saturating_add(8) <= end {
        let chunk = read_chunk(bytes, offset, &mut end)?;

        match chunk.tag {
            b"BOAH" => header = Some((offset, chunk.payload)),
            b"BOTH" => root_header = Some((offset, chunk.payload)),
            b"BOTD" => root_data = Some((offset, chunk.payload)),
            _ => {}
        }

        offset = chunk.next;
    }

    let (header_offset, header_bytes) =
        header.ok_or_else(|| animation_error(offset, "animation clip has no BOAH header"))?;
    let clip_id = read_i32_le(header_bytes, 8)
        .map_err(|_| animation_error(header_offset + 8, "clip id is missing"))?;
    let duration = read_f32_le(header_bytes, 0)
        .map_err(|_| animation_error(header_offset, "clip duration is missing"))?;
    let (motion_offset, counts) = root_header
        .ok_or_else(|| animation_error(offset, "animation clip has no BOTH root header"))?;
    let key_count = read_i32_le(counts, 0)
        .map_err(|_| animation_error(motion_offset, "root key count missing"))?;
    let velocity = root_data
        .map(|(data_offset, data)| root_cycle_velocity(data_offset, data, key_count, duration))
        .transpose()?;

    insert_animation_clip(clips, clip_id, velocity.unwrap_or_default(), header_offset)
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
