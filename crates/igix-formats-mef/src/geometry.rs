//! MESH and RD3D header parsing plus count and geometry-size validation.

use igix_core::read_u32_le;

use crate::error::{MefError, MefErrorKind};
use crate::mesh::{GeometryCounts, MeshHeader};
use crate::types::{MefChunk, MefFormat};

/// Minimum documented MESH header byte length.
const MESH_MIN_SIZE: usize = 0x9c;

/// Version float bit pattern `0.1f` observed in every MESH payload.
const MESH_VERSION_BITS: u32 = 0x3dcc_cccd;

/// Offset of the geometry format word inside MESH.
const MESH_FORMAT_OFFSET: usize = 0x20;

/// Offset of the triangle-count word inside MESH.
const MESH_TRIANGLE_COUNT_OFFSET: usize = 0x60;

/// Offset of the total vertex-count word inside MESH.
const MESH_VERTEX_COUNT_OFFSET: usize = 0x64;

/// Offset of the combined geometry byte-size word inside MESH.
const MESH_GEOMETRY_SIZE_OFFSET: usize = 0x68;

/// Fixed RD3D payload byte length for rigid format 0.
const RD_MODEL_COMPACT_SIZE: usize = 48;

/// Fixed RD3D payload byte length for formats 1 and 3.
const RD_MODEL_EXTENDED_SIZE: usize = 56;

/// Bounds-checked reader for little-endian RD3D count words.
struct GeometryReader<'a> {
    /// Borrowed RD3D payload bytes.
    payload: &'a [u8],

    /// Absolute input offset of the payload start.
    base: usize,
}

impl GeometryReader<'_> {
    /// Reads one count word or reports an RD3D header error at its location.
    fn word(&self, offset: usize) -> Result<u32, MefError> {
        read_u32_le(self.payload, offset)
            .ok_or_else(|| MefError::new(MefErrorKind::InvalidGeometryHeader, self.base + offset))
    }
}

impl<'a> MeshHeader<'a> {
    /// Parses MESH version, format and count fields from its borrowed payload.
    pub(crate) fn parse(chunk: &MefChunk<'a>) -> Result<Self, MefError> {
        let payload = chunk.payload();
        let base = chunk.payload_offset();

        if payload.len() < MESH_MIN_SIZE {
            return Err(MefError::new(MefErrorKind::InvalidMeshHeader, base));
        }

        let version_bits = read_u32_le(payload, 0)
            .ok_or_else(|| MefError::new(MefErrorKind::InvalidMeshHeader, base))?;

        if version_bits != MESH_VERSION_BITS {
            return Err(MefError::new(MefErrorKind::InvalidMeshHeader, base));
        }

        let format_code = mesh_word(payload, base, MESH_FORMAT_OFFSET)?;
        let format = MefFormat::from_code(format_code).ok_or_else(|| {
            MefError::new(MefErrorKind::UnsupportedFormat, base + MESH_FORMAT_OFFSET)
        })?;
        let triangle_count = mesh_word(payload, base, MESH_TRIANGLE_COUNT_OFFSET)?;
        let vertex_count = mesh_word(payload, base, MESH_VERTEX_COUNT_OFFSET)?;
        let geometry_size = mesh_word(payload, base, MESH_GEOMETRY_SIZE_OFFSET)?;

        Ok(Self::new(
            payload,
            f32::from_bits(version_bits),
            format,
            triangle_count,
            vertex_count,
            geometry_size,
        ))
    }
}

/// Reads one MESH count word with the header error category.
fn mesh_word(payload: &[u8], base: usize, offset: usize) -> Result<u32, MefError> {
    read_u32_le(payload, offset)
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidMeshHeader, base + offset))
}

impl<'a> GeometryCounts<'a> {
    /// Parses format-specific RD3D length and count words.
    pub(crate) fn parse(chunk: &MefChunk<'a>, format: MefFormat) -> Result<Self, MefError> {
        let payload = chunk.payload();
        let base = chunk.payload_offset();
        let expected_len = match format {
            MefFormat::FormatCompact => RD_MODEL_COMPACT_SIZE,
            MefFormat::FormatDefault | MefFormat::FormatExtended => RD_MODEL_EXTENDED_SIZE,
        };

        if payload.len() != expected_len {
            return Err(MefError::new(MefErrorKind::InvalidGeometryHeader, base));
        }

        let reader = GeometryReader { payload, base };

        if reader.word(0)? != 4 {
            return Err(MefError::new(MefErrorKind::InvalidGeometryHeader, base));
        }

        match format {
            MefFormat::FormatCompact => parse_rigid_counts(&reader, 4, 8, 12),
            MefFormat::FormatDefault => parse_format_one_counts(&reader),
            MefFormat::FormatExtended => parse_rigid_counts(&reader, 8, 12, 16),
        }
    }
}

/// Reads rigid RD3D counts from the given triangle, section and vertex offsets.
fn parse_rigid_counts<'a>(
    reader: &GeometryReader<'a>,
    triangle_offset: usize,
    section_offset: usize,
    vertex_offset: usize,
) -> Result<GeometryCounts<'a>, MefError> {
    let triangle_count = reader.word(triangle_offset)?;
    let section_count = reader.word(section_offset)?;
    let vertex_count = reader.word(vertex_offset)?;

    Ok(GeometryCounts::new(
        reader.payload,
        triangle_count,
        section_count,
        vertex_count,
        vertex_count,
        0,
    ))
}

/// Reads format-1 RD3D counts and validates base plus attachment arithmetic.
fn parse_format_one_counts<'a>(
    reader: &GeometryReader<'a>,
) -> Result<GeometryCounts<'a>, MefError> {
    let triangle_count = reader.word(4)?;
    let section_count = reader.word(8)?;
    let attachment_vertex_count = reader.word(12)?;
    let base_vertex_count = reader.word(16)?;
    let total_vertex_count = reader.word(20)?;

    if base_vertex_count
        .checked_add(attachment_vertex_count)
        .is_none_or(|sum| sum != total_vertex_count)
    {
        return Err(MefError::invalid_counts(reader.base + 20));
    }

    Ok(GeometryCounts::new(
        reader.payload,
        triangle_count,
        section_count,
        base_vertex_count,
        total_vertex_count,
        attachment_vertex_count,
    ))
}

impl MeshHeader<'_> {
    /// Checks MESH and RD3D triangle and vertex totals agree.
    pub(crate) fn validate_counts(
        &self,
        counts: &GeometryCounts<'_>,
        offset: usize,
    ) -> Result<(), MefError> {
        if self.triangle_count() != counts.triangle_count()
            || self.vertex_count() != counts.total_vertex_count()
        {
            return Err(MefError::invalid_counts(offset));
        }

        Ok(())
    }

    /// Verifies MESH geometry size equals VRTX plus REND plus RD3D payload bytes.
    pub(crate) fn validate_geometry_size(
        &self,
        vrtx: &MefChunk<'_>,
        rend: &MefChunk<'_>,
        rd3d: &MefChunk<'_>,
        offset: usize,
    ) -> Result<(), MefError> {
        let actual = vrtx
            .payload()
            .len()
            .checked_add(rend.payload().len())
            .and_then(|sum| sum.checked_add(rd3d.payload().len()))
            .ok_or_else(|| MefError::new(MefErrorKind::InvalidGeometrySize, offset))?;

        if actual != self.geometry_size() as usize {
            return Err(MefError::new(MefErrorKind::InvalidGeometrySize, offset));
        }

        Ok(())
    }
}
