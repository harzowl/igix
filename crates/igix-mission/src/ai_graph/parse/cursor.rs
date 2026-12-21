//! Bounds-checked graph stream cursor and token decoders.

use crate::error::MissionError;

use super::graph_error;

/// Closed set of graph-stream token tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum TokenTag {
    /// Typed byte token or buffer header.
    Byte = 0,

    /// Unsigned 16-bit word token.
    Word = 2,

    /// Unsigned dword token used for field hashes.
    DwordA = 4,

    /// Unsigned dword token used for values and lengths.
    DwordB = 5,

    /// Float bit-pattern token.
    Float = 6,

    /// Three-double vector token.
    Vector = 8,

    /// Length-prefixed string token.
    String = 9,

    /// Raw-buffer discriminant.
    Buffer = 10,
}

impl TokenTag {
    /// Converts one raw tag byte into its closed-set variant.
    pub(super) fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Byte),
            2 => Some(Self::Word),
            4 => Some(Self::DwordA),
            5 => Some(Self::DwordB),
            6 => Some(Self::Float),
            8 => Some(Self::Vector),
            9 => Some(Self::String),
            10 => Some(Self::Buffer),
            _ => None,
        }
    }

    /// Returns the wire byte for one token tag.
    pub(super) fn wire(self) -> u8 {
        self as u8
    }

    /// Maps one field-type discriminant to its value-token tag.
    pub(super) fn from_field_type(field_type: super::FieldType) -> Self {
        match field_type {
            super::FieldType::Byte => Self::Byte,
            super::FieldType::Word => Self::Word,
            super::FieldType::DwordA => Self::DwordA,
            super::FieldType::DwordB => Self::DwordB,
            super::FieldType::DwordC => Self::Float,
            super::FieldType::Vector => Self::Vector,
            super::FieldType::String => Self::String,
            super::FieldType::Buffer => Self::Buffer,
        }
    }
}

/// Number of bytes consumed by one 64-bit float field.
const F64_BYTES: usize = 8;

/// One raw token tag byte paired with its decoded closed-set tag.
pub(super) struct DecodedTokenTag {
    /// Raw tag byte read from the stream.
    pub(super) raw: u8,

    /// Decoded token tag matching the raw byte.
    pub(super) tag: TokenTag,
}

/// Decoded value token from one new-style stream field.
pub(super) enum NewValue {
    /// Unsigned 32-bit integer or float bit pattern.
    U32 {
        /// Stored 32-bit payload.
        value: u32,
    },

    /// Three little-endian doubles.
    Vec3 {
        /// Decoded vector components.
        value: super::super::AiGraphPoint,
    },

    /// NUL-terminated length-prefixed string.
    Str {
        /// Decoded UTF-8 payload.
        value: String,
    },

    /// Raw route-table payload.
    Buffer {
        /// Decoded byte payload.
        value: Vec<u8>,
    },
}

/// Bounds-checked cursor over graph file bytes.
pub(super) struct Cursor<'a> {
    /// Logical input path used in diagnostics.
    pub(super) input: &'a str,

    /// Complete file bytes.
    bytes: &'a [u8],

    /// Byte position of the next unread token in `bytes`.
    pub(super) offset: usize,
}

impl<'a> Cursor<'a> {
    /// Creates a cursor at byte offset zero.
    pub(super) fn new(input: &'a str, bytes: &'a [u8]) -> Self {
        Self {
            input,
            bytes,
            offset: 0,
        }
    }

    /// Builds one malformed-graph diagnostic at the current offset.
    pub(super) fn error(&self, reason: impl Into<String>) -> MissionError {
        graph_error(self.input, self.offset, reason)
    }

    /// Returns the number of unread bytes.
    pub(super) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    /// Peeks the next byte without consuming it.
    pub(super) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.offset).copied()
    }

    /// Reads exactly `length` bytes or fails at end of input.
    pub(super) fn take(&mut self, length: usize) -> Result<&'a [u8], MissionError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or_else(|| self.error("graph stream length overflow"))?;

        if end > self.bytes.len() {
            return Err(self.error("graph stream ended unexpectedly"));
        }

        let bytes = &self.bytes[self.offset..end];
        self.offset = end;

        Ok(bytes)
    }

    /// Reads one unsigned byte.
    pub(super) fn u8(&mut self) -> Result<u8, MissionError> {
        Ok(self.take(1)?[0])
    }

    /// Reads one little-endian unsigned 16-bit word.
    pub(super) fn u16_le(&mut self) -> Result<u16, MissionError> {
        let bytes = self.take(2)?;

        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Reads one little-endian unsigned 32-bit word.
    pub(super) fn u32_le(&mut self) -> Result<u32, MissionError> {
        let bytes = self.take(4)?;

        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads three little-endian 64-bit floats.
    pub(super) fn vec3(&mut self) -> Result<super::super::AiGraphPoint, MissionError> {
        let mut values = [0.0_f64; 3];

        for value in &mut values {
            let raw: [u8; F64_BYTES] = self
                .take(F64_BYTES)?
                .try_into()
                .map_err(|_| self.error("graph vector was truncated"))?;

            *value = f64::from_bits(u64::from_le_bytes(raw));
        }

        Ok(super::super::AiGraphPoint::new(
            values[0], values[1], values[2],
        ))
    }

    /// Reads one tagged dword token matching one of the allowed tags.
    pub(super) fn tagged_dword(
        &mut self,
        allowed: &[TokenTag],
        label: &str,
    ) -> Result<u32, MissionError> {
        let decoded = self.decode_tag(label)?;

        if !allowed.contains(&decoded.tag) {
            return Err(self.error(format!("{label}: unexpected token tag {}", decoded.raw)));
        }

        self.u32_le()
    }

    /// Reads one tagged float token written as a dword bit pattern.
    pub(super) fn tagged_float(&mut self) -> Result<f32, MissionError> {
        Ok(f32::from_bits(
            self.tagged_dword(&[TokenTag::Float], "graph float")?,
        ))
    }

    /// Reads one tagged 16-bit word token.
    pub(super) fn tagged_word(&mut self) -> Result<u16, MissionError> {
        self.read_tag(TokenTag::Word, "graph word")?;

        self.u16_le()
    }

    /// Reads one tagged byte token.
    pub(super) fn tagged_byte(&mut self) -> Result<u8, MissionError> {
        self.read_tag(TokenTag::Byte, "graph byte")?;

        self.u8()
    }

    /// Reads one tagged three-double vector token.
    pub(super) fn tagged_vector(&mut self) -> Result<super::super::AiGraphPoint, MissionError> {
        self.read_tag(TokenTag::Vector, "graph vector")?;

        self.vec3()
    }

    /// Reads one string token's tag, length byte and UTF-8 content.
    pub(super) fn tagged_string(&mut self) -> Result<String, MissionError> {
        self.read_tag(TokenTag::String, "graph string")?;

        let length = usize::from(self.u8()?);
        let bytes = self.take(length)?;
        let end = bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len());
        let text = std::str::from_utf8(&bytes[..end])
            .map_err(|_| self.error("graph string is not valid UTF-8"))?;

        Ok(text.to_owned())
    }

    /// Reads one tagged raw-buffer token.
    pub(super) fn tagged_buffer(&mut self) -> Result<Vec<u8>, MissionError> {
        self.read_tag(TokenTag::Byte, "graph buffer")?;

        let kind = self.u8()?;
        let expected = TokenTag::Buffer.wire();

        if kind != expected {
            return Err(self.error("graph buffer: invalid buffer discriminant"));
        }

        let length = self.tagged_dword(&[TokenTag::DwordB], "graph buffer length")?;
        let length = usize::try_from(length)
            .map_err(|_| self.error("graph buffer length does not fit usize"))?;

        Ok(self.take(length)?.to_vec())
    }

    /// Reads one new-style field hash token.
    pub(super) fn field_hash(&mut self) -> Result<u32, MissionError> {
        self.tagged_dword(&[TokenTag::DwordA], "graph field hash")
    }

    /// Reads one new-style field type token.
    pub(super) fn field_type(&mut self) -> Result<u8, MissionError> {
        self.read_tag(TokenTag::Byte, "graph field type")?;

        self.u8()
    }

    /// Decodes one raw tag byte and validates it exists in the closed set.
    fn decode_tag(&mut self, label: &str) -> Result<DecodedTokenTag, MissionError> {
        let raw = self.u8()?;
        let tag = TokenTag::from_raw(raw)
            .ok_or_else(|| self.error(format!("{label}: unknown token tag {raw}")))?;

        Ok(DecodedTokenTag { raw, tag })
    }

    /// Reads one specific token tag or reports a mismatch.
    fn read_tag(&mut self, expected: TokenTag, label: &str) -> Result<TokenTag, MissionError> {
        let decoded = self.decode_tag(label)?;

        if decoded.tag != expected {
            return Err(self.error(format!("{label}: unexpected token tag {}", decoded.raw)));
        }

        Ok(decoded.tag)
    }
}
