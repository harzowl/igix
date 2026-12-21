//! Counted name-list and VNAM offset-table payload parsing.

use igix_core::read_u32_le;

use crate::error::{MtpError, MtpErrorKind};
use crate::form::FormChunk;

impl<'a> FormChunk<'a> {
    /// Parses a count-prefixed NUL-terminated UTF-8 name list with zero tail padding.
    pub(crate) fn parse_name_list(&self) -> Result<Vec<&'a str>, MtpError> {
        let payload = self.payload();
        let base = self.payload_offset();
        let count = read_count(payload, base)? as usize;

        parse_names(payload, base, count, 4)
    }
}

/// Parsed VNAM instance names and parallel cumulative record offsets.
pub(crate) struct VnamTable<'a> {
    /// Counted NUL-terminated instance names in table order.
    pub(crate) names: Vec<&'a str>,

    /// Stored cumulative u32 offsets measured from the INST payload start.
    pub(crate) offsets: Vec<u32>,
}

/// One parsed NUL-terminated name and the byte position following its terminator.
pub(crate) struct TerminatedName<'a> {
    /// Decoded UTF-8 name without its terminator.
    pub(crate) name: &'a str,

    /// Payload-relative position immediately after the NUL terminator.
    pub(crate) next_position: usize,
}

impl<'a> VnamTable<'a> {
    /// Parses VNAM's count, u32 offset table, and counted instance names.
    pub(crate) fn parse(chunk: &FormChunk<'a>) -> Result<Self, MtpError> {
        let payload = chunk.payload();
        let base = chunk.payload_offset();
        let count = read_count(payload, base)? as usize;
        let table_bytes = count
            .checked_mul(4)
            .and_then(|value| value.checked_add(4))
            .filter(|end| *end <= payload.len())
            .ok_or_else(|| MtpError::invalid_list_header(base))?;
        let mut offsets = Vec::with_capacity(count);

        for index in 0..count {
            let value = read_u32_le(payload, 4 + index * 4)
                .ok_or_else(|| MtpError::invalid_vnam_table(base + 4 + index * 4))?;

            offsets.push(value);
        }

        let names = parse_names(payload, base, count, table_bytes)?;

        Ok(Self { names, offsets })
    }
}

/// Reads a leading little-endian count word from a payload.
pub(crate) fn read_count(payload: &[u8], base: usize) -> Result<u32, MtpError> {
    read_u32_le(payload, 0).ok_or_else(|| MtpError::invalid_list_header(base))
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
        let parsed = read_terminated_name(payload, base, position)?;

        names.push(parsed.name);
        position = parsed.next_position;
    }

    require_zero_tail(payload, base, position)?;

    Ok(names)
}

/// Reads one nonempty NUL-terminated UTF-8 name and returns the next position.
fn read_terminated_name(
    payload: &[u8],
    base: usize,
    position: usize,
) -> Result<TerminatedName<'_>, MtpError> {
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
        .map_err(|_| MtpError::new(MtpErrorKind::InvalidUtfEncoding, base + position))?;

    Ok(TerminatedName {
        name,
        next_position: position + terminator + 1,
    })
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
