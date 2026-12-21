//! ILFF root-header and chunk-chain parsing.

use igix_core::{four_byte_code_matches, pack_four_byte_code, read_u32_le, reverse_four_byte_code};

use crate::error::{IlffError, IlffErrorKind};

/// Root magic bytes for ILFF containers.
const MAGIC: &[u8; 4] = b"ILFF";

/// Size of the ILFF root header in bytes.
const ROOT_HEADER_SIZE: usize = 20;

/// Size of one ILFF chunk header in bytes.
const CHUNK_HEADER_SIZE: usize = 16;

/// Defensive ceiling on chunks parsed from one container.
const MAX_CHUNKS: usize = 1_048_576;

/// Four-byte chunk tag preserved exactly as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkTag {
    /// Four stored tag bytes packed most-significant byte first.
    pub(crate) bits: u32,
}

impl ChunkTag {
    /// Reports whether this tag equals a four-byte code supplied as a slice.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        four_byte_code_matches(self.bits, bytes)
    }

    /// Returns the same four stored bytes in reverse order for inner-container conventions.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self {
            bits: reverse_four_byte_code(self.bits),
        }
    }
}

/// Four-byte root form code preserved in its stored byte order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FormTag {
    /// Four stored form bytes packed most-significant byte first.
    bits: u32,
}

impl FormTag {
    /// Reports whether this form code equals a four-byte code supplied as a slice.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        four_byte_code_matches(self.bits, bytes)
    }

    /// Returns the same four stored bytes in reverse order.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self {
            bits: reverse_four_byte_code(self.bits),
        }
    }
}

/// Root form kind of a validated resource or font container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IlffForm {
    /// Resource archive form `IRES`.
    Resources,

    /// Font container form `FONT`.
    Font,
}

impl IlffForm {
    /// Returns the ASCII form identifier that callers compare with root-header tag literals.
    #[must_use]
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Resources => &b"IRES"[..],
            Self::Font => &b"FONT"[..],
        }
    }
}

/// One parsed ILFF chunk borrowing its payload from the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk<'a> {
    /// Four-byte chunk identifier captured from the header without interpretation.
    tag: ChunkTag,

    /// Offset of the 16-byte chunk header in the input.
    header_offset: usize,

    /// Offset where the aligned payload begins.
    payload_offset: usize,

    /// Borrowed payload bytes of exactly the declared payload size.
    payload: &'a [u8],

    /// Raw next-sibling offset from the chunk header; zero terminates.
    next_offset: u32,

    /// Chunk-local payload alignment value from the chunk header.
    alignment: u32,
}

impl<'a> Chunk<'a> {
    /// Returns the raw chunk tag.
    #[must_use]
    pub fn tag(&self) -> ChunkTag {
        self.tag
    }

    /// Returns the input offset of the chunk header.
    #[must_use]
    pub fn header_offset(&self) -> usize {
        self.header_offset
    }

    /// Returns the input offset where the payload begins.
    #[must_use]
    pub fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    /// Returns the payload bytes without the trailing padding.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }

    /// Returns the raw next-sibling offset; zero marks the chain end.
    #[must_use]
    pub fn next_offset(&self) -> u32 {
        self.next_offset
    }

    /// Returns the chunk payload alignment from the header.
    #[must_use]
    pub fn alignment(&self) -> u32 {
        self.alignment
    }
}

/// Generic ILFF container with an uninterpreted root form.
///
/// Inner model containers store a reversed form and reversed tags, so callers
/// that own those conventions parse the shared framing here and interpret tags
/// themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IlffContainer<'a> {
    /// Complete input bytes preserved for lossless inspection.
    bytes: &'a [u8],

    /// Declared root region size in bytes.
    root_size: usize,

    /// Root alignment value from header offset 8.
    root_alignment: u32,

    /// Reserved header word from offset 12.
    reserved: u32,

    /// Chunks in chain order.
    chunks: Vec<Chunk<'a>>,

    /// Start offset of bytes inside the root region after the last chunk.
    root_trailing_start: usize,

    /// Raw four-byte form from root header offset 16.
    form_bytes: FormTag,
}

impl<'a> IlffContainer<'a> {
    /// Parses a root header and chunk chain without restricting the form bytes.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, IlffError> {
        if bytes.len() < ROOT_HEADER_SIZE {
            return Err(IlffError::new(IlffErrorKind::TooShort, 0));
        }

        if &bytes[0..4] != MAGIC {
            return Err(IlffError::new(IlffErrorKind::BadMagic, 0));
        }

        let root_size = read_header_u32(bytes, 4)? as usize;

        if root_size < ROOT_HEADER_SIZE || root_size > bytes.len() {
            return Err(IlffError::new(IlffErrorKind::InvalidRootSize, 4));
        }

        let root_alignment = read_header_u32(bytes, 8)?;

        if !is_alignment(root_alignment) {
            return Err(IlffError::new(IlffErrorKind::InvalidAlignment, 8));
        }

        let reserved = read_header_u32(bytes, 12)?;
        let form_bytes = FormTag {
            bits: pack_four_byte_code(bytes[16], bytes[17], bytes[18], bytes[19]),
        };
        let start = align_up(ROOT_HEADER_SIZE, root_alignment)
            .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidAlignment, 8))?;

        if start > root_size {
            return Err(IlffError::new(IlffErrorKind::InvalidRootSize, 4));
        }

        let mut chunks = Vec::new();
        let mut position = start;

        while position < root_size {
            if chunks.len() >= MAX_CHUNKS {
                return Err(IlffError::new(IlffErrorKind::TooManyChunks, position));
            }

            let header_end = position
                .checked_add(CHUNK_HEADER_SIZE)
                .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidChunkHeader, position))?;

            if header_end > root_size {
                return Err(IlffError::new(IlffErrorKind::InvalidChunkHeader, position));
            }

            let tag = ChunkTag {
                bits: pack_four_byte_code(
                    bytes[position],
                    bytes[position + 1],
                    bytes[position + 2],
                    bytes[position + 3],
                ),
            };
            let payload_size = read_header_u32(bytes, position + 4)? as usize;
            let alignment = read_header_u32(bytes, position + 8)?;

            if !is_alignment(alignment) {
                return Err(IlffError::new(
                    IlffErrorKind::InvalidAlignment,
                    position + 8,
                ));
            }

            let next_offset = read_header_u32(bytes, position + 12)?;
            let payload_offset = align_up(header_end, alignment)
                .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidAlignment, position + 8))?;
            let payload_end = payload_offset
                .checked_add(payload_size)
                .filter(|end| *end <= root_size)
                .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidPayloadBounds, position + 4))?;

            chunks.push(Chunk {
                tag,
                header_offset: position,
                payload_offset,
                payload: &bytes[payload_offset..payload_end],
                next_offset,
                alignment,
            });

            if next_offset == 0 {
                position = payload_end;
                break;
            }

            let next_position = position
                .checked_add(next_offset as usize)
                .filter(|next| *next > position && *next >= payload_end && *next <= root_size)
                .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidNextOffset, position + 12))?;

            position = next_position;
        }

        let root_trailing_start = position;

        Ok(Self {
            bytes,
            root_size,
            root_alignment,
            reserved,
            chunks,
            root_trailing_start,
            form_bytes,
        })
    }

    /// Returns the complete original input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the declared root region size.
    #[must_use]
    pub fn root_size(&self) -> usize {
        self.root_size
    }

    /// Returns the power-of-two root alignment used to locate the first chunk.
    #[must_use]
    pub fn root_alignment(&self) -> u32 {
        self.root_alignment
    }

    /// Returns the reserved root header word.
    #[must_use]
    pub fn reserved(&self) -> u32 {
        self.reserved
    }

    /// Returns the raw four bytes stored at root header offset 16.
    #[must_use]
    pub fn form_bytes(&self) -> FormTag {
        self.form_bytes
    }

    /// Returns all parsed chunks in chain order.
    #[must_use]
    pub fn chunks(&self) -> &[Chunk<'a>] {
        &self.chunks
    }

    /// Returns bytes inside the root region after the chunk chain.
    #[must_use]
    pub fn root_trailing(&self) -> &'a [u8] {
        &self.bytes[self.root_trailing_start..self.root_size]
    }

    /// Returns bytes after the declared root region.
    #[must_use]
    pub fn file_trailing(&self) -> &'a [u8] {
        &self.bytes[self.root_size..]
    }
}

/// Parsed ILFF container borrowing the complete input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IlffFile<'a> {
    /// Generic container framing.
    container: IlffContainer<'a>,

    /// Recognised root form kind.
    form: IlffForm,
}

impl<'a> IlffFile<'a> {
    /// Parses an ILFF root header and its chunk chain.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, IlffError> {
        let container = IlffContainer::parse(bytes)?;
        let form_bytes = container.form_bytes();
        let form = if form_bytes.matches(b"IRES") {
            IlffForm::Resources
        } else if form_bytes.matches(b"FONT") {
            IlffForm::Font
        } else {
            return Err(IlffError::new(IlffErrorKind::UnsupportedForm, 16));
        };

        Ok(Self { container, form })
    }

    /// Returns the complete original input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.container.bytes()
    }

    /// Returns the declared root region size.
    #[must_use]
    pub fn root_size(&self) -> usize {
        self.container.root_size()
    }

    /// Returns the power-of-two root alignment used to locate the first chunk.
    #[must_use]
    pub fn root_alignment(&self) -> u32 {
        self.container.root_alignment()
    }

    /// Returns the reserved root header word.
    #[must_use]
    pub fn reserved(&self) -> u32 {
        self.container.reserved()
    }

    /// Returns the root form kind.
    #[must_use]
    pub fn form(&self) -> IlffForm {
        self.form
    }

    /// Returns all parsed chunks in chain order.
    #[must_use]
    pub fn chunks(&self) -> &[Chunk<'a>] {
        self.container.chunks()
    }

    /// Returns bytes inside the root region after the chunk chain.
    #[must_use]
    pub fn root_trailing(&self) -> &'a [u8] {
        self.container.root_trailing()
    }

    /// Returns bytes after the declared root region.
    #[must_use]
    pub fn file_trailing(&self) -> &'a [u8] {
        self.container.file_trailing()
    }
}

/// Returns whether an alignment value is a nonzero power of two.
fn is_alignment(value: u32) -> bool {
    value != 0 && value.is_power_of_two()
}

/// Aligns a byte offset upward to a power-of-two alignment.
fn align_up(offset: usize, alignment: u32) -> Option<usize> {
    let alignment = alignment as usize;

    if alignment == 0 || !alignment.is_power_of_two() {
        return None;
    }

    offset
        .checked_add(alignment - 1)
        .map(|value| value & !(alignment - 1))
}

/// Reads one little-endian `u32` after the caller has checked bounds.
fn read_header_u32(bytes: &[u8], offset: usize) -> Result<u32, IlffError> {
    read_u32_le(bytes, offset)
        .ok_or_else(|| IlffError::new(IlffErrorKind::InvalidChunkHeader, offset))
}
