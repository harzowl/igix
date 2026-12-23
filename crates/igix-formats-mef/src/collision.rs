//! Optional MEF collision mesh chunks (`CMSH`, `CVTX`, `CFCE`, `CMAT`).

use igix_core::read_u32_le;

use crate::error::MefError;
use crate::types::{MefChunk, MefChunkKind};

/// Fixed byte stride of one `CVTX` collision vertex record.
const COLLISION_VERTEX_STRIDE: usize = 0x10;

/// Fixed byte stride of one `CFCE` collision triangle record.
const COLLISION_TRIANGLE_STRIDE: usize = 0x08;

/// Fixed byte stride of one `CMAT` collision material record.
const COLLISION_MATERIAL_STRIDE: usize = 0x0c;

/// Maximum collision parts carried by one model.
const MAX_COLLISION_PARTS: usize = 2;

/// Byte size of one `HSMC` collision mesh-level header.
const COLLISION_LEVEL_HEADER_SIZE: usize = 32;

/// Byte size of the complete two-level `HSMC` header.
const COLLISION_HEADER_SIZE: usize = COLLISION_LEVEL_HEADER_SIZE * MAX_COLLISION_PARTS;

/// Collision mesh level selecting which recovered world trace owns a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MefCollisionLayer {
    /// Level zero: default world traces, visibility, bullets and material probes.
    DefaultWorld,

    /// Level one: recovered human movement and ground trace.
    Player,
}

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
    /// Recovered collision mesh level this part belongs to.
    pub layer: MefCollisionLayer,

    /// Collision vertices in `CVTX` record order.
    pub vertices: Vec<MefCollisionVertex>,

    /// Collision triangles in `CFCE` record order.
    pub triangles: Vec<MefCollisionTriangle>,

    /// Collision material records in `CMAT` record order.
    pub materials: Vec<MefCollisionMaterial>,
}

impl MefCollisionPart {
    /// Parses every non-empty collision part from one MEF chunk chain.
    pub(crate) fn parse_all(chunks: &[MefChunk<'_>]) -> Result<Vec<Self>, MefError> {
        let vertex_chunks = chunks_of(chunks, MefChunkKind::Cvtx);
        let triangle_chunks = chunks_of(chunks, MefChunkKind::Cfce);
        let material_chunks = chunks_of(chunks, MefChunkKind::Cmat);
        let count = part_count(&vertex_chunks, &triangle_chunks, &material_chunks)?;

        if let Some(header_chunk) = chunks
            .iter()
            .find(|chunk| chunk.kind() == MefChunkKind::Cmsh)
        {
            return parse_levels(
                header_chunk.payload(),
                count,
                &vertex_chunks,
                &triangle_chunks,
                &material_chunks,
            );
        }

        let mut parts = Vec::with_capacity(count);

        for index in 0..count {
            let layer = if index == 0 {
                MefCollisionLayer::DefaultWorld
            } else {
                MefCollisionLayer::Player
            };
            let part = part_at(
                layer,
                &vertex_chunks,
                &triangle_chunks,
                &material_chunks,
                index,
            )?;

            if !part.vertices.is_empty() || !part.triangles.is_empty() {
                parts.push(part);
            }
        }

        Ok(parts)
    }
}

/// Reads both collision-level headers and parses each non-empty level.
fn parse_levels(
    header_payload: &[u8],
    count: usize,
    vertex_chunks: &[&MefChunk<'_>],
    triangle_chunks: &[&MefChunk<'_>],
    material_chunks: &[&MefChunk<'_>],
) -> Result<Vec<MefCollisionPart>, MefError> {
    let levels = parse_level_headers(header_payload)?;
    let mut present = Vec::with_capacity(MAX_COLLISION_PARTS);

    if levels.default_level.is_present() {
        present.push((MefCollisionLayer::DefaultWorld, 0));
    }

    if levels.player_level.is_present() {
        present.push((MefCollisionLayer::Player, 1));
    }

    let compressed = count == present.len();
    let mut parts = Vec::with_capacity(present.len());

    for (position, (layer, level_index)) in present.into_iter().enumerate() {
        let chunk_index = if compressed { position } else { level_index };
        let part = part_at(
            layer,
            vertex_chunks,
            triangle_chunks,
            material_chunks,
            chunk_index,
        )?;

        if !part.vertices.is_empty() || !part.triangles.is_empty() {
            parts.push(part);
        }
    }

    Ok(parts)
}

/// Counts declared in one 32-byte `HSMC` collision-level header.
#[derive(Debug, Clone, Copy)]
struct CollisionLevelHeader {
    /// Declared collision face count.
    face_count: u32,

    /// Declared collision vertex count.
    vertex_count: u32,
}

impl CollisionLevelHeader {
    /// Reports whether this collision level carries geometry.
    fn is_present(self) -> bool {
        self.face_count != 0 || self.vertex_count != 0
    }
}

/// Both declared collision-level headers from one `HSMC` payload.
#[derive(Debug, Clone, Copy)]
struct CollisionLevelHeaders {
    /// Default world collision level header.
    default_level: CollisionLevelHeader,

    /// Human movement collision level header.
    player_level: CollisionLevelHeader,
}

/// Parses the two 32-byte collision-level headers.
fn parse_level_headers(payload: &[u8]) -> Result<CollisionLevelHeaders, MefError> {
    if payload.len() < COLLISION_HEADER_SIZE {
        return Err(MefError::invalid_collision(0));
    }

    let read_header = |offset: usize| -> Result<CollisionLevelHeader, MefError> {
        let face_count = read_u32(payload, offset)?;
        let vertex_count = read_u32(payload, offset + 4)?;

        Ok(CollisionLevelHeader {
            face_count,
            vertex_count,
        })
    };

    Ok(CollisionLevelHeaders {
        default_level: read_header(0)?,
        player_level: read_header(COLLISION_LEVEL_HEADER_SIZE)?,
    })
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
        return Err(MefError::invalid_collision(0));
    }

    Ok(count)
}

/// Parses one indexed collision part, treating absent chunks as empty.
fn part_at(
    layer: MefCollisionLayer,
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
        layer,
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
        return Err(MefError::invalid_collision(0));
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
        return Err(MefError::invalid_collision(0));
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
        return Err(MefError::invalid_collision(0));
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
            return Err(MefError::invalid_collision(0));
        }
    }

    Ok(())
}

/// Reads one little-endian `u32` at an offset known to fit the record.
fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, MefError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| MefError::invalid_collision(offset))?;

    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads one little-endian `u16` at an offset known to fit the record.
fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, MefError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| MefError::invalid_collision(offset))?;

    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

/// Reads one little-endian `i16` at an offset known to fit the record.
fn read_i16(bytes: &[u8], offset: usize) -> Result<i16, MefError> {
    Ok(read_u16(bytes, offset)? as i16)
}

/// Reads one little-endian `f32` from four bytes.
fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, MefError> {
    let bits = read_u32_le(bytes, offset).ok_or_else(|| MefError::invalid_collision(offset))?;

    Ok(f32::from_bits(bits))
}
