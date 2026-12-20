//! Error classification for inner-ILFF MEF model parsing.

use std::fmt;

use igix_formats_ilff::IlffError;

/// Kind of MEF model validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MefErrorKind {
    /// Shared ILFF framing rejected the inner container.
    Container,

    /// A required geometry chunk is missing from the inner container.
    MissingChunk,

    /// A required geometry chunk appears more than once.
    DuplicateChunk,

    /// The MESH payload is shorter than the documented header or names an unknown version.
    InvalidMeshHeader,

    /// The MESH geometry format is not one of 0, 1 or 3.
    UnsupportedFormat,

    /// The RD3D payload length or leading word does not match the format.
    InvalidGeometryHeader,

    /// RD3D and MESH counts disagree or overflow.
    InvalidCounts,

    /// MESH geometry size differs from the VRTX, REND and RD3D byte total.
    InvalidGeometrySize,

    /// The VRTX payload length is not an exact multiple of the vertex stride.
    InvalidVertexBuffer,

    /// A REND section header does not fit inside the remaining chunk payload.
    InvalidRenderHeader,

    /// REND section chaining does not match the index-count and sentinel rules.
    InvalidRenderChain,

    /// A REND index count is not a multiple of three.
    InvalidIndexCount,

    /// Section vertex spans do not tile the model's render vertex range.
    InvalidVertexSpan,

    /// A triangle index falls outside its section's vertex span.
    InvalidIndexRange,

    /// The number of sections or total index count disagrees with the header counts.
    InvalidSectionCount,

    /// The optional `ATTA` payload is not an exact multiple of one attachment record.
    InvalidAttachment,

    /// Optional collision chunks have malformed sizes, counts or references.
    InvalidCollision,
}

impl fmt::Display for MefErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Container => "invalid MEF ILFF container",
            Self::MissingChunk => "missing required MEF chunk",
            Self::DuplicateChunk => "duplicate required MEF chunk",
            Self::InvalidMeshHeader => "invalid MESH header",
            Self::UnsupportedFormat => "unsupported MEF geometry format",
            Self::InvalidGeometryHeader => "invalid RD3D header",
            Self::InvalidCounts => "inconsistent MEF geometry counts",
            Self::InvalidGeometrySize => "MESH geometry size mismatch",
            Self::InvalidVertexBuffer => "invalid VRTX byte length",
            Self::InvalidRenderHeader => "truncated REND section header",
            Self::InvalidRenderChain => "invalid REND section chain",
            Self::InvalidIndexCount => "REND index count is not a multiple of three",
            Self::InvalidVertexSpan => "REND vertex spans do not tile the model",
            Self::InvalidIndexRange => "REND index outside section vertex span",
            Self::InvalidSectionCount => "REND section count mismatch",
            Self::InvalidAttachment => "invalid ATTA attachment payload",
            Self::InvalidCollision => "invalid collision chunk payload",
        };

        formatter.write_str(text)
    }
}

/// MEF parse failure with a category, byte offset and optional ILFF source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MefError {
    /// Failure category.
    kind: MefErrorKind,

    /// Byte offset in the model payload where validation failed.
    offset: usize,

    /// Underlying ILFF container failure when `kind` is `Container`.
    container: Option<IlffError>,
}

impl MefError {
    /// Creates a model error for one kind and input byte offset.
    pub(crate) fn new(kind: MefErrorKind, offset: usize) -> Self {
        Self {
            kind,
            offset,
            container: None,
        }
    }

    /// Creates an invalid-collision error at one model payload offset.
    pub(crate) fn invalid_collision(offset: usize) -> Self {
        Self::new(MefErrorKind::InvalidCollision, offset)
    }

    /// Creates an invalid-counts error at one model payload offset.
    pub(crate) fn invalid_counts(offset: usize) -> Self {
        Self::new(MefErrorKind::InvalidCounts, offset)
    }

    /// Wraps an ILFF framing error while retaining its source.
    pub(crate) fn from_container(error: IlffError) -> Self {
        let offset = error.offset();

        Self {
            kind: MefErrorKind::Container,
            offset,
            container: Some(error),
        }
    }

    /// Reports which validation rule rejected the model payload.
    #[must_use]
    pub fn kind(&self) -> MefErrorKind {
        self.kind
    }

    /// Reports where in the model payload validation failed.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Exposes the underlying ILFF error for container failures.
    #[must_use]
    pub fn container_error(&self) -> Option<&IlffError> {
        self.container.as_ref()
    }
}

impl fmt::Display for MefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.container {
            Some(source) => source.fmt(formatter),
            None => write!(formatter, "MEF {} at byte {}", self.kind, self.offset),
        }
    }
}

impl std::error::Error for MefError {}
