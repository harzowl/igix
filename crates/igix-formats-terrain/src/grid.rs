//! Bitmap-grid (`.bit`) and height-grid (`.hmp`) table and payload parsing.

use std::ops::Deref;

use crate::error::{TerrainError, TerrainErrorKind};

/// Byte size of the fixed 256-record table preceding grid payloads.
const GRID_TABLE_SIZE: usize = 0xc00;

/// Byte size of one grid table record: stale offset, flags and count.
const GRID_RECORD_SIZE: usize = 12;

/// Number of records in the fixed grid table.
const GRID_RECORD_COUNT: usize = 256;

/// One grid payload addressed by record index and table count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridEntry<'a> {
    /// Zero-based slot in the fixed 256-record table.
    record_index: usize,

    /// Stale data-offset field preserved from the table record.
    data_offset: u32,

    /// Raw flags word preserved from the table record.
    flags: u32,

    /// Grid count word, zero for unused slots or 32/64/128/256.
    count: u32,

    /// Borrowed payload bytes owned by this record in table order.
    payload: &'a [u8],
}

impl<'a> GridEntry<'a> {
    /// Returns the record table slot index.
    #[must_use]
    pub fn record_index(&self) -> usize {
        self.record_index
    }

    /// Returns the stale table data-offset word without using it for addressing.
    #[must_use]
    pub fn data_offset(&self) -> u32 {
        self.data_offset
    }

    /// Returns the raw flags word preserved from the table.
    #[must_use]
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns the stored grid count, or zero for an unused table slot.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Returns the payload bytes owned by this record.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }
}

/// Parsed grid table and payload slices shared by bitmap and height views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridData<'a> {
    /// Complete original input bytes.
    bytes: &'a [u8],

    /// Table slots in record order.
    entries: Vec<GridEntry<'a>>,

    /// Bytes after the last sequential payload.
    trailing: &'a [u8],
}

impl<'a> GridData<'a> {
    /// Parses the fixed table and assigns payloads in table order.
    fn parse<F>(bytes: &'a [u8], payload_size: F) -> Result<Self, TerrainError>
    where
        F: Fn(u32) -> usize,
    {
        if bytes.len() < GRID_TABLE_SIZE {
            return Err(TerrainError::new(TerrainErrorKind::InvalidGridHeader, 0));
        }

        let mut entries = Vec::with_capacity(GRID_RECORD_COUNT);
        let mut payload_offset = GRID_TABLE_SIZE;

        for index in 0..GRID_RECORD_COUNT {
            let record_offset = index * GRID_RECORD_SIZE;
            let data_offset = record_word(bytes, record_offset);
            let flags = record_word(bytes, record_offset + 4);
            let count = record_word(bytes, record_offset + 8);

            if count != 0 && !matches!(count, 32 | 64 | 128 | 256) {
                return Err(TerrainError::new(
                    TerrainErrorKind::InvalidGridCount,
                    record_offset + 8,
                ));
            }

            let size = if count == 0 { 0 } else { payload_size(count) };
            let payload_end = payload_offset
                .checked_add(size)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| {
                    TerrainError::new(TerrainErrorKind::InvalidGridPayload, payload_offset)
                })?;

            entries.push(GridEntry {
                record_index: index,
                data_offset,
                flags,
                count,
                payload: &bytes[payload_offset..payload_end],
            });
            payload_offset = payload_end;
        }

        Ok(Self {
            bytes,
            entries,
            trailing: &bytes[payload_offset..],
        })
    }

    /// Returns the complete original grid file bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns all table entries in record order.
    #[must_use]
    pub fn entries(&self) -> &[GridEntry<'a>] {
        &self.entries
    }

    /// Returns one entry by table slot index.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&GridEntry<'a>> {
        self.entries.get(index)
    }

    /// Returns bytes following the sequential payload region.
    #[must_use]
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }
}

/// Parsed 256-entry `.bit` bitmap-grid table and row-major masks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapGrid<'a> {
    /// Shared table framing and payload slices.
    data: GridData<'a>,
}

impl<'a> BitmapGrid<'a> {
    /// Parses the fixed grid table and assigns sequential bit-mask payloads.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TerrainError> {
        Ok(Self {
            data: GridData::parse(bytes, bitmap_payload_bytes)?,
        })
    }

    /// Samples one row-major bit, returning `None` outside a populated grid.
    #[must_use]
    pub fn bit(&self, entry_index: usize, x: u32, y: u32) -> Option<bool> {
        let entry = self.data.entry(entry_index)?;

        if entry.count() == 0 || x >= entry.count() || y >= entry.count() {
            return None;
        }

        let count = entry.count() as usize;
        let byte_index = y as usize * (count / 8) + x as usize / 8;
        let byte = entry.payload()[byte_index];

        Some((byte & (1_u8 << (x & 7))) != 0)
    }
}

impl<'a> Deref for BitmapGrid<'a> {
    type Target = GridData<'a>;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

/// Parsed 256-entry `.hmp` height-grid table and signed samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightGrid<'a> {
    /// Shared table framing and payload slices.
    data: GridData<'a>,
}

impl<'a> HeightGrid<'a> {
    /// Parses the fixed grid table and assigns sequential height payloads.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TerrainError> {
        Ok(Self {
            data: GridData::parse(bytes, height_payload_bytes)?,
        })
    }

    /// Samples one signed height byte from the bordered `(count + 1)` grid.
    #[must_use]
    pub fn sample(&self, entry_index: usize, x: u32, y: u32) -> Option<i8> {
        let entry = self.data.entry(entry_index)?;

        if entry.count() == 0 || x > entry.count() || y > entry.count() {
            return None;
        }

        let stride = entry.count() as usize + 1;
        let index = y as usize * stride + x as usize;

        Some(entry.payload()[index] as i8)
    }
}

impl<'a> Deref for HeightGrid<'a> {
    type Target = GridData<'a>;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

/// Reads one little-endian `u32` from the already length-checked grid table.
fn record_word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Computes the sequential bit-mask payload byte count for one `.bit` count.
fn bitmap_payload_bytes(count: u32) -> usize {
    let side = count as usize;

    side * side / 8
}

/// Computes the sequential sample byte count for one `.hmp` bordered grid.
fn height_payload_bytes(count: u32) -> usize {
    let side = count as usize + 1;

    side * side
}
