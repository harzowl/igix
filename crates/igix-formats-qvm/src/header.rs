//! QVM v8 header and offset-table parsing.

use igix_core::read_u32_le;

use crate::error::{QvmError, QvmErrorKind};
use crate::text::decode_latin1;

/// Fixed QVM header byte length.
pub const HEADER_SIZE: usize = 60;

/// Raw little-endian words from one QVM v8 header in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFields {
    /// Root magic word stored at header offset 0.
    pub magic: u32,

    /// Format version word stored at header offset 4.
    pub version: u32,

    /// Layout field word stored at header offset 8.
    pub layout_field: u32,

    /// Byte offset of the identifier offset table at header offset 12.
    pub identifier_table_offset: u32,

    /// Byte offset of the identifier data block at header offset 16.
    pub identifier_data_offset: u32,

    /// Identifier offset-table byte length at header offset 20.
    pub identifier_table_byte_len: u32,

    /// Identifier data-block byte length at header offset 24.
    pub identifier_data_byte_len: u32,

    /// Byte offset of the string offset table at header offset 28.
    pub string_table_offset: u32,

    /// Byte offset of the string data block at header offset 32.
    pub string_data_offset: u32,

    /// String offset-table byte length at header offset 36.
    pub string_table_byte_len: u32,

    /// String data-block byte length at header offset 40.
    pub string_data_byte_len: u32,

    /// Byte offset of the decoded code section at header offset 44.
    pub code_offset: u32,

    /// Encoded instruction stream length at header offset 48.
    pub code_size: u32,

    /// Default stack word count at header offset 52.
    pub stack_words_default: u32,

    /// Default globals word count at header offset 56.
    pub globals_words_default: u32,
}

/// One offset/size header word-index pair for a declared section.
#[derive(Debug, Clone, Copy)]
struct SectionFieldPair {
    /// Header word index holding the section byte offset.
    offset_index: usize,

    /// Header word index holding the section byte length.
    size_index: usize,
}

/// Pairs of offset/size header field indices for the five declared sections.
const SECTION_FIELDS: [SectionFieldPair; 5] = [
    SectionFieldPair {
        offset_index: 3,
        size_index: 5,
    },
    SectionFieldPair {
        offset_index: 4,
        size_index: 6,
    },
    SectionFieldPair {
        offset_index: 7,
        size_index: 9,
    },
    SectionFieldPair {
        offset_index: 8,
        size_index: 10,
    },
    SectionFieldPair {
        offset_index: 11,
        size_index: 12,
    },
];

/// Half-open byte range of one declared QVM section.
#[derive(Debug, Clone, Copy)]
struct SectionRange {
    /// First byte offset included in the section range.
    start: usize,

    /// First byte offset after the section range.
    end: usize,
}

/// Parsed QVM v8 header retaining all fifteen original words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeader {
    /// Raw little-endian header words copied from the input.
    fields: QvmHeaderFields,
}

impl QvmHeader {
    /// Parses and validates the 60-byte header and all five section ranges.
    pub fn parse(bytes: &[u8]) -> Result<Self, QvmError> {
        if bytes.len() < HEADER_SIZE {
            return Err(QvmError::new(QvmErrorKind::TooShort, 0));
        }

        if &bytes[0..4] != b"LOOP" {
            return Err(QvmError::new(QvmErrorKind::BadMagic, 0));
        }

        let fields = QvmHeaderFields {
            magic: read_header_word(bytes, 0)?,
            version: read_header_word(bytes, 1)?,
            layout_field: read_header_word(bytes, 2)?,
            identifier_table_offset: read_header_word(bytes, 3)?,
            identifier_data_offset: read_header_word(bytes, 4)?,
            identifier_table_byte_len: read_header_word(bytes, 5)?,
            identifier_data_byte_len: read_header_word(bytes, 6)?,
            string_table_offset: read_header_word(bytes, 7)?,
            string_data_offset: read_header_word(bytes, 8)?,
            string_table_byte_len: read_header_word(bytes, 9)?,
            string_data_byte_len: read_header_word(bytes, 10)?,
            code_offset: read_header_word(bytes, 11)?,
            code_size: read_header_word(bytes, 12)?,
            stack_words_default: read_header_word(bytes, 13)?,
            globals_words_default: read_header_word(bytes, 14)?,
        };

        if fields.version != 8 {
            return Err(QvmError::new(QvmErrorKind::UnsupportedVersion, 4));
        }

        if fields.layout_field <= 4 {
            return Err(QvmError::new(QvmErrorKind::UnsupportedLayoutField, 8));
        }

        let header = Self { fields };

        header.validate_sections(bytes.len())?;

        Ok(header)
    }

    /// Returns the raw header words in file order.
    #[must_use]
    pub fn fields(&self) -> &QvmHeaderFields {
        &self.fields
    }

    /// Returns the QVM format version word, validated as eight.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.fields.version
    }

    /// Returns the layout field at header offset 8, validated above four.
    #[must_use]
    pub fn layout_field(&self) -> u32 {
        self.fields.layout_field
    }

    /// Returns the byte offset of the identifier offset table.
    #[must_use]
    pub fn identifier_table_offset(&self) -> usize {
        self.fields.identifier_table_offset as usize
    }

    /// Returns the byte offset of the identifier NUL-terminated data block.
    #[must_use]
    pub fn identifier_data_offset(&self) -> usize {
        self.fields.identifier_data_offset as usize
    }

    /// Returns the identifier table byte length, a multiple of four.
    #[must_use]
    pub fn identifier_table_byte_len(&self) -> usize {
        self.fields.identifier_table_byte_len as usize
    }

    /// Returns the byte size of the identifier NUL-terminated data block at header offset 24.
    #[must_use]
    pub fn identifier_data_byte_len(&self) -> usize {
        self.fields.identifier_data_byte_len as usize
    }

    /// Returns the byte offset of the string offset table.
    #[must_use]
    pub fn string_table_offset(&self) -> usize {
        self.fields.string_table_offset as usize
    }

    /// Returns the byte offset of the string NUL-terminated data block.
    #[must_use]
    pub fn string_data_offset(&self) -> usize {
        self.fields.string_data_offset as usize
    }

    /// Returns the string table byte length, a multiple of four.
    #[must_use]
    pub fn string_table_byte_len(&self) -> usize {
        self.fields.string_table_byte_len as usize
    }

    /// Returns the byte size of the string-literal data block at header offset 40.
    #[must_use]
    pub fn string_data_byte_len(&self) -> usize {
        self.fields.string_data_byte_len as usize
    }

    /// Returns the byte offset of the decoded code section.
    #[must_use]
    pub fn code_offset(&self) -> usize {
        self.fields.code_offset as usize
    }

    /// Returns the encoded instruction stream length declared at header offset 48.
    #[must_use]
    pub fn code_size(&self) -> usize {
        self.fields.code_size as usize
    }

    /// Returns the raw default stack word count stored at header offset 52.
    #[must_use]
    pub fn stack_words_default(&self) -> u32 {
        self.fields.stack_words_default
    }

    /// Returns the raw default globals word count stored at header offset 56.
    #[must_use]
    pub fn globals_words_default(&self) -> u32 {
        self.fields.globals_words_default
    }

    /// Reads one raw header word by its file-order word index.
    fn word(&self, index: usize) -> u32 {
        match index {
            0 => self.fields.magic,
            1 => self.fields.version,
            2 => self.fields.layout_field,
            3 => self.fields.identifier_table_offset,
            4 => self.fields.identifier_data_offset,
            5 => self.fields.identifier_table_byte_len,
            6 => self.fields.identifier_data_byte_len,
            7 => self.fields.string_table_offset,
            8 => self.fields.string_data_offset,
            9 => self.fields.string_table_byte_len,
            10 => self.fields.string_data_byte_len,
            11 => self.fields.code_offset,
            12 => self.fields.code_size,
            13 => self.fields.stack_words_default,
            _ => self.fields.globals_words_default,
        }
    }

    /// Validates section bounds, header separation and pairwise non-overlap.
    fn validate_sections(&self, file_len: usize) -> Result<(), QvmError> {
        let mut ranges = Vec::with_capacity(SECTION_FIELDS.len());

        for fields in SECTION_FIELDS.iter().copied() {
            let offset = self.word(fields.offset_index) as usize;
            let length = self.word(fields.size_index) as usize;
            let end = offset
                .checked_add(length)
                .filter(|end| *end <= file_len)
                .ok_or_else(|| {
                    QvmError::new(QvmErrorKind::SectionOutOfBounds, fields.size_index * 4)
                })?;

            if length > 0 && offset < HEADER_SIZE {
                return Err(QvmError::new(
                    QvmErrorKind::SectionOverlapsHeader,
                    fields.offset_index * 4,
                ));
            }

            ranges.push(SectionRange { start: offset, end });
        }

        for left in 0..ranges.len() {
            for right in left + 1..ranges.len() {
                if ranges_overlap(ranges[left], ranges[right]) {
                    return Err(QvmError::new(
                        QvmErrorKind::OverlappingSections,
                        SECTION_FIELDS[right].offset_index * 4,
                    ));
                }
            }
        }

        Ok(())
    }
}

/// Reads one little-endian header word from its file-order word index.
fn read_header_word(bytes: &[u8], index: usize) -> Result<u32, QvmError> {
    let offset = index * 4;

    read_u32_le(bytes, offset).ok_or_else(|| QvmError::new(QvmErrorKind::TooShort, offset))
}

/// Reports whether two half-open section ranges intersect with positive length.
fn ranges_overlap(left: SectionRange, right: SectionRange) -> bool {
    left.start < left.end
        && right.start < right.end
        && left.start < right.end
        && right.start < left.end
}

/// Parsed QVM offset table resolving entries inside one Latin-1 data block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QvmTable {
    /// Byte offset of the `u32` offset array.
    table_offset: usize,

    /// Byte offset of the NUL-terminated data block.
    data_offset: usize,

    /// Stored offset-array length in bytes copied from the header field.
    table_bytes: usize,

    /// Stored data-block length in bytes copied from the header field.
    data_bytes: usize,

    /// Decoded Latin-1 entries in table index order.
    entries: Vec<String>,
}

impl QvmTable {
    /// Parses one table, validating alignment, offsets and NUL terminators.
    pub(crate) fn parse(
        bytes: &[u8],
        table_offset: usize,
        data_offset: usize,
        table_bytes: usize,
        data_bytes: usize,
    ) -> Result<Self, QvmError> {
        if !table_bytes.is_multiple_of(4) {
            return Err(QvmError::new(
                QvmErrorKind::InvalidTableAlignment,
                table_offset,
            ));
        }

        let count = table_bytes / 4;
        let data_end = data_offset + data_bytes;
        let mut entries = Vec::with_capacity(count);

        for index in 0..count {
            let entry_offset = table_offset + index * 4;
            let relative = read_u32_le(bytes, entry_offset)
                .ok_or_else(|| QvmError::new(QvmErrorKind::TableOffsetOutOfRange, entry_offset))?
                as usize;

            if relative >= data_bytes {
                return Err(QvmError::new(
                    QvmErrorKind::TableOffsetOutOfRange,
                    entry_offset,
                ));
            }

            let string_start = data_offset + relative;
            let terminator = bytes[string_start..data_end]
                .iter()
                .position(|byte| *byte == 0)
                .ok_or_else(|| {
                    QvmError::new(QvmErrorKind::UnterminatedTableString, string_start)
                })?;

            entries.push(decode_latin1(
                &bytes[string_start..string_start + terminator],
            ));
        }

        Ok(Self {
            table_offset,
            data_offset,
            table_bytes,
            data_bytes,
            entries,
        })
    }

    /// Returns where the fixed-width offset array begins in the file.
    #[must_use]
    pub fn table_offset(&self) -> usize {
        self.table_offset
    }

    /// Returns the byte offset of the string data block.
    #[must_use]
    pub fn data_offset(&self) -> usize {
        self.data_offset
    }

    /// Returns how many bytes the fixed-width offset array occupies, four per entry.
    #[must_use]
    pub fn table_byte_len(&self) -> usize {
        self.table_bytes
    }

    /// Returns how many bytes belong to the NUL-terminated data block.
    #[must_use]
    pub fn data_byte_len(&self) -> usize {
        self.data_bytes
    }

    /// Returns the number of resolved entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether the table contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns all decoded entries in table index order.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Resolves one table index to its Latin-1 text, or `None` past the end.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&str> {
        self.entries.get(index).map(String::as_str)
    }
}
