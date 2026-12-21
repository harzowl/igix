//! Owned terrain control-cell storage for spatial collision traversal.

/// Eight owned child-cell indices addressed by spatial corner slot.
#[derive(Debug, Clone)]
pub(super) struct ChildCellLinks {
    /// Child index stored for the first spatial corner.
    child_first: u16,

    /// Child index stored for the second spatial corner.
    child_second: u16,

    /// Child index stored for the third spatial corner.
    child_third: u16,

    /// Child index stored for the fourth spatial corner.
    child_fourth: u16,

    /// Child index stored for the fifth spatial corner.
    child_fifth: u16,

    /// Child index stored for the sixth spatial corner.
    child_sixth: u16,

    /// Child index stored for the seventh spatial corner.
    child_seventh: u16,

    /// Child index stored for the eighth spatial corner.
    child_eighth: u16,
}

impl ChildCellLinks {
    /// Returns the child index stored in one corner slot when in range.
    pub(super) fn get(&self, slot: usize) -> Option<u16> {
        let value = match slot {
            0 => self.child_first,
            1 => self.child_second,
            2 => self.child_third,
            3 => self.child_fourth,
            4 => self.child_fifth,
            5 => self.child_sixth,
            6 => self.child_seventh,
            7 => self.child_eighth,
            _ => return None,
        };

        Some(value)
    }
}

/// Eight owned child rotation bytes addressed by spatial corner slot.
#[derive(Debug, Clone)]
pub(super) struct ChildRotations {
    /// Rotation byte stored for the first spatial corner.
    rotation_first: u8,

    /// Rotation byte stored for the second spatial corner.
    rotation_second: u8,

    /// Rotation byte stored for the third spatial corner.
    rotation_third: u8,

    /// Rotation byte stored for the fourth spatial corner.
    rotation_fourth: u8,

    /// Rotation byte stored for the fifth spatial corner.
    rotation_fifth: u8,

    /// Rotation byte stored for the sixth spatial corner.
    rotation_sixth: u8,

    /// Rotation byte stored for the seventh spatial corner.
    rotation_seventh: u8,

    /// Rotation byte stored for the eighth spatial corner.
    rotation_eighth: u8,
}

impl ChildRotations {
    /// Returns the rotation byte stored in one corner slot when in range.
    pub(super) fn get(&self, slot: usize) -> Option<u8> {
        let value = match slot {
            0 => self.rotation_first,
            1 => self.rotation_second,
            2 => self.rotation_third,
            3 => self.rotation_fourth,
            4 => self.rotation_fifth,
            5 => self.rotation_sixth,
            6 => self.rotation_seventh,
            7 => self.rotation_eighth,
            _ => return None,
        };

        Some(value)
    }
}

/// Owned control cell record used by spatial terrain collision traversal.
#[derive(Debug, Clone)]
pub(super) struct OwnedCell {
    /// Eight stored child cell indices.
    children: ChildCellLinks,

    /// Eight stored rotation bytes.
    rotations: ChildRotations,

    /// Active-child bit mask.
    pub(super) active_mask: u8,

    /// Paired geometry block byte offset.
    pub(super) geometry_offset: u32,
}

impl OwnedCell {
    /// Copies one parsed control cell into owned traversal storage.
    pub(super) fn from_control(cell: &igix_formats_terrain::TerrainCell<'_>) -> Self {
        let slot = |index: usize| cell.slot(index).unwrap_or_default();

        Self {
            children: ChildCellLinks {
                child_first: slot(0).child,
                child_second: slot(1).child,
                child_third: slot(2).child,
                child_fourth: slot(3).child,
                child_fifth: slot(4).child,
                child_sixth: slot(5).child,
                child_seventh: slot(6).child,
                child_eighth: slot(7).child,
            },
            rotations: ChildRotations {
                rotation_first: slot(0).rotation,
                rotation_second: slot(1).rotation,
                rotation_third: slot(2).rotation,
                rotation_fourth: slot(3).rotation,
                rotation_fifth: slot(4).rotation,
                rotation_sixth: slot(5).rotation,
                rotation_seventh: slot(6).rotation,
                rotation_eighth: slot(7).rotation,
            },
            active_mask: cell.active_mask(),
            geometry_offset: cell.geometry_offset(),
        }
    }

    /// Reports whether one child slot is active.
    pub(super) fn is_active(&self, slot: usize) -> bool {
        slot < 8 && self.active_mask & (1_u8 << slot) != 0
    }

    /// Returns the child cell index stored in one corner slot.
    pub(super) fn child_index(&self, slot: usize) -> Option<u16> {
        self.children.get(slot)
    }

    /// Returns the child rotation byte stored in one corner slot.
    pub(super) fn rotation(&self, slot: usize) -> Option<u8> {
        self.rotations.get(slot)
    }
}
