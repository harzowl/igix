//! LOOP pixel formats, RGBA decoding and shared texture pixel views.

/// Linear RGBA colour decoded from a LOOP pixel.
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
    /// Creates an opaque display-space colour.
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

/// Pixel encoding recognised in LOOP texture headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    /// 16-bit little-endian RGB555 with bit 15 ignored.
    Rgb555,

    /// 16-bit little-endian RGB565; unobserved in the retail corpus.
    Rgb565,

    /// Four-byte BGRA in file order with meaningful alpha.
    Argb8888,

    /// Four-byte BGRA with an appended mip chain.
    Argb8888WithMips,
}

impl TextureFormat {
    /// Maps a LOOP version 11 or terrain block format code.
    #[must_use]
    pub(crate) fn from_code(code: u32) -> Option<Self> {
        match code {
            2 => Some(Self::Rgb555),
            3 => Some(Self::Argb8888),
            5 => Some(Self::Rgb565),
            67 => Some(Self::Argb8888WithMips),
            _ => None,
        }
    }

    /// Returns the encoded bytes per top-level texel.
    #[must_use]
    pub const fn bytes_per_texel(self) -> u16 {
        match self {
            Self::Rgb555 | Self::Rgb565 => 2,
            Self::Argb8888 | Self::Argb8888WithMips => 4,
        }
    }

    /// Returns whether the container carries an explicit mip chain.
    #[must_use]
    pub const fn has_mip_chain(self) -> bool {
        matches!(self, Self::Argb8888WithMips)
    }
}

/// Borrowed top-level pixel view shared by LOOP texture containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureData<'a> {
    /// Complete original input bytes.
    bytes: &'a [u8],

    /// Texture width in texels.
    width: u16,

    /// Texture height in texels.
    height: u16,

    /// Decoded top-level pixel format.
    format: TextureFormat,

    /// Top-level pixel bytes.
    pixels: &'a [u8],

    /// Embedded mip-chain bytes, or an empty slice when none are stored.
    mip_chain: &'a [u8],

    /// Bytes after pixels and any required mip chain.
    trailing: &'a [u8],
}

impl<'a> TextureData<'a> {
    /// Creates a borrowed texture view from validated slices.
    pub(crate) fn new(
        bytes: &'a [u8],
        width: u16,
        height: u16,
        format: TextureFormat,
        pixels: &'a [u8],
        mip_chain: &'a [u8],
        trailing: &'a [u8],
    ) -> Self {
        Self {
            bytes,
            width,
            height,
            format,
            pixels,
            mip_chain,
            trailing,
        }
    }

    /// Creates a texture view without an embedded mip chain.
    pub(crate) fn with_trailing(
        bytes: &'a [u8],
        width: u16,
        height: u16,
        format: TextureFormat,
        pixels: &'a [u8],
        trailing: &'a [u8],
    ) -> Self {
        Self::new(bytes, width, height, format, pixels, &[], trailing)
    }

    /// Creates a texture view without mip-chain or trailing payload bytes.
    pub(crate) fn without_extras(
        bytes: &'a [u8],
        width: u16,
        height: u16,
        format: TextureFormat,
        pixels: &'a [u8],
    ) -> Self {
        Self::with_trailing(bytes, width, height, format, pixels, &[])
    }

    /// Returns the complete original input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the texture width in texels.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the texture height in texels.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Returns the decoded pixel format.
    #[must_use]
    pub fn format(&self) -> TextureFormat {
        self.format
    }

    /// Returns the top-level pixel bytes.
    #[must_use]
    pub fn pixels(&self) -> &'a [u8] {
        self.pixels
    }

    /// Returns the embedded mip-chain bytes when present.
    #[must_use]
    pub fn mip_chain(&self) -> &'a [u8] {
        self.mip_chain
    }

    /// Returns bytes after the top-level pixels and required mip chain.
    #[must_use]
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }

    /// Decodes the top-level pixels to display-space RGBA bytes.
    #[must_use]
    pub fn decode_pixels(&self) -> Vec<Rgba8> {
        decode_pixels(self.format, self.pixels)
    }
}

/// Decodes all top-level pixels from encoded bytes.
fn decode_pixels(format: TextureFormat, bytes: &[u8]) -> Vec<Rgba8> {
    match format {
        TextureFormat::Rgb555 => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pixel| decode_rgb555(u16::from_le_bytes(*pixel)))
            .collect(),
        TextureFormat::Rgb565 => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pixel| decode_rgb565(u16::from_le_bytes(*pixel)))
            .collect(),
        TextureFormat::Argb8888 | TextureFormat::Argb8888WithMips => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| decode_bgra8(*pixel))
            .collect(),
    }
}

/// Expands one RGB555 value with bit replication and opaque alpha.
fn decode_rgb555(pixel: u16) -> Rgba8 {
    let red = ((pixel >> 10) & 0x1f) as u8;
    let green = ((pixel >> 5) & 0x1f) as u8;
    let blue = (pixel & 0x1f) as u8;

    Rgba8 {
        red: expand_five_bits(red),
        green: expand_five_bits(green),
        blue: expand_five_bits(blue),
        alpha: u8::MAX,
    }
}

/// Expands one RGB565 value with bit replication and opaque alpha.
fn decode_rgb565(pixel: u16) -> Rgba8 {
    let red = ((pixel >> 11) & 0x1f) as u8;
    let green = ((pixel >> 5) & 0x3f) as u8;
    let blue = (pixel & 0x1f) as u8;

    Rgba8 {
        red: expand_five_bits(red),
        green: (green << 2) | (green >> 4),
        blue: expand_five_bits(blue),
        alpha: u8::MAX,
    }
}

/// Converts one BGRA texel into RGBA channel order.
fn decode_bgra8(bytes: [u8; 4]) -> Rgba8 {
    Rgba8 {
        red: bytes[2],
        green: bytes[1],
        blue: bytes[0],
        alpha: bytes[3],
    }
}

/// Expands a five-bit channel to eight bits by replicating high bits.
fn expand_five_bits(value: u8) -> u8 {
    (value << 3) | (value >> 2)
}
