//! Big-endian FORM chunk container used by MTP packages.

use igix_core::{four_byte_code_matches, pack_four_byte_code, read_u32_be};

use crate::error::{MtpError, MtpErrorKind};

/// Eight-byte FORM root preamble: magic plus declared payload size.
const ROOT_PREAMBLE_SIZE: usize = 8;

/// Full FORM root header including the four-byte form type.
const ROOT_HEADER_SIZE: usize = 12;

/// Eight-byte per-chunk tag and big-endian payload-size header.
const CHUNK_HEADER_SIZE: usize = 8;

/// Defensive ceiling on chunks in one package file.
const MAX_CHUNKS: usize = 65_536;

/// Four-byte chunk tag preserved in its stored big-endian FORM order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FormChunkTag {
    /// Four stored tag bytes packed most-significant byte first.
    bits: u32,
}

impl FormChunkTag {
    /// Reports whether this tag equals a four-byte code supplied as a slice.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        four_byte_code_matches(self.bits, bytes)
    }
}

/// Four-byte form type following the root FORM size word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MtpFormType {
    /// Four stored form-type bytes packed most-significant byte first.
    bits: u32,
}

impl MtpFormType {
    /// Reports whether this form type equals a four-byte code supplied as a slice.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        four_byte_code_matches(self.bits, bytes)
    }
}

/// One big-endian FORM chunk borrowing its payload from the package bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormChunk<'a> {
    /// Four-byte chunk tag copied from the header.
    tag: FormChunkTag,

    /// Offset of the eight-byte chunk header in the input.
    offset: usize,

    /// Offset where the payload begins.
    payload_offset: usize,

    /// Declared payload bytes excluding even-size padding.
    payload: &'a [u8],
}

impl<'a> FormChunk<'a> {
    /// Returns the four-byte tag exactly as stored in the chunk header.
    #[must_use]
    pub fn tag(&self) -> FormChunkTag {
        self.tag
    }

    /// Returns the input offset of the chunk header.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Returns the input offset where the chunk payload begins.
    #[must_use]
    pub fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    /// Returns the payload bytes without the even-size trailing pad byte.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }
}

/// Parsed `FORM`/`MTP ` file with every chunk preserved in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtpForm<'a> {
    /// Complete original input bytes.
    bytes: &'a [u8],

    /// Four-byte form type following the root size word.
    form_type: MtpFormType,

    /// Chunks in header order, including optional and unrecognised tags.
    chunks: Vec<FormChunk<'a>>,
}

impl<'a> MtpForm<'a> {
    /// Parses the big-endian FORM header and walks its chunk list.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, MtpError> {
        if bytes.len() < ROOT_HEADER_SIZE {
            return Err(MtpError::new(MtpErrorKind::TooShort, 0));
        }

        if &bytes[0..4] != b"FORM" {
            return Err(MtpError::new(MtpErrorKind::BadMagic, 0));
        }

        let form_payload_size = read_u32_be(bytes, 4)
            .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidRootSize, 4))?
            as usize;

        if form_payload_size < 4 {
            return Err(MtpError::new(MtpErrorKind::InvalidRootSize, 4));
        }

        let root_end = ROOT_PREAMBLE_SIZE
            .checked_add(form_payload_size)
            .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidRootSize, 4))?;

        if root_end > bytes.len() {
            return Err(MtpError::new(MtpErrorKind::InvalidRootSize, 4));
        }

        if root_end < bytes.len() {
            return Err(MtpError::new(MtpErrorKind::TrailingRootData, root_end));
        }

        let form_type = MtpFormType {
            bits: pack_four_byte_code(bytes[8], bytes[9], bytes[10], bytes[11]),
        };

        if !form_type.matches(b"MTP ") {
            return Err(MtpError::new(MtpErrorKind::BadFormType, 8));
        }

        let mut chunks = Vec::new();
        let mut position = ROOT_HEADER_SIZE;

        while position < root_end {
            if chunks.len() >= MAX_CHUNKS {
                return Err(MtpError::new(MtpErrorKind::InvalidChunkHeader, position));
            }

            let header_end = position
                .checked_add(CHUNK_HEADER_SIZE)
                .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidChunkHeader, position))?;

            if header_end > root_end {
                return Err(MtpError::new(MtpErrorKind::InvalidChunkHeader, position));
            }

            let tag = FormChunkTag {
                bits: pack_four_byte_code(
                    bytes[position],
                    bytes[position + 1],
                    bytes[position + 2],
                    bytes[position + 3],
                ),
            };
            let payload_size = read_u32_be(bytes, position + 4)
                .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidChunkHeader, position + 4))?
                as usize;
            let payload_offset = header_end;
            let payload_end = payload_offset
                .checked_add(payload_size)
                .filter(|end| *end <= root_end)
                .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidChunkBounds, position + 4))?;
            let padded_end = payload_end
                .checked_add(payload_size & 1)
                .filter(|end| *end <= root_end)
                .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidChunkBounds, position + 4))?;

            chunks.push(FormChunk {
                tag,
                offset: position,
                payload_offset,
                payload: &bytes[payload_offset..payload_end],
            });
            position = padded_end;
        }

        Ok(Self {
            bytes,
            form_type,
            chunks,
        })
    }

    /// Returns the complete package bytes supplied to the parser.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the stored four-byte form type `MTP `.
    #[must_use]
    pub fn form_type(&self) -> MtpFormType {
        self.form_type
    }

    /// Returns every chunk in FORM order, including preserved unknown chunks.
    #[must_use]
    pub fn chunks(&self) -> &[FormChunk<'a>] {
        &self.chunks
    }

    /// Finds the first chunk carrying a four-byte tag.
    #[must_use]
    pub fn chunk_with_tag(&self, tag: &[u8]) -> Option<&FormChunk<'a>> {
        self.chunks.iter().find(|chunk| chunk.tag().matches(tag))
    }
}
