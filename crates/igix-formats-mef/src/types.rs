//! MEF geometry formats, reversed chunk tags and vertex records.

use igix_formats_ilff::ChunkTag;

/// Geometry layouts observed in MEF MESH format words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MefFormat {
    /// 32-byte vertices with 28-byte REND headers.
    FormatCompact,

    /// 40-byte skinned vertices with 28-byte REND headers.
    FormatDefault,

    /// 40-byte vertices with a trailing float pair and 32-byte REND headers.
    FormatExtended,
}

impl MefFormat {
    /// Maps the MESH format word to a supported geometry layout.
    #[must_use]
    pub(crate) fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::FormatCompact),
            1 => Some(Self::FormatDefault),
            3 => Some(Self::FormatExtended),
            _ => None,
        }
    }

    /// Returns the stored numeric format code.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::FormatCompact => 0,
            Self::FormatDefault => 1,
            Self::FormatExtended => 3,
        }
    }

    /// Returns the fixed byte stride of one VRTX record.
    #[must_use]
    pub const fn vertex_stride(self) -> usize {
        match self {
            Self::FormatCompact => 32,
            Self::FormatDefault | Self::FormatExtended => 40,
        }
    }

    /// Returns the fixed byte size of one REND section header.
    #[must_use]
    pub const fn section_header_size(self) -> usize {
        match self {
            Self::FormatCompact | Self::FormatDefault => 0x1c,
            Self::FormatExtended => 0x20,
        }
    }
}

/// Recognised logical chunk tags stored byte-reversed inside MEF ILFF framing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MefChunkKind {
    /// Model header chunk `MESH`.
    Mesh,

    /// Attachment metadata chunk `ATTA`.
    Atta,

    /// Opaque `MVTX` chunk.
    Mvtx,

    /// Opaque `PORT` chunk.
    Port,

    /// Opaque `PTVX` chunk.
    Ptvx,

    /// Opaque `PTFC` chunk.
    Ptfc,

    /// Geometry count header chunk `RD3D`.
    Rd3d,

    /// Packed render-section chunk `REND`.
    Rend,

    /// Vertex buffer chunk `VRTX`.
    Vrtx,

    /// Optional opaque `CVTX` chunk.
    Cvtx,

    /// Optional opaque `CFCE` chunk.
    Cfce,

    /// Optional opaque `CMAT` chunk.
    Cmat,

    /// Optional opaque `CSPH` chunk.
    Csph,

    /// Optional opaque `LTMP` chunk.
    Ltmp,

    /// Optional opaque `CMSH` chunk.
    Cmsh,

    /// Optional opaque `NAXT` chunk.
    Naxt,

    /// Any other tag preserved without interpretation.
    Other,
}

impl MefChunkKind {
    /// Classifies a logical chunk tag after reversal from storage order.
    #[must_use]
    pub(crate) fn from_logical(tag: ChunkTag) -> Self {
        if tag.matches(b"MESH") {
            Self::Mesh
        } else if tag.matches(b"ATTA") {
            Self::Atta
        } else if tag.matches(b"MVTX") {
            Self::Mvtx
        } else if tag.matches(b"PORT") {
            Self::Port
        } else if tag.matches(b"PTVX") {
            Self::Ptvx
        } else if tag.matches(b"PTFC") {
            Self::Ptfc
        } else if tag.matches(b"RD3D") {
            Self::Rd3d
        } else if tag.matches(b"REND") {
            Self::Rend
        } else if tag.matches(b"VRTX") {
            Self::Vrtx
        } else if tag.matches(b"CVTX") {
            Self::Cvtx
        } else if tag.matches(b"CFCE") {
            Self::Cfce
        } else if tag.matches(b"CMAT") {
            Self::Cmat
        } else if tag.matches(b"CSPH") {
            Self::Csph
        } else if tag.matches(b"LTMP") {
            Self::Ltmp
        } else if tag.matches(b"CMSH") {
            Self::Cmsh
        } else if tag.matches(b"NAXT") {
            Self::Naxt
        } else {
            Self::Other
        }
    }
}

/// One MEF chunk with reversed tags decoded for classification and raw tags kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MefChunk<'a> {
    /// Classified logical tag after byte reversal.
    kind: MefChunkKind,

    /// Four tag bytes exactly as stored in the inner ILFF header.
    stored_tag: ChunkTag,

    /// Four logical tag bytes obtained by reversing storage order.
    logical_tag: ChunkTag,

    /// Offset of the inner ILFF chunk header.
    header_offset: usize,

    /// Offset where the chunk payload begins.
    payload_offset: usize,

    /// Borrowed payload bytes without ILFF alignment padding.
    payload: &'a [u8],
}

impl<'a> MefChunk<'a> {
    /// Builds one classified borrowed chunk view.
    pub(crate) fn new(
        kind: MefChunkKind,
        stored_tag: ChunkTag,
        logical_tag: ChunkTag,
        header_offset: usize,
        payload_offset: usize,
        payload: &'a [u8],
    ) -> Self {
        Self {
            kind,
            stored_tag,
            logical_tag,
            header_offset,
            payload_offset,
            payload,
        }
    }

    /// Reports the logical chunk category used for geometry parsing.
    #[must_use]
    pub fn kind(&self) -> MefChunkKind {
        self.kind
    }

    /// Returns the four bytes exactly as stored in the inner ILFF header.
    #[must_use]
    pub fn stored_tag(&self) -> ChunkTag {
        self.stored_tag
    }

    /// Returns the logical tag bytes after reversing the stored order.
    #[must_use]
    pub fn logical_tag(&self) -> ChunkTag {
        self.logical_tag
    }

    /// Returns the input offset of the inner ILFF chunk header.
    #[must_use]
    pub fn header_offset(&self) -> usize {
        self.header_offset
    }

    /// Returns the input offset where the chunk payload begins.
    #[must_use]
    pub fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    /// Returns the payload bytes with no implicit field interpretation.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }
}

/// Model-space vertex position stored in a MEF VRTX record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VertexPosition {
    /// X coordinate as stored in raw model units.
    pub x: f32,

    /// Y coordinate as stored in raw model units.
    pub y: f32,

    /// Z coordinate as stored in raw model units.
    pub z: f32,
}

/// Model-space vertex normal using the same raw component layout as positions.
pub type VertexNormal = VertexPosition;

/// Two-component texture coordinate pair from a MEF vertex record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureUv {
    /// First texture coordinate component.
    pub u: f32,

    /// Second texture coordinate component.
    pub v: f32,
}

/// Extra fields appended after the common 32-byte vertex prefix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VertexExtra {
    /// Format 0 stores no bytes beyond the common prefix.
    None,

    /// Format 3 appends two floats; their exact mapping role is unresolved.
    SecondaryUv {
        /// First trailing float stored at vertex offset `+0x20`.
        u: f32,

        /// Second trailing float stored at vertex offset `+0x24`.
        v: f32,
    },

    /// Format 1 appends skin weight, output vertex and bone index fields.
    Skin {
        /// Blend weight stored after the common prefix.
        weight: f32,

        /// Target output vertex index used by skinning.
        output_index: u16,

        /// Bone index referencing an external skeleton.
        bone_index: u16,
    },
}

/// One MEF vertex in common position, normal, UV and trailing-field layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Raw model-space position stored at vertex offset `+0x00`.
    pub position: VertexPosition,

    /// Raw unit-length normal stored at vertex offset `+0x0c`.
    pub normal: VertexNormal,

    /// Primary texture coordinates stored at vertex offset `+0x18`.
    pub uv: TextureUv,

    /// Format-specific trailing fields after the common prefix.
    pub extra: VertexExtra,
}
