//! Bounds-checked little-endian integer reads shared by format crates.

/// Reads a little-endian `u16`, returning `None` when the slice is too short.
///
/// `offset` is a zero-based byte offset into `bytes`; both bytes must be inside
/// the slice. Callers map `None` to their own boundary error with context.
#[must_use]
pub fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;

    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

/// Reads a little-endian `u32`, returning `None` when the slice is too short.
///
/// `offset` is a zero-based byte offset into `bytes`; all four bytes must be
/// inside the slice. Callers map `None` to their own boundary error with context.
#[must_use]
pub fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;

    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
