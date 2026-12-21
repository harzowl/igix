//! Shared display-space colour primitives.

/// Linear RGBA colour decoded in display-space 8-bit channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba8 {
    /// Red channel in display-space 8-bit values.
    pub red: u8,

    /// Green channel in display-space 8-bit values.
    pub green: u8,

    /// Blue channel in display-space 8-bit values.
    pub blue: u8,

    /// Alpha channel in display-space 8-bit values.
    pub alpha: u8,
}

impl Rgba8 {
    /// Creates an opaque display-space RGBA colour.
    #[must_use]
    pub const fn opaque(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 255,
        }
    }
}
