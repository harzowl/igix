//! Structured gameplay loader and projection failures.

use std::fmt;

use igix_assets::{AssetError, DataRoot};
use igix_core::{BoundaryDiagnostic, DiagnosticStage};
use igix_formats_qvm::QvmError;
use igix_qvm::BootstrapError;

/// Category of gameplay definition or mission projection failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameplayErrorKind {
    /// Data-root resource lookup or read failure.
    Asset,

    /// QVM container or instruction decoding failure.
    QvmFormat,

    /// QVM bootstrap execution failure.
    Bootstrap,

    /// Callback arity, field count or trailing-value mismatch.
    MalformedCallback,

    /// Callback argument or declared field type mismatch.
    InvalidValue,

    /// Duplicate definition id, name or active material index.
    DuplicateDefinition,

    /// Definition reference was not found in the loaded catalog.
    UnknownDefinition,

    /// Declaration metadata is malformed or inconsistent.
    InvalidDeclaration,

    /// Underlying mission extraction or loading failure.
    Mission,

    /// Animation set or root-motion format failure.
    AnimationFormat,

    /// Recovered behavior is not yet implemented and must not be approximated.
    UnsupportedBehavior,
}

impl fmt::Display for GameplayErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Asset => "gameplay asset failure",
            Self::QvmFormat => "gameplay QVM format failure",
            Self::Bootstrap => "gameplay QVM execution failure",
            Self::MalformedCallback => "malformed gameplay callback",
            Self::InvalidValue => "invalid gameplay value",
            Self::DuplicateDefinition => "duplicate gameplay definition",
            Self::UnknownDefinition => "unknown gameplay definition",
            Self::InvalidDeclaration => "invalid gameplay declaration",
            Self::Mission => "mission load failure",
            Self::AnimationFormat => "gameplay animation format failure",
            Self::UnsupportedBehavior => "unsupported gameplay behavior",
        };

        formatter.write_str(text)
    }
}

/// Gameplay failure naming the logical input and optional byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameplayError {
    /// Failure category.
    kind: GameplayErrorKind,

    /// Logical script or mission input path.
    input: String,

    /// Byte or code offset when one is known.
    offset: Option<usize>,

    /// Human-readable failure detail.
    reason: String,
}

impl GameplayError {
    /// Creates a gameplay error at an optional byte or code offset.
    pub(crate) fn at(
        kind: GameplayErrorKind,
        input: &str,
        offset: usize,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            input: input.to_owned(),
            offset: Some(offset),
            reason: reason.into(),
        }
    }

    /// Creates a gameplay error without a byte offset.
    pub(crate) fn without_offset(
        failure_kind: GameplayErrorKind,
        logical_input: &str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            kind: failure_kind,
            input: String::from(logical_input),
            offset: None,
            reason: detail.into(),
        }
    }

    /// Converts an asset-store failure into a gameplay error.
    pub(crate) fn from_asset(failure: &AssetError) -> Self {
        Self {
            kind: GameplayErrorKind::Asset,
            input: failure.input().to_owned(),
            offset: failure.offset(),
            reason: failure.reason().to_owned(),
        }
    }

    /// Converts a QVM decode failure into a gameplay error.
    pub(crate) fn from_qvm(input: &str, error: &QvmError) -> Self {
        Self {
            kind: GameplayErrorKind::QvmFormat,
            input: input.to_owned(),
            offset: Some(error.offset()),
            reason: error.to_string(),
        }
    }

    /// Converts a mission loading or extraction failure into a gameplay error.
    pub(crate) fn from_mission(failure: &igix_mission::MissionError) -> Self {
        let input = failure.input().to_owned();
        let reason = format!("{}: {}", failure.kind(), failure.reason());

        Self {
            kind: GameplayErrorKind::Mission,
            input,
            offset: failure.offset(),
            reason,
        }
    }

    /// Converts a QVM execution failure into a gameplay error.
    pub(crate) fn from_bootstrap(error: &BootstrapError) -> Self {
        Self {
            kind: GameplayErrorKind::Bootstrap,
            input: error.script().to_owned(),
            offset: error.pc(),
            reason: format!("{}: {}", error.kind(), error.reason()),
        }
    }

    /// Returns the failure category.
    #[must_use]
    pub fn kind(&self) -> GameplayErrorKind {
        self.kind
    }

    /// Returns the logical input path.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Returns the byte or code offset when known.
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        self.offset.as_ref().copied()
    }

    /// Returns the failure detail text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Converts this failure into the shared boundary diagnostic.
    #[must_use]
    pub fn diagnostic(&self) -> BoundaryDiagnostic {
        let stage = DiagnosticStage::Bootstrap;
        let reason = format!("{}: {}", self.kind(), self.reason());

        BoundaryDiagnostic::new(stage, self.input.clone(), reason)
            .maybe_offset(self.offset)
            .build()
    }
}

impl fmt::Display for GameplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}: {}", self.input, self.kind, self.reason)?;

        if let Some(offset) = self.offset {
            write!(formatter, " (offset {offset})")?;
        }

        Ok(())
    }
}

impl std::error::Error for GameplayError {}

/// Reads a script-relative file from the data root, mapping failures.
pub(crate) fn read_script_bytes(root: &DataRoot, path: &str) -> Result<Vec<u8>, GameplayError> {
    root.read_relative(path)
        .map(|bytes| bytes.to_vec())
        .map_err(|error| GameplayError::from_asset(&error))
}
