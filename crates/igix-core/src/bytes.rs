//! Bounds-checked integer reads shared by format crates.

/// Number of binary digits represented by each stored byte.
const BITS_PER_BYTE: u32 = 8;

/// Byte order used when combining a byte window into an unsigned integer.
enum ByteOrder {
    /// Least-significant byte appears first in the window.
    Little,

    /// Most-significant byte appears first in the window.
    Big,
}

/// Returns the fixed-width byte window starting at `offset` when fully in bounds.
fn byte_window(bytes: &[u8], offset: usize, width: usize) -> Option<&[u8]> {
    let end = offset.checked_add(width)?;

    bytes.get(offset..end)
}

/// Combines a checked byte window into an unsigned value in the requested byte order.
fn read_unsigned(bytes: &[u8], offset: usize, width: usize, order: ByteOrder) -> Option<u64> {
    let window = byte_window(bytes, offset, width)?;
    let mut value = 0_u64;

    for (index, &byte) in window.iter().enumerate() {
        let shift = match order {
            ByteOrder::Little => index as u32 * BITS_PER_BYTE,
            ByteOrder::Big => (width - 1 - index) as u32 * BITS_PER_BYTE,
        };

        value |= u64::from(byte) << shift;
    }

    Some(value)
}

/// Decodes two input bytes starting at `offset` as a little-endian unsigned 16-bit integer.
///
/// Returns `None` when either byte lies outside `bytes`.
#[must_use]
pub fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    read_unsigned(bytes, offset, 2, ByteOrder::Little).map(|value| value as u16)
}

/// Decodes four little-endian bytes at `offset` into an unsigned 32-bit value.
///
/// A short slice or overflowing window produces `None` instead of panicking.
#[must_use]
pub fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    read_unsigned(bytes, offset, 4, ByteOrder::Little).map(|value| value as u32)
}

/// Decodes four big-endian bytes at `offset` into an unsigned 32-bit value.
///
/// Short inputs produce `None`; callers attach format-specific error context.
#[must_use]
pub fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    read_unsigned(bytes, offset, 4, ByteOrder::Big).map(|value| value as u32)
}

/// Packs four ordered bytes into a big-endian four-byte code word.
#[must_use]
pub const fn pack_four_byte_code(first: u8, second: u8, third: u8, fourth: u8) -> u32 {
    (first as u32) << 24 | (second as u32) << 16 | (third as u32) << 8 | fourth as u32
}

/// Reports whether a packed big-endian four-byte code equals a slice of four bytes.
#[must_use]
pub fn four_byte_code_matches(code: u32, bytes: &[u8]) -> bool {
    let Ok(raw): Result<[u8; 4], _> = bytes.try_into() else {
        return false;
    };

    code == u32::from_be_bytes(raw)
}

/// Returns a four-byte code word with its four stored bytes reversed.
#[must_use]
pub const fn reverse_four_byte_code(code: u32) -> u32 {
    code.swap_bytes()
}
