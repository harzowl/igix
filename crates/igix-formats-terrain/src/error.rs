//! Structured failure kinds for terrain file decoding.

use std::fmt;

/// Category of terrain container validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainErrorKind {
    /// Input is shorter than the minimum header or cell table size.
    TooShort,

    /// The control-tree byte length is not a whole number of 32-byte cells.
    InvalidControlSize,

    /// An active control cell names a child outside the cell table.
    InvalidCellIndex,

    /// An active control cell stores a rotation byte above seven.
    InvalidRotation,

    /// A geometry block header is truncated, negative or has an unexpected vertex offset.
    InvalidGeometryHeader,

    /// A geometry block extends beyond the `.cmd` input.
    InvalidGeometryBounds,

    /// A triangle word references a vertex outside its block.
    InvalidTriangleIndex,

    /// A group-B vertex references a group-A index outside the block.
    InvalidVertexReference,

    /// A bitmap or heightmap file is shorter than its 256-record table.
    InvalidGridHeader,

    /// A grid record count is not zero or one of 32, 64, 128 or 256.
    InvalidGridCount,

    /// Grid payload bytes extend beyond the available input.
    InvalidGridPayload,

    /// A lightmap chunk lacks a complete dimension word.
    InvalidLightmapHeader,

    /// A lightmap chunk declares a zero dimension.
    InvalidLightmapDimension,

    /// Lightmap texel bytes extend beyond the available input.
    InvalidLightmapBounds,

    /// A control cell geometry offset does not point at a parsed block start.
    MissingGeometryBlock,
}

impl fmt::Display for TerrainErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::TooShort => "terrain input too short",
            Self::InvalidControlSize => "control tree length is not a cell multiple",
            Self::InvalidCellIndex => "active child index outside control cells",
            Self::InvalidRotation => "active cell rotation above seven",
            Self::InvalidGeometryHeader => "malformed terrain geometry block header",
            Self::InvalidGeometryBounds => "terrain geometry block overruns input",
            Self::InvalidTriangleIndex => "triangle index outside vertex block",
            Self::InvalidVertexReference => "group-B reference outside group-A vertices",
            Self::InvalidGridHeader => "bitmap or heightmap header table truncated",
            Self::InvalidGridCount => "unsupported grid record count",
            Self::InvalidGridPayload => "grid payload overruns input",
            Self::InvalidLightmapHeader => "lightmap chunk header truncated",
            Self::InvalidLightmapDimension => "lightmap chunk dimension is zero",
            Self::InvalidLightmapBounds => "lightmap texel data overruns input",
            Self::MissingGeometryBlock => "control cell offset is not a geometry block start",
        };

        formatter.write_str(message)
    }
}

/// Terrain parse failure with a category and absolute input offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainError {
    /// Validation rule that rejected the input.
    kind: TerrainErrorKind,

    /// Zero-based byte offset in the decoded terrain file.
    offset: usize,
}

impl TerrainError {
    /// Creates an error for one rejection kind at a file offset.
    pub(crate) fn new(kind: TerrainErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Returns which terrain rule rejected the input.
    #[must_use]
    pub fn kind(&self) -> TerrainErrorKind {
        self.kind
    }

    /// Returns the failing byte offset within the decoded file.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for TerrainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "terrain {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for TerrainError {}
