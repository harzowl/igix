//! Bounds-checked integer reads shared by format crates.

/// Copies a fixed-width byte window out of a slice when fully in bounds.
fn read_array<const WIDTH: usize>(bytes: &[u8], offset: usize) -> Option<[u8; WIDTH]> {
    let end = offset.checked_add(WIDTH)?;
    let window = bytes.get(offset..end)?;
    let mut array = [0_u8; WIDTH];

    array.copy_from_slice(window);

    Some(array)
}

/// Decodes two input bytes starting at `offset` as a little-endian unsigned 16-bit integer.
///
/// Returns `None` when either byte lies outside `bytes`.
#[must_use]
pub fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    read_array(bytes, offset).map(u16::from_le_bytes)
}

/// Decodes four little-endian bytes at `offset` into an unsigned 32-bit value.
///
/// A short slice or overflowing window produces `None` instead of panicking.
#[must_use]
pub fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    read_array(bytes, offset).map(u32::from_le_bytes)
}

/// Decodes four big-endian bytes at `offset` into an unsigned 32-bit value.
///
/// Short inputs produce `None`; callers attach format-specific error context.
#[must_use]
pub fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    read_array(bytes, offset).map(u32::from_be_bytes)
}
