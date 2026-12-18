//! Counted name-list and VNAM offset-table payload parsing.

use igix_core::read_u32_le;

use crate::error::{MtpError, MtpErrorKind};
use crate::form::FormChunk;

/// Parses a count-prefixed NUL-terminated UTF-8 name list with zero tail padding.
pub(crate) fn parse_name_list<'a>(chunk: &FormChunk<'a>) -> Result<Vec<&'a str>, MtpError> {
    let payload = chunk.payload();
    let base = chunk.payload_offset();
    let count = read_count(payload, base)? as usize;

    parse_names(payload, base, count, 4)
}

/// Parses VNAM's count, u32 offset table, and counted instance names.
pub(crate) fn parse_vnam<'a>(chunk: &FormChunk<'a>) -> Result<(Vec<&'a str>, Vec<u32>), MtpError> {
    let payload = chunk.payload();
    let base = chunk.payload_offset();
    let count = read_count(payload, base)? as usize;
    let table_bytes = count
        .checked_mul(4)
        .and_then(|value| value.checked_add(4))
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidListHeader, base))?;
    let mut offsets = Vec::with_capacity(count);

    for index in 0..count {
        let value = read_u32_le(payload, 4 + index * 4)
            .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidVnamTable, base + 4 + index * 4))?;

        offsets.push(value);
    }

    let names = parse_names(payload, base, count, table_bytes)?;

    Ok((names, offsets))
}

/// Reads a leading little-endian count word from a payload.
pub(crate) fn read_count(payload: &[u8], base: usize) -> Result<u32, MtpError> {
    read_u32_le(payload, 0).ok_or_else(|| MtpError::new(MtpErrorKind::InvalidListHeader, base))
}

/// Reads exactly `count` terminated names from a starting offset and validates padding.
fn parse_names(
    payload: &[u8],
    base: usize,
    count: usize,
    mut position: usize,
) -> Result<Vec<&str>, MtpError> {
    let mut names = Vec::with_capacity(count);

    for _ in 0..count {
        let (name, next) = read_terminated_name(payload, base, position)?;

        names.push(name);
        position = next;
    }

    require_zero_tail(payload, base, position)?;

    Ok(names)
}

/// Reads one nonempty NUL-terminated UTF-8 name and returns the next position.
fn read_terminated_name(
    payload: &[u8],
    base: usize,
    position: usize,
) -> Result<(&str, usize), MtpError> {
    let remainder = payload
        .get(position..)
        .ok_or_else(|| MtpError::new(MtpErrorKind::MissingTerminator, base + position))?;
    let terminator = remainder
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| MtpError::new(MtpErrorKind::MissingTerminator, base + position))?;

    if terminator == 0 {
        return Err(MtpError::new(MtpErrorKind::EmptyName, base + position));
    }

    let raw = &remainder[..terminator];
    let name = std::str::from_utf8(raw)
        .map_err(|_| MtpError::new(MtpErrorKind::InvalidUtf8, base + position))?;

    Ok((name, position + terminator + 1))
}

/// Ensures every byte after the counted names is a zero padding byte.
fn require_zero_tail(payload: &[u8], base: usize, position: usize) -> Result<(), MtpError> {
    if let Some(relative) = payload[position..].iter().position(|byte| *byte != 0) {
        return Err(MtpError::new(
            MtpErrorKind::InvalidListPadding,
            base + position + relative,
        ));
    }

    Ok(())
}
