//! Structured asset-root, mount and lookup failures.

use std::fmt;

use igix_core::{BoundaryDiagnostic, DiagnosticStage};

/// Category of data-root, archive or lookup failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetErrorKind {
    /// The supplied data-root path cannot be read as a directory.
    RootUnreadable,

    /// The supplied data-root path exists but is not a directory.
    RootNotDirectory,

    /// The data root has no readable `missions/` directory.
    MissingMissionsDirectory,

    /// A relative input path is empty, absolute or contains unsafe segments.
    InvalidLogicalPath,

    /// A requested loose file or archive path does not exist.
    MissingFile,

    /// A file exists but could not be read.
    ReadFailed,

    /// A loose file could not be created or written.
    WriteFailed,

    /// An ILFF archive failed structural validation.
    ArchiveParse,

    /// A logical resource name did not resolve in mounted archives or loose files.
    MissingResource,
}

impl fmt::Display for AssetErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::RootUnreadable => "data root unreadable",
            Self::RootNotDirectory => "data root is not a directory",
            Self::MissingMissionsDirectory => "missions directory missing or unreadable",
            Self::InvalidLogicalPath => "invalid relative logical path",
            Self::MissingFile => "file not found",
            Self::ReadFailed => "file read failed",
            Self::WriteFailed => "file write failed",
            Self::ArchiveParse => "invalid resource archive",
            Self::MissingResource => "logical resource not found",
        };

        formatter.write_str(message)
    }
}

/// Asset failure naming a logical input and reason rather than a local path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetError {
    /// Failure category.
    kind: AssetErrorKind,

    /// Logical input path or resource name.
    input: String,

    /// Input byte offset for archive parse failures when available.
    offset: Option<usize>,

    /// Human-readable failure detail that excludes filesystem roots.
    reason: String,
}

/// Owned diagnostic fields copied from an [`AssetError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetErrorParts {
    /// Logical input path or resource name.
    pub input: String,

    /// Archive byte offset when known.
    pub offset: Option<usize>,

    /// Failure reason without local filesystem details.
    pub reason: String,
}

impl AssetError {
    /// Creates an asset error without a byte offset.
    pub(crate) fn new(
        kind: AssetErrorKind,
        input: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            input: input.into(),
            offset: None,
            reason: reason.into(),
        }
    }

    /// Adds an archive byte offset to this failure.
    pub(crate) fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);

        self
    }

    /// Returns the asset failure category.
    #[must_use]
    pub fn kind(&self) -> AssetErrorKind {
        self.kind
    }

    /// Returns the logical input path or resource name.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Returns the archive byte offset when one is known.
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }

    /// Copies the input path, optional offset and reason into an owned value.
    #[must_use]
    pub fn owned_parts(&self) -> AssetErrorParts {
        AssetErrorParts {
            input: self.input().to_owned(),
            offset: self.offset(),
            reason: self.reason().to_owned(),
        }
    }

    /// Returns the failure reason without local filesystem details.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Converts the error into the shared boundary diagnostic form.
    #[must_use]
    pub fn diagnostic(&self) -> BoundaryDiagnostic {
        let offset = self.offset;
        let input = self.input.clone();
        let reason = format!("{}: {}", self.kind, self.reason);

        BoundaryDiagnostic::new(DiagnosticStage::Assets, input, reason)
            .maybe_offset(offset)
            .build()
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.diagnostic().fmt(formatter)
    }
}

impl std::error::Error for AssetError {}
