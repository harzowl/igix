//! Optional MEF collision mesh chunks (`CMSH`, `CVTX`, `CFCE`, `CMAT`).

use igix_core::read_u32_le;

use crate::error::{MefError, MefErrorKind};
use crate::types::{MefChunk, MefChunkKind};

/// Fixed byte stride of one `CVTX` collision vertex record.
const COLLISION_VERTEX_STRIDE: usize = 0x10;

/// Fixed byte stride of one `CFCE` collision triangle record.
const COLLISION_TRIANGLE_STRIDE: usize = 0x08;

/// Fixed byte stride of one `CMAT` collision material record.
const COLLISION_MATERIAL_STRIDE: usize = 0x0c;

/// Maximum collision parts carried by one model.
const MAX_COLLISION_PARTS: usize = 2;

/// One model-local collision vertex in stored raw model units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MefCollisionVertex {
    /// Raw X coordinate from the `CVTX` record.
    pub x: f32,

    /// Raw Y coordinate from the `CVTX` record.
    pub y: f32,

    /// Raw Z coordinate from the `CVTX` record.
    pub z: f32,
}

/// One `CFCE` collision triangle with its `CMAT` material index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MefCollisionTriangle {
    /// First vertex index into the part's `CVTX` list.
    pub first: u16,

    /// Second vertex index into the part's `CVTX` list.
    pub second: u16,

    /// Third vertex index into the part's `CVTX` list.
    pub third: u16,

    /// Index into the part's `CMAT` material list.
    pub material: u16,
}

/// One `CMAT` collision material record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MefCollisionMaterial {
    /// Surface opacity value stored at `+0x00`.
    pub opacity: f32,

    /// Portal identifier at `+0x04`, or `0xffff` for a solid face.
    pub portal: u16,

    /// Diffuse value stored at `+0x06`.
    pub diffuse: i16,

    /// Material identifier stored at `+0x08`.
    pub material_id: i16,
}

/// One collision part assembled from a `CVTX`/`CFCE`/`CMAT` chain set.
#[derive(Debug, Clone, PartialEq)]
pub struct MefCollisionPart {
    /// Collision vertices in `CVTX` record order.
    pub vertices: Vec<MefCollisionVertex>,

    /// Collision triangles in `CFCE` record order.
    pub triangles: Vec<MefCollisionTriangle>,

    /// Collision material records in `CMAT` record order.
    pub materials: Vec<MefCollisionMaterial>,
}

/// Parses every non-empty collision part from one MEF chunk chain.
pub(crate) fn parse_collision_parts(
    chunks: &[MefChunk<'_>],
) -> Result<Vec<MefCollisionPart>, MefError> {
    let vertex_chunks = chunks_of(chunks, MefChunkKind::Cvtx);
    let triangle_chunks = chunks_of(chunks, MefChunkKind::Cfce);
    let material_chunks = chunks_of(chunks, MefChunkKind::Cmat);
    let count = part_count(&vertex_chunks, &triangle_chunks, &material_chunks)?;
    let mut parts = Vec::with_capacity(count);

    for index in 0..count {
        let part = part_at(&vertex_chunks, &triangle_chunks, &material_chunks, index)?;

        if !part.vertices.is_empty() || !part.triangles.is_empty() {
            parts.push(part);
        }
    }

    Ok(parts)
}

/// Collects chunks of one logical kind in chain order.
fn chunks_of<'a, 'b>(chunks: &'b [MefChunk<'a>], kind: MefChunkKind) -> Vec<&'b MefChunk<'a>> {
    chunks.iter().filter(|chunk| chunk.kind() == kind).collect()
}

/// Validates collision-part chunk counts fit the two-part model layout.
fn part_count(
    vertices: &[&MefChunk<'_>],
    triangles: &[&MefChunk<'_>],
    materials: &[&MefChunk<'_>],
) -> Result<usize, MefError> {
    let count = vertices.len().max(triangles.len()).max(materials.len());

    if count > MAX_COLLISION_PARTS {
        return Err(MefError::at_start(MefErrorKind::InvalidCollision));
    }

    Ok(count)
}

/// Parses one indexed collision part, treating absent chunks as empty.
fn part_at(
    vertices: &[&MefChunk<'_>],
    triangles: &[&MefChunk<'_>],
    materials: &[&MefChunk<'_>],
    index: usize,
) -> Result<MefCollisionPart, MefError> {
    let parts = [
        vertices.get(index).copied(),
        triangles.get(index).copied(),
        materials.get(index).copied(),
    ];

    let part = MefCollisionPart {
        vertices: parse_vertices(optional_payload(parts[0])?)?,
        triangles: parse_triangles(optional_payload(parts[1])?)?,
        materials: parse_materials(optional_payload(parts[2])?)?,
    };

    validate_part(&part)?;

    Ok(part)
}

/// Returns one chunk payload or empty bytes when the part slot is absent.
fn optional_payload<'a>(chunk: Option<&MefChunk<'a>>) -> Result<&'a [u8], MefError> {
    Ok(chunk.map_or(&[], MefChunk::payload))
}

/// Parses `CVTX` 16-byte collision vertices.
fn parse_vertices(payload: &[u8]) -> Result<Vec<MefCollisionVertex>, MefError> {
    if !payload.len().is_multiple_of(COLLISION_VERTEX_STRIDE) {
        return Err(MefError::at_start(MefErrorKind::InvalidCollision));
    }

    let (records, _) = payload.as_chunks::<COLLISION_VERTEX_STRIDE>();
    let mut vertices = Vec::with_capacity(records.len());

    for record in records {
        vertices.push(MefCollisionVertex {
            x: read_f32(record, 0)?,
            y: read_f32(record, 4)?,
            z: read_f32(record, 8)?,
        });
    }

    Ok(vertices)
}

/// Parses `CFCE` 8-byte collision triangles.
fn parse_triangles(payload: &[u8]) -> Result<Vec<MefCollisionTriangle>, MefError> {
    if !payload.len().is_multiple_of(COLLISION_TRIANGLE_STRIDE) {
        return Err(MefError::at_start(MefErrorKind::InvalidCollision));
    }

    let (records, _) = payload.as_chunks::<COLLISION_TRIANGLE_STRIDE>();
    let mut triangles = Vec::with_capacity(records.len());

    for record in records {
        triangles.push(MefCollisionTriangle {
            first: read_u16(record, 0)?,
            second: read_u16(record, 2)?,
            third: read_u16(record, 4)?,
            material: read_u16(record, 6)?,
        });
    }

    Ok(triangles)
}

/// Parses `CMAT` 12-byte collision material records.
fn parse_materials(payload: &[u8]) -> Result<Vec<MefCollisionMaterial>, MefError> {
    if !payload.len().is_multiple_of(COLLISION_MATERIAL_STRIDE) {
        return Err(MefError::at_start(MefErrorKind::InvalidCollision));
    }

    let (records, _) = payload.as_chunks::<COLLISION_MATERIAL_STRIDE>();
    let mut materials = Vec::with_capacity(records.len());

    for record in records {
        let opacity = read_f32(record, 0)?;

        materials.push(MefCollisionMaterial {
            opacity,
            portal: read_u16(record, 4)?,
            diffuse: read_i16(record, 6)?,
            material_id: read_i16(record, 8)?,
        });
    }

    Ok(materials)
}

/// Validates vertex and material references inside one collision part.
fn validate_part(part: &MefCollisionPart) -> Result<(), MefError> {
    for triangle in &part.triangles {
        let indices = [triangle.first, triangle.second, triangle.third];

        if indices
            .iter()
            .any(|index| usize::from(*index) >= part.vertices.len())
            || usize::from(triangle.material) >= part.materials.len()
        {
            return Err(MefError::at_start(MefErrorKind::InvalidCollision));
        }
    }

    Ok(())
}

/// Reads one little-endian `u16` at an offset known to fit the record.
fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, MefError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidCollision, offset))?;

    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

/// Reads one little-endian `i16` at an offset known to fit the record.
fn read_i16(bytes: &[u8], offset: usize) -> Result<i16, MefError> {
    Ok(read_u16(bytes, offset)? as i16)
}

/// Reads one little-endian `f32` from four bytes.
fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, MefError> {
    let bits = read_u32_le(bytes, offset)
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidCollision, offset))?;

    Ok(f32::from_bits(bits))
}
