//! Terrain control-tree (`.ctr`) cell parsing and geometry-offset checks.

use crate::error::{TerrainError, TerrainErrorKind};
use crate::geometry::TerrainGeometry;

/// Fixed byte size of one documented control-tree cell record.
const CELL_SIZE: usize = 32;

/// Offset of the eight child u16 indices inside a cell record.
const CHILDREN_OFFSET: usize = 0;

/// Offset of the eight rotation bytes inside a cell record.
const ROTATIONS_OFFSET: usize = 16;

/// Offset of the active-child mask byte inside a cell record.
const ACTIVE_MASK_OFFSET: usize = 24;

/// Offset of the geometry byte offset word inside a cell record.
const GEOMETRY_OFFSET_OFFSET: usize = 28;

/// Child cell index and rotation byte stored for one spatial terrain slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TerrainSlot {
    /// Child cell index stored at the slot's two-byte field from cell offset zero.
    pub child: u16,

    /// Raw rotation byte stored at the slot's byte from cell offset sixteen.
    pub rotation: u8,
}

/// Eight spatial child and rotation records decoded from one control cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainSlots {
    /// Child and rotation stored for spatial slot zero.
    first: TerrainSlot,

    /// Child and rotation stored for spatial slot one.
    second: TerrainSlot,

    /// Child and rotation stored for spatial slot two.
    third: TerrainSlot,

    /// Child and rotation stored for spatial slot three.
    fourth: TerrainSlot,

    /// Child and rotation stored for spatial slot four.
    fifth: TerrainSlot,

    /// Child and rotation stored for spatial slot five.
    sixth: TerrainSlot,

    /// Child and rotation stored for spatial slot six.
    seventh: TerrainSlot,

    /// Child and rotation stored for spatial slot seven.
    eighth: TerrainSlot,
}

impl TerrainSlots {
    /// Returns the child and rotation record for a spatial slot when in range.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<TerrainSlot> {
        match slot {
            0 => Some(self.first),
            1 => Some(self.second),
            2 => Some(self.third),
            3 => Some(self.fourth),
            4 => Some(self.fifth),
            5 => Some(self.sixth),
            6 => Some(self.seventh),
            7 => Some(self.eighth),
            _ => None,
        }
    }
}

/// One 32-byte terrain control cell preserving its original bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainCell<'a> {
    /// Original 32 record bytes including undocumented padding and inactive fields.
    raw: &'a [u8],

    /// Eight stored child and rotation records for spatial slots.
    slots: TerrainSlots,

    /// Bit mask selecting which child slots are active.
    active_mask: u8,

    /// Byte offset into the paired `.cmd` geometry file.
    geometry_offset: u32,
}

impl<'a> TerrainCell<'a> {
    /// Returns the original cell record bytes without reinterpretation.
    #[must_use]
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// Returns the child and rotation record for one spatial slot when in range.
    #[must_use]
    pub fn slot(&self, slot: usize) -> Option<TerrainSlot> {
        self.slots.get(slot)
    }

    /// Returns the active-child bit mask byte.
    #[must_use]
    pub fn active_mask(&self) -> u8 {
        self.active_mask
    }

    /// Reports whether one spatial child slot bit is set.
    #[must_use]
    pub fn is_active(&self, slot: usize) -> bool {
        slot < 8 && (self.active_mask & (1_u8 << slot)) != 0
    }

    /// Returns the paired geometry block byte offset.
    #[must_use]
    pub fn geometry_offset(&self) -> u32 {
        self.geometry_offset
    }
}

/// Parsed `.ctr` control tree borrowing all cell records from the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainControlTree<'a> {
    /// Complete original file bytes.
    bytes: &'a [u8],

    /// Cells in file order; index zero is the unused null cell and one is the root.
    cells: Vec<TerrainCell<'a>>,
}

impl<'a> TerrainControlTree<'a> {
    /// Parses 32-byte cells and validates active child indices and rotations.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TerrainError> {
        if bytes.len() < CELL_SIZE * 2 {
            return Err(TerrainError::new(TerrainErrorKind::TooShort, 0));
        }

        if !bytes.len().is_multiple_of(CELL_SIZE) {
            return Err(TerrainError::new(
                TerrainErrorKind::InvalidControlSize,
                bytes.len(),
            ));
        }

        let count = bytes.len() / CELL_SIZE;
        let mut cells = Vec::with_capacity(count);

        for index in 0..count {
            cells.push(parse_cell(bytes, index, count)?);
        }

        Ok(Self { bytes, cells })
    }

    /// Returns the complete original `.ctr` bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns all cells in file order.
    #[must_use]
    pub fn cells(&self) -> &[TerrainCell<'a>] {
        &self.cells
    }

    /// Returns a cell by index, or `None` beyond the parsed table.
    #[must_use]
    pub fn cell(&self, index: usize) -> Option<&TerrainCell<'a>> {
        self.cells.get(index)
    }

    /// Returns the root cell at fixed index one.
    #[must_use]
    pub fn root(&self) -> &TerrainCell<'a> {
        &self.cells[1]
    }

    /// Checks every cell geometry offset addresses a parsed `.cmd` block start.
    pub fn validate_geometry(&self, geometry: &TerrainGeometry<'_>) -> Result<(), TerrainError> {
        for (index, cell) in self.cells.iter().enumerate() {
            if geometry.block_at(cell.geometry_offset() as usize).is_none() {
                return Err(TerrainError::new(
                    TerrainErrorKind::MissingGeometryBlock,
                    index * CELL_SIZE + GEOMETRY_OFFSET_OFFSET,
                ));
            }
        }

        Ok(())
    }
}

/// Decodes and validates one cell from its absolute byte offset.
fn parse_cell<'a>(
    bytes: &'a [u8],
    index: usize,
    cell_count: usize,
) -> Result<TerrainCell<'a>, TerrainError> {
    let base = index * CELL_SIZE;
    let raw = &bytes[base..base + CELL_SIZE];
    let slots = decode_slots(bytes, base);
    let active_mask = bytes[base + ACTIVE_MASK_OFFSET];
    let geometry_offset = u32::from_le_bytes([
        bytes[base + GEOMETRY_OFFSET_OFFSET],
        bytes[base + GEOMETRY_OFFSET_OFFSET + 1],
        bytes[base + GEOMETRY_OFFSET_OFFSET + 2],
        bytes[base + GEOMETRY_OFFSET_OFFSET + 3],
    ]);

    for slot in 0..8 {
        let entry = slots.get(slot).unwrap_or_default();

        validate_active_slot(
            base,
            cell_count,
            active_mask,
            slot,
            entry.child,
            entry.rotation,
        )?;
    }

    Ok(TerrainCell {
        raw,
        slots,
        active_mask,
        geometry_offset,
    })
}

/// Decodes all eight child and rotation records from one cell record.
fn decode_slots(bytes: &[u8], base: usize) -> TerrainSlots {
    TerrainSlots {
        first: decode_slot(bytes, base, 0),
        second: decode_slot(bytes, base, 1),
        third: decode_slot(bytes, base, 2),
        fourth: decode_slot(bytes, base, 3),
        fifth: decode_slot(bytes, base, 4),
        sixth: decode_slot(bytes, base, 5),
        seventh: decode_slot(bytes, base, 6),
        eighth: decode_slot(bytes, base, 7),
    }
}

/// Decodes the child index and rotation byte for one spatial slot.
fn decode_slot(bytes: &[u8], base: usize, slot: usize) -> TerrainSlot {
    let child_offset = base + CHILDREN_OFFSET + slot * 2;
    let rotation_offset = base + ROTATIONS_OFFSET + slot;

    TerrainSlot {
        child: u16::from_le_bytes([bytes[child_offset], bytes[child_offset + 1]]),
        rotation: bytes[rotation_offset],
    }
}

/// Validates child bounds and rotation range for one active slot bit.
fn validate_active_slot(
    base: usize,
    cell_count: usize,
    active_mask: u8,
    slot: usize,
    child: u16,
    rotation: u8,
) -> Result<(), TerrainError> {
    if (active_mask & (1_u8 << slot)) == 0 {
        return Ok(());
    }

    if usize::from(child) >= cell_count {
        return Err(TerrainError::new(
            TerrainErrorKind::InvalidCellIndex,
            base + CHILDREN_OFFSET + slot * 2,
        ));
    }

    if rotation > 7 {
        return Err(TerrainError::new(
            TerrainErrorKind::InvalidRotation,
            base + ROTATIONS_OFFSET + slot,
        ));
    }

    Ok(())
}
