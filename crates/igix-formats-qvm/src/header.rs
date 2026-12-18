//! QVM v8 header and offset-table parsing.

use igix_core::read_u32_le;

use crate::error::{QvmError, QvmErrorKind};
use crate::text::decode_latin1;

/// Fixed QVM header byte length.
pub const HEADER_SIZE: usize = 60;

/// Number of little-endian `u32` words in the QVM header.
const HEADER_WORDS: usize = 15;

/// Pairs of offset/size header field indices for the five declared sections.
const SECTION_FIELDS: [(usize, usize); 5] = [(3, 5), (4, 6), (7, 9), (8, 10), (11, 12)];

/// Parsed QVM v8 header retaining all fifteen original words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeader {
    /// Raw little-endian header words copied from the input.
    fields: [u32; HEADER_WORDS],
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

        let mut fields = [0_u32; HEADER_WORDS];

        for (index, field) in fields.iter_mut().enumerate() {
            *field = read_u32_le(bytes, index * 4)
                .ok_or_else(|| QvmError::new(QvmErrorKind::TooShort, index * 4))?;
        }

        if fields[1] != 8 {
            return Err(QvmError::new(QvmErrorKind::UnsupportedVersion, 4));
        }

        if fields[2] <= 4 {
            return Err(QvmError::new(QvmErrorKind::UnsupportedLayoutField, 8));
        }

        let header = Self { fields };

        header.validate_sections(bytes.len())?;

        Ok(header)
    }

    /// Returns the raw header words in file order.
    #[must_use]
    pub fn fields(&self) -> &[u32; HEADER_WORDS] {
        &self.fields
    }

    /// Returns the QVM format version word, validated as eight.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.fields[1]
    }

    /// Returns the layout field at header offset 8, validated above four.
    #[must_use]
    pub fn layout_field(&self) -> u32 {
        self.fields[2]
    }

    /// Returns the byte offset of the identifier offset table.
    #[must_use]
    pub fn identifier_table_offset(&self) -> usize {
        self.fields[3] as usize
    }

    /// Returns the byte offset of the identifier NUL-terminated data block.
    #[must_use]
    pub fn identifier_data_offset(&self) -> usize {
        self.fields[4] as usize
    }

    /// Returns the identifier table byte length, a multiple of four.
    #[must_use]
    pub fn identifier_table_byte_len(&self) -> usize {
        self.fields[5] as usize
    }

    /// Returns the byte size of the identifier NUL-terminated data block at header offset 24.
    #[must_use]
    pub fn identifier_data_byte_len(&self) -> usize {
        self.fields[6] as usize
    }

    /// Returns the byte offset of the string offset table.
    #[must_use]
    pub fn string_table_offset(&self) -> usize {
        self.fields[7] as usize
    }

    /// Returns the byte offset of the string NUL-terminated data block.
    #[must_use]
    pub fn string_data_offset(&self) -> usize {
        self.fields[8] as usize
    }

    /// Returns the string table byte length, a multiple of four.
    #[must_use]
    pub fn string_table_byte_len(&self) -> usize {
        self.fields[9] as usize
    }

    /// Returns the byte size of the string-literal data block at header offset 40.
    #[must_use]
    pub fn string_data_byte_len(&self) -> usize {
        self.fields[10] as usize
    }

    /// Returns the byte offset of the decoded code section.
    #[must_use]
    pub fn code_offset(&self) -> usize {
        self.fields[11] as usize
    }

    /// Returns the encoded instruction stream length declared at header offset 48.
    #[must_use]
    pub fn code_size(&self) -> usize {
        self.fields[12] as usize
    }

    /// Returns the raw default stack word count stored at header offset 52.
    #[must_use]
    pub fn stack_words_default(&self) -> u32 {
        self.fields[13]
    }

    /// Returns the raw default globals word count stored at header offset 56.
    #[must_use]
    pub fn globals_words_default(&self) -> u32 {
        self.fields[14]
    }

    /// Validates section bounds, header separation and pairwise non-overlap.
    fn validate_sections(&self, file_len: usize) -> Result<(), QvmError> {
        let mut ranges = [(0_usize, 0_usize); 5];

        for (index, (offset_index, size_index)) in SECTION_FIELDS.iter().copied().enumerate() {
            let offset = self.fields[offset_index] as usize;
            let length = self.fields[size_index] as usize;
            let end = offset
                .checked_add(length)
                .filter(|end| *end <= file_len)
                .ok_or_else(|| QvmError::new(QvmErrorKind::SectionOutOfBounds, size_index * 4))?;

            if length > 0 && offset < HEADER_SIZE {
                return Err(QvmError::new(
                    QvmErrorKind::SectionOverlapsHeader,
                    offset_index * 4,
                ));
            }

            ranges[index] = (offset, end);
        }

        for left in 0..ranges.len() {
            for right in left + 1..ranges.len() {
                if ranges_overlap(ranges[left], ranges[right]) {
                    return Err(QvmError::new(
                        QvmErrorKind::OverlappingSections,
                        SECTION_FIELDS[right].0 * 4,
                    ));
                }
            }
        }

        Ok(())
    }
}

/// Reports whether two half-open section ranges intersect with positive length.
fn ranges_overlap(left: (usize, usize), right: (usize, usize)) -> bool {
    left.0 < left.1 && right.0 < right.1 && left.0 < right.1 && right.0 < left.1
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
