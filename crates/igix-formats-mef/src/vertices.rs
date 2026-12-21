//! Fixed-stride VRTX vertex decoding for formats 0, 1 and 3.

use crate::error::{MefError, MefErrorKind};
use crate::mesh::GeometryCounts;
use crate::types::{
    MefChunk, MefFormat, TextureUv, Vertex, VertexExtra, VertexNormal, VertexPosition,
};

impl Vertex {
    /// Decodes every fixed-stride VRTX record for the model format.
    pub(crate) fn parse_all(
        chunk: &MefChunk<'_>,
        format: MefFormat,
        counts: &GeometryCounts<'_>,
    ) -> Result<Vec<Self>, MefError> {
        let payload = chunk.payload();
        let base = chunk.payload_offset();
        let stride = format.vertex_stride();
        let count = counts.total_vertex_count() as usize;
        let expected = count
            .checked_mul(stride)
            .ok_or_else(|| MefError::new(MefErrorKind::InvalidVertexBuffer, base))?;

        if payload.len() != expected {
            return Err(MefError::new(MefErrorKind::InvalidVertexBuffer, base));
        }

        let mut vertices = Vec::with_capacity(count);

        for record in payload.chunks_exact(stride) {
            vertices.push(parse_vertex(record, format));
        }

        Ok(vertices)
    }
}

/// Decodes one validated record using its format-specific trailing fields.
fn parse_vertex(record: &[u8], format: MefFormat) -> Vertex {
    let position = VertexPosition {
        x: float_at(record, 0),
        y: float_at(record, 4),
        z: float_at(record, 8),
    };
    let normal: VertexNormal = VertexPosition {
        x: float_at(record, 12),
        y: float_at(record, 16),
        z: float_at(record, 20),
    };
    let uv = TextureUv {
        u: float_at(record, 24),
        v: float_at(record, 28),
    };
    let extra = match format {
        MefFormat::FormatCompact => VertexExtra::None,
        MefFormat::FormatExtended => VertexExtra::SecondaryUv {
            u: float_at(record, 32),
            v: float_at(record, 36),
        },
        MefFormat::FormatDefault => VertexExtra::Skin {
            weight: float_at(record, 32),
            output_index: u16::from_le_bytes([record[36], record[37]]),
            bone_index: u16::from_le_bytes([record[38], record[39]]),
        },
    };

    Vertex {
        position,
        normal,
        uv,
        extra,
    }
}

/// Reads a little-endian `f32` from an already length-checked vertex record.
fn float_at(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}
