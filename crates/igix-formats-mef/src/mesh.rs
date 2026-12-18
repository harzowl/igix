//! Parsed MESH, RD3D and REND headers with borrowed opaque bytes.

use crate::types::MefFormat;

/// Validated MESH header fields used by indexed rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshHeader<'a> {
    /// complete MESH payload including opaque header fields.
    raw: &'a [u8],

    /// Version float stored at MESH offset `+0x00`.
    version: f32,

    /// Decoded geometry layout from MESH offset `+0x20`.
    format: MefFormat,

    /// Triangle count declared at MESH offset `+0x60`.
    triangle_count: u32,

    /// Total VRTX record count declared at MESH offset `+0x64`.
    vertex_count: u32,

    /// Sum of VRTX, REND and RD3D payload bytes declared at `+0x68`.
    geometry_size: u32,
}

impl<'a> MeshHeader<'a> {
    /// Builds a validated header view over its original payload.
    pub(crate) fn new(
        raw: &'a [u8],
        version: f32,
        format: MefFormat,
        triangle_count: u32,
        vertex_count: u32,
        geometry_size: u32,
    ) -> Self {
        Self {
            raw,
            version,
            format,
            triangle_count,
            vertex_count,
            geometry_size,
        }
    }

    /// Returns the full original MESH payload so opaque fields stay available.
    #[must_use]
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// Returns the stored version float, validated as `0.1`.
    #[must_use]
    pub fn version(&self) -> f32 {
        self.version
    }

    /// Returns the decoded vertex and section layout.
    #[must_use]
    pub fn format(&self) -> MefFormat {
        self.format
    }

    /// Returns the total triangle count across REND sections.
    #[must_use]
    pub fn triangle_count(&self) -> u32 {
        self.triangle_count
    }

    /// Returns the total VRTX record count including format-1 attachments.
    #[must_use]
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count
    }

    /// Returns the declared combined VRTX, REND and RD3D payload byte size.
    #[must_use]
    pub fn geometry_size(&self) -> u32 {
        self.geometry_size
    }
}

/// Validated RD3D count fields normalized across supported formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeometryCounts<'a> {
    /// complete RD3D payload preserving format-specific opaque words.
    raw: &'a [u8],

    /// Triangle count checked against MESH.
    triangle_count: u32,

    /// Number of REND sections.
    section_count: u32,

    /// Base vertices tiled by REND sections.
    base_vertex_count: u32,

    /// Total vertices including format-1 attachment records.
    total_vertex_count: u32,

    /// Format-1 attachment record count, zero for rigid formats.
    attachment_vertex_count: u32,
}

impl<'a> GeometryCounts<'a> {
    /// Builds normalized counts over the original RD3D payload.
    pub(crate) fn new(
        raw: &'a [u8],
        triangle_count: u32,
        section_count: u32,
        base_vertex_count: u32,
        total_vertex_count: u32,
        attachment_vertex_count: u32,
    ) -> Self {
        Self {
            raw,
            triangle_count,
            section_count,
            base_vertex_count,
            total_vertex_count,
            attachment_vertex_count,
        }
    }

    /// Returns the full RD3D payload so format-specific words remain available.
    #[must_use]
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// Returns the triangle count declared by RD3D.
    #[must_use]
    pub fn triangle_count(&self) -> u32 {
        self.triangle_count
    }

    /// Returns the REND section count declared by RD3D.
    #[must_use]
    pub fn section_count(&self) -> u32 {
        self.section_count
    }

    /// Returns the base vertex count that REND sections tile.
    #[must_use]
    pub fn base_vertex_count(&self) -> u32 {
        self.base_vertex_count
    }

    /// Returns the total VRTX record count including attachments.
    #[must_use]
    pub fn total_vertex_count(&self) -> u32 {
        self.total_vertex_count
    }

    /// Returns the number of format-1 attachment vertices.
    #[must_use]
    pub fn attachment_vertex_count(&self) -> u32 {
        self.attachment_vertex_count
    }
}

/// One packed REND submesh with rebased triangle indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSection<'a> {
    /// Input offset of the section header inside the MEF payload.
    header_offset: usize,

    /// Fixed-size raw header preserving leading floats and opaque words.
    raw_header: &'a [u8],

    /// Raw texture slot word; `0xffff` marks an untextured section.
    texture_slot: u16,

    /// Format-3 lightmap page selector, or `None` when absent or `0xffff`.
    lightmap_page: Option<u16>,

    /// First model vertex covered by this section's span.
    vertex_base: u16,

    /// Number of consecutive model vertices in this section's span.
    vertex_count: u16,

    /// Triangle indices rebased by `vertex_base` into model vertex space.
    indices: Vec<u32>,
}

impl<'a> RenderSection<'a> {
    /// Stores one validated section header and its rebased index list.
    pub(crate) fn new(
        header_offset: usize,
        raw_header: &'a [u8],
        texture_slot: u16,
        lightmap_page: Option<u16>,
        vertex_base: u16,
        vertex_count: u16,
        indices: Vec<u32>,
    ) -> Self {
        Self {
            header_offset,
            raw_header,
            texture_slot,
            lightmap_page,
            vertex_base,
            vertex_count,
            indices,
        }
    }

    /// Returns the input offset where this section header starts.
    #[must_use]
    pub fn header_offset(&self) -> usize {
        self.header_offset
    }

    /// Returns the original fixed-size header bytes with all opaque fields.
    #[must_use]
    pub fn raw_header(&self) -> &'a [u8] {
        self.raw_header
    }

    /// Returns the material slot, or `None` for the `0xffff` untextured marker.
    #[must_use]
    pub fn texture_slot(&self) -> Option<u16> {
        (self.texture_slot != u16::MAX).then_some(self.texture_slot)
    }

    /// Returns the raw texture-slot word including the untextured sentinel.
    #[must_use]
    pub fn raw_texture_slot(&self) -> u16 {
        self.texture_slot
    }

    /// Returns the format-3 lightmap page selector when one is present.
    #[must_use]
    pub fn lightmap_page(&self) -> Option<u16> {
        self.lightmap_page
    }

    /// Returns the first model vertex of this section's contiguous span.
    #[must_use]
    pub fn vertex_base(&self) -> u16 {
        self.vertex_base
    }

    /// Returns the number of model vertices owned by this section span.
    #[must_use]
    pub fn vertex_count(&self) -> u16 {
        self.vertex_count
    }

    /// Returns the rebased triangle-list indices in file order.
    #[must_use]
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
}
