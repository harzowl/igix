//! Per-category weapon selection cursor state.

/// Per-category weapon selection cursors for the nine authored category slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct CategoryCursors {
    /// Next candidate cursor for the first authored weapon category.
    first: usize,

    /// Next candidate cursor for the second authored weapon category.
    second: usize,

    /// Next candidate cursor for the third authored weapon category.
    third: usize,

    /// Next candidate cursor for the fourth authored weapon category.
    fourth: usize,

    /// Next candidate cursor for the fifth authored weapon category.
    fifth: usize,

    /// Next candidate cursor for the sixth authored weapon category.
    sixth: usize,

    /// Next candidate cursor for the seventh authored weapon category.
    seventh: usize,

    /// Next candidate cursor for the eighth authored weapon category.
    eighth: usize,

    /// Next candidate cursor for the ninth authored weapon category.
    ninth: usize,
}

impl CategoryCursors {
    /// Returns the next candidate cursor for one category slot, or zero beyond the ninth.
    pub(super) fn cursor(&self, slot: usize) -> usize {
        match slot {
            0 => self.first,
            1 => self.second,
            2 => self.third,
            3 => self.fourth,
            4 => self.fifth,
            5 => self.sixth,
            6 => self.seventh,
            7 => self.eighth,
            8 => self.ninth,
            _ => 0,
        }
    }

    /// Updates the next candidate cursor for one category slot, ignoring slots beyond the ninth.
    pub(super) fn set_cursor(&mut self, slot: usize, value: usize) {
        match slot {
            0 => self.first = value,
            1 => self.second = value,
            2 => self.third = value,
            3 => self.fourth = value,
            4 => self.fifth = value,
            5 => self.sixth = value,
            6 => self.seventh = value,
            7 => self.eighth = value,
            8 => self.ninth = value,
            _ => {}
        }
    }
}
