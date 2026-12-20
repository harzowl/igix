//! MEF model assembly from validated inner-ILFF geometry chunks.

use igix_formats_ilff::IlffContainer;

use crate::attachments::{MefAttachment, parse_attachments};
use crate::collision::{MefCollisionPart, parse_collision_parts};
use crate::error::{MefError, MefErrorKind};
use crate::geometry::{
    parse_geometry_counts, parse_mesh_header, validate_counts, validate_geometry_size,
};
use crate::mesh::{GeometryCounts, MeshHeader, RenderSection};
use crate::sections::parse_sections;
use crate::types::{MefChunk, MefChunkKind, Vertex};
use crate::vertices::parse_vertices;

/// Offset of the combined geometry byte-size word inside MESH.
const MESH_GEOMETRY_SIZE_OFFSET: usize = 0x68;

/// Parsed MEF model with validated geometry and lossless opaque fields.
#[derive(Debug, Clone, PartialEq)]
pub struct MefModel<'a> {
    /// Complete inner-container input bytes.
    bytes: &'a [u8],

    /// Form bytes exactly as stored, typically `OCEM`.
    stored_form_bytes: [u8; 4],

    /// Form bytes after reversing storage order, typically `MECO`.
    logical_form_bytes: [u8; 4],

    /// All inner chunks with raw and reversed tags preserved.
    chunks: Vec<MefChunk<'a>>,

    /// Validated MESH header fields and original payload.
    mesh: MeshHeader<'a>,

    /// Normalized RD3D counts and original payload.
    geometry_counts: GeometryCounts<'a>,

    /// Decoded VRTX records in file order.
    vertices: Vec<Vertex>,

    /// Decoded REND sections with rebased indices.
    sections: Vec<RenderSection<'a>>,

    /// Decoded `ATTA` attachment entries in file order.
    attachments: Vec<MefAttachment>,

    /// Decoded non-empty collision parts from optional collision chunks.
    collision_parts: Vec<MefCollisionPart>,
}

impl<'a> MefModel<'a> {
    /// Parses a MEF inner ILFF model and validates all geometry counts and ranges.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, MefError> {
        let container = IlffContainer::parse(bytes).map_err(MefError::from_container)?;
        let stored_form_bytes = *container.form_bytes();
        let mut logical_form_bytes = stored_form_bytes;

        logical_form_bytes.reverse();

        let chunks = collect_chunks(&container);
        let mesh_chunk = required_chunk(&chunks, MefChunkKind::Mesh)?;
        let rd3d_chunk = required_chunk(&chunks, MefChunkKind::Rd3d)?;
        let vrtx_chunk = required_chunk(&chunks, MefChunkKind::Vrtx)?;
        let rend_chunk = required_chunk(&chunks, MefChunkKind::Rend)?;
        let mesh = parse_mesh_header(&mesh_chunk)?;
        let format = mesh.format();
        let geometry_counts = parse_geometry_counts(&rd3d_chunk, format)?;

        validate_counts(&mesh, &geometry_counts, rd3d_chunk.payload_offset())?;
        validate_geometry_size(
            &mesh,
            &vrtx_chunk,
            &rend_chunk,
            &rd3d_chunk,
            mesh_chunk.payload_offset() + MESH_GEOMETRY_SIZE_OFFSET,
        )?;

        let vertices = parse_vertices(&vrtx_chunk, format, &geometry_counts)?;
        let sections = parse_sections(&rend_chunk, format, &geometry_counts)?;
        let attachments = parse_attachments(find_chunk(&chunks, MefChunkKind::Atta))?;
        let collision_parts = parse_collision_parts(&chunks)?;

        Ok(Self {
            bytes,
            stored_form_bytes,
            logical_form_bytes,
            chunks,
            mesh,
            geometry_counts,
            vertices,
            sections,
            attachments,
            collision_parts,
        })
    }

    /// Returns the complete model payload supplied to the parser.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the four form bytes exactly as stored in the root header.
    #[must_use]
    pub fn stored_form_bytes(&self) -> &[u8; 4] {
        &self.stored_form_bytes
    }

    /// Returns the form bytes after reversing storage order.
    #[must_use]
    pub fn logical_form_bytes(&self) -> &[u8; 4] {
        &self.logical_form_bytes
    }

    /// Returns every inner chunk in ILFF chain order, including unknowns.
    #[must_use]
    pub fn chunks(&self) -> &[MefChunk<'a>] {
        &self.chunks
    }

    /// Finds the first chunk of a recognized logical kind.
    #[must_use]
    pub fn chunk(&self, kind: MefChunkKind) -> Option<&MefChunk<'a>> {
        self.chunks.iter().find(|chunk| chunk.kind() == kind)
    }

    /// Returns decoded MESH header fields.
    #[must_use]
    pub fn mesh(&self) -> &MeshHeader<'a> {
        &self.mesh
    }

    /// Returns normalized RD3D count fields.
    #[must_use]
    pub fn geometry_counts(&self) -> &GeometryCounts<'a> {
        &self.geometry_counts
    }

    /// Returns all decoded VRTX records in file order.
    #[must_use]
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// Returns all decoded REND sections with rebased triangle indices.
    #[must_use]
    pub fn sections(&self) -> &[RenderSection<'a>] {
        &self.sections
    }

    /// Returns all decoded `ATTA` attachment entries in file order.
    #[must_use]
    pub fn attachments(&self) -> &[MefAttachment] {
        &self.attachments
    }

    /// Returns decoded non-empty collision parts in chunk order.
    #[must_use]
    pub fn collision_parts(&self) -> &[MefCollisionPart] {
        &self.collision_parts
    }
}

/// Finds the first optional chunk of one logical kind.
fn find_chunk<'a, 'b>(chunks: &'b [MefChunk<'a>], kind: MefChunkKind) -> Option<&'b MefChunk<'a>> {
    chunks.iter().find(|chunk| chunk.kind() == kind)
}

/// Converts shared ILFF chunks into MEF views with reversed logical tags.
fn collect_chunks<'a>(container: &IlffContainer<'a>) -> Vec<MefChunk<'a>> {
    let mut chunks = Vec::with_capacity(container.chunks().len());

    for chunk in container.chunks() {
        let tag = chunk.tag();
        let raw = tag.as_bytes();
        let stored = [raw[0], raw[1], raw[2], raw[3]];
        let mut logical = stored;

        logical.reverse();

        let kind = MefChunkKind::from_logical(&logical);

        chunks.push(MefChunk::new(
            kind,
            stored,
            logical,
            chunk.header_offset(),
            chunk.payload_offset(),
            chunk.payload(),
        ));
    }

    chunks
}

/// Requires exactly one chunk of a logical kind.
fn required_chunk<'a>(
    chunks: &[MefChunk<'a>],
    kind: MefChunkKind,
) -> Result<MefChunk<'a>, MefError> {
    let mut found = None;

    for chunk in chunks {
        if chunk.kind() == kind {
            if found.is_some() {
                return Err(MefError::new(
                    MefErrorKind::DuplicateChunk,
                    chunk.header_offset(),
                ));
            }

            found = Some(*chunk);
        }
    }

    found.ok_or_else(|| MefError::at_start(MefErrorKind::MissingChunk))
}
