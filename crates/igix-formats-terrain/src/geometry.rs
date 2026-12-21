//! Packed `.cmd` terrain geometry block, triangle and vertex parsing.

use crate::error::{TerrainError, TerrainErrorKind};

/// Smallest geometry block header: triangle count, vertex offset and two group counts.
const BLOCK_HEADER_SIZE: usize = 8;

/// Three vertex index bytes stored in the low bytes of one packed triangle word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainTriangleIndices {
    /// Vertex index stored in triangle word byte 0.
    pub first: u8,

    /// Vertex index stored in triangle word byte 1.
    pub second: u8,

    /// Vertex index stored in triangle word byte 2.
    pub third: u8,
}

/// One packed triangle word preserving its undocumented high byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainTriangle {
    /// Original little-endian triangle word.
    raw_word: u32,
}

impl TerrainTriangle {
    /// Creates a triangle view over one validated raw word.
    fn new(raw_word: u32) -> Self {
        Self { raw_word }
    }

    /// Returns the three vertex index bytes stored in word bytes 0..2.
    #[must_use]
    pub fn indices(&self) -> TerrainTriangleIndices {
        let bytes = self.raw_word.to_le_bytes();

        TerrainTriangleIndices {
            first: bytes[0],
            second: bytes[1],
            third: bytes[2],
        }
    }

    /// Returns the high byte stored in word byte 3, whose meaning is undecoded.
    #[must_use]
    pub fn high_byte(&self) -> u8 {
        self.raw_word.to_le_bytes()[3]
    }

    /// Returns the original four-byte triangle word.
    #[must_use]
    pub fn raw_word(&self) -> u32 {
        self.raw_word
    }
}

/// One packed terrain vertex with decoded coordinates and selector fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainVertex {
    /// Original little-endian packed vertex word.
    pub raw_word: u32,

    /// Six-bit X value minus 24, in packed cell units.
    pub x: i8,

    /// Six-bit Y value minus 24, in packed cell units.
    pub y: i8,

    /// Six-bit Z value minus 24, in packed cell units.
    pub z: i8,

    /// Two selector bits at word bits 6..7 for material projections.
    pub uv_selector_a: u8,

    /// Two selector bits at word bits 8..9 for material projections.
    pub uv_selector_b: u8,

    /// Group-B reference index into group-A vertices, or `None` for group-A.
    pub reference: Option<u8>,
}

/// One variable-length `.cmd` geometry block borrowing its original bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainGeometryBlock<'a> {
    /// Absolute byte offset of this block from the `.cmd` start.
    offset: usize,

    /// Original block payload bytes including header, triangles and vertices.
    raw: &'a [u8],

    /// Number of group-A vertices stored first in the vertex array.
    group_a_count: usize,

    /// Number of group-B vertices following group A.
    group_b_count: usize,

    /// Parsed triangle words in file order.
    triangles: Vec<TerrainTriangle>,

    /// Parsed packed vertices in file order, group A then group B.
    vertices: Vec<TerrainVertex>,
}

impl<'a> TerrainGeometryBlock<'a> {
    /// Returns the block byte offset from the `.cmd` file start.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Returns the original bytes of this block unchanged.
    #[must_use]
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// Returns the group-A vertex count stored in the header.
    #[must_use]
    pub fn group_a_count(&self) -> usize {
        self.group_a_count
    }

    /// Returns the group-B vertex count stored in the header.
    #[must_use]
    pub fn group_b_count(&self) -> usize {
        self.group_b_count
    }

    /// Returns all packed vertices, group A first and group B second.
    #[must_use]
    pub fn vertices(&self) -> &[TerrainVertex] {
        &self.vertices
    }

    /// Returns the group-B vertex slice with reference indices into group A.
    #[must_use]
    pub fn group_b_vertices(&self) -> &[TerrainVertex] {
        &self.vertices[self.group_a_count..]
    }

    /// Returns all decoded triangle words in file order.
    #[must_use]
    pub fn triangles(&self) -> &[TerrainTriangle] {
        &self.triangles
    }
}

/// Parsed `.cmd` file holding all sequential variable-length geometry blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainGeometry<'a> {
    /// Complete original `.cmd` input bytes.
    bytes: &'a [u8],

    /// Blocks in file order, sorted by ascending byte offset.
    blocks: Vec<TerrainGeometryBlock<'a>>,
}

impl<'a> TerrainGeometry<'a> {
    /// Parses every block sequentially and validates all triangle and reference ranges.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TerrainError> {
        let mut blocks = Vec::new();
        let mut position = 0_usize;

        while position < bytes.len() {
            let remaining = bytes.len() - position;

            if remaining < BLOCK_HEADER_SIZE {
                return Err(TerrainError::new(
                    TerrainErrorKind::InvalidGeometryHeader,
                    position,
                ));
            }

            let block = parse_block(bytes, position)?;
            let next = position + block.raw().len();

            blocks.push(block);
            position = next;
        }

        Ok(Self { bytes, blocks })
    }

    /// Returns the complete original `.cmd` input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns all parsed blocks in file order.
    #[must_use]
    pub fn blocks(&self) -> &[TerrainGeometryBlock<'a>] {
        &self.blocks
    }

    /// Finds the block starting at an exact byte offset referenced by `.ctr`.
    #[must_use]
    pub fn block_at(&self, offset: usize) -> Option<&TerrainGeometryBlock<'a>> {
        let index = self
            .blocks
            .binary_search_by_key(&offset, TerrainGeometryBlock::offset)
            .ok()?;

        self.blocks.get(index)
    }
}

/// Decoded counts from one eight-byte geometry block header.
struct BlockHeader {
    /// Triangle word count read from the signed header field at `+0x00`; each word is four bytes.
    triangle_count: usize,

    /// Vertex-array byte offset from the block start plus eight, read at `+0x02`.
    vertex_offset: usize,

    /// Group-A vertex tally read from the signed header field at `+0x04`.
    group_a_count: usize,

    /// Group-B vertex tally read from the signed header field at `+0x06`.
    group_b_count: usize,
}

/// Parses one geometry block and validates its bounds and indices.
fn parse_block<'a>(
    bytes: &'a [u8],
    offset: usize,
) -> Result<TerrainGeometryBlock<'a>, TerrainError> {
    let header = parse_block_header(bytes, offset)?;
    let vertex_count = header
        .group_a_count
        .checked_add(header.group_b_count)
        .ok_or_else(|| TerrainError::new(TerrainErrorKind::InvalidGeometryHeader, offset + 4))?;
    let block_len = BLOCK_HEADER_SIZE
        .checked_add(header.vertex_offset)
        .and_then(|value| value.checked_add(vertex_count * 4))
        .filter(|len| offset + *len <= bytes.len())
        .ok_or_else(|| TerrainError::new(TerrainErrorKind::InvalidGeometryBounds, offset))?;
    let raw = &bytes[offset..offset + block_len];
    let triangle_offset = BLOCK_HEADER_SIZE;
    let vertex_start = triangle_offset + header.vertex_offset;
    let triangles = decode_triangles(
        raw,
        offset,
        triangle_offset,
        header.triangle_count,
        vertex_count,
    )?;
    let vertices = decode_vertices(
        raw,
        offset,
        vertex_start,
        header.group_a_count,
        header.group_b_count,
    )?;

    Ok(TerrainGeometryBlock {
        offset,
        raw,
        group_a_count: header.group_a_count,
        group_b_count: header.group_b_count,
        triangles,
        vertices,
    })
}

/// Reads and validates one geometry block's signed header counts.
fn parse_block_header(bytes: &[u8], offset: usize) -> Result<BlockHeader, TerrainError> {
    let header = &bytes[offset..offset + BLOCK_HEADER_SIZE];
    let triangle_count = signed_header_field(header, 0, offset, 0)?;
    let vertex_offset = signed_header_field(header, 2, offset, 2)?;
    let group_a_count = signed_header_field(header, 4, offset, 4)?;
    let group_b_count = signed_header_field(header, 6, offset, 6)?;

    if vertex_offset != triangle_count * 4 {
        return Err(TerrainError::new(
            TerrainErrorKind::InvalidGeometryHeader,
            offset + 2,
        ));
    }

    Ok(BlockHeader {
        triangle_count,
        vertex_offset,
        group_a_count,
        group_b_count,
    })
}

/// Decodes triangle words and validates all three vertex indices per triangle.
fn decode_triangles(
    raw: &[u8],
    block_offset: usize,
    triangle_offset: usize,
    triangle_count: usize,
    vertex_count: usize,
) -> Result<Vec<TerrainTriangle>, TerrainError> {
    let triangle_bytes = &raw[triangle_offset..triangle_offset + triangle_count * 4];
    let mut triangles = Vec::with_capacity(triangle_count);

    for (index, chunk) in triangle_bytes.as_chunks::<4>().0.iter().enumerate() {
        let raw_word = u32::from_le_bytes(*chunk);

        for (component, byte) in chunk.iter().enumerate().take(3) {
            if usize::from(*byte) >= vertex_count {
                return Err(TerrainError::new(
                    TerrainErrorKind::InvalidTriangleIndex,
                    block_offset + triangle_offset + index * 4 + component,
                ));
            }
        }

        triangles.push(TerrainTriangle::new(raw_word));
    }

    Ok(triangles)
}

/// Decodes packed vertices and validates group-B references into group A.
fn decode_vertices(
    raw: &[u8],
    block_offset: usize,
    vertex_start: usize,
    group_a_count: usize,
    group_b_count: usize,
) -> Result<Vec<TerrainVertex>, TerrainError> {
    let vertex_bytes = &raw[vertex_start..];
    let vertex_count = group_a_count + group_b_count;
    let mut vertices = Vec::with_capacity(vertex_count);

    for (index, chunk) in vertex_bytes.as_chunks::<4>().0.iter().enumerate() {
        let raw_word = u32::from_le_bytes(*chunk);
        vertices.push(decode_vertex(
            raw_word,
            index,
            group_a_count,
            block_offset + vertex_start + index * 4,
        )?);
    }

    Ok(vertices)
}

/// Decodes one packed vertex word and validates any group-B reference index.
fn decode_vertex(
    raw_word: u32,
    index: usize,
    group_a_count: usize,
    absolute_offset: usize,
) -> Result<TerrainVertex, TerrainError> {
    let reference = if index < group_a_count {
        None
    } else {
        let reference = (raw_word & 0x3f) as u8;

        if usize::from(reference) >= group_a_count {
            return Err(TerrainError::new(
                TerrainErrorKind::InvalidVertexReference,
                absolute_offset,
            ));
        }

        Some(reference)
    };

    Ok(TerrainVertex {
        raw_word,
        x: (((raw_word >> 26) & 0x3f) as i16 - 24) as i8,
        y: (((raw_word >> 20) & 0x3f) as i16 - 24) as i8,
        z: (((raw_word >> 14) & 0x3f) as i16 - 24) as i8,
        uv_selector_a: ((raw_word >> 6) & 0x3) as u8,
        uv_selector_b: ((raw_word >> 8) & 0x3) as u8,
        reference,
    })
}

/// Reads one nonnegative signed `i16` block header field.
fn signed_header_field(
    header: &[u8],
    start: usize,
    block_offset: usize,
    field_offset: usize,
) -> Result<usize, TerrainError> {
    let value = i16::from_le_bytes([header[start], header[start + 1]]);

    if value < 0 {
        return Err(TerrainError::new(
            TerrainErrorKind::InvalidGeometryHeader,
            block_offset + field_offset,
        ));
    }

    Ok(value as usize)
}
