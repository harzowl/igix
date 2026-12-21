#![deny(unsafe_code)]

//! Terrain file formats for the `.ctr`, `.cmd`, `.bit`, `.hmp` and `.lmp` family.
//!
//! Control trees reference packed geometry blocks by byte offset; bitmap and
//! height grids share a 256-record table followed by sequential payloads; and
//! indexed lightmaps form a headerless sequence of square chunks. Parsers
//! borrow payload bytes from the caller, validate documented sizes, counts,
//! offsets and index ranges, and preserve opaque header and trailing bytes.

mod control;
mod error;
mod geometry;
mod grid;
mod lightmap;

pub use control::{TerrainCell, TerrainControlTree, TerrainSlot, TerrainSlots};
pub use error::{TerrainError, TerrainErrorKind};
pub use geometry::{
    TerrainGeometry, TerrainGeometryBlock, TerrainTriangle, TerrainTriangleIndices, TerrainVertex,
};
pub use grid::{BitmapGrid, GridData, GridEntry, HeightGrid};
pub use lightmap::{LightmapChunk, TerrainLightmaps};

#[cfg(test)]
mod tests;
