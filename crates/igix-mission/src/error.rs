//! Structured mission-loading, schema and extraction failures.

use std::fmt;

use igix_assets::AssetError;
use igix_core::{BoundaryDiagnostic, DiagnosticStage};
use igix_formats_qvm::QvmError;
use igix_qvm::BootstrapError;

/// Category of mission script loading or typed extraction failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionErrorKind {
    /// Asset root, loose file or archive failure.
    Asset,

    /// QVM container or instruction decoding failure.
    QvmFormat,

    /// Bootstrap VM or recording-host failure.
    Bootstrap,

    /// No `DefineMission` callback appeared in the bootstrap recording.
    MissingMissionDefinition,

    /// More than one `DefineMission` callback appeared.
    DuplicateMissionDefinition,

    /// A callback had an unsupported argument count or missing fields.
    MalformedCallback,

    /// A `Task_DeclareParameters` record was malformed.
    InvalidDeclaration,

    /// A declaration disagreed with the explicit Rust schema prefix.
    SchemaDrift,

    /// A non-negative `Task_New` id was registered more than once.
    DuplicateTaskId,

    /// A `Task_New` record lacked valid header arguments.
    InvalidTaskRecord,

    /// A required field value had the wrong type or was a unit return.
    InvalidValue,

    /// A material, tile-set, index or table count was outside its documented range.
    OutOfRange,

    /// A terrain table index appeared more than once.
    DuplicateTableIndex,

    /// A graph stream file had malformed, unknown or inconsistent data.
    MalformedGraphFile,
}

impl fmt::Display for MissionErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Asset => "asset failure",
            Self::QvmFormat => "QVM format failure",
            Self::Bootstrap => "bootstrap VM failure",
            Self::MissingMissionDefinition => "missing DefineMission",
            Self::DuplicateMissionDefinition => "duplicate DefineMission",
            Self::MalformedCallback => "malformed callback arguments",
            Self::InvalidDeclaration => "malformed task declaration",
            Self::SchemaDrift => "task declaration disagrees with schema",
            Self::DuplicateTaskId => "duplicate non-negative task id",
            Self::InvalidTaskRecord => "invalid Task_New record",
            Self::InvalidValue => "invalid typed value",
            Self::OutOfRange => "value outside documented range",
            Self::DuplicateTableIndex => "duplicate terrain table index",
            Self::MalformedGraphFile => "malformed graph file",
        };

        formatter.write_str(message)
    }
}

/// Mission failure naming logical input, offset and reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionError {
    /// Failure category.
    kind: MissionErrorKind,

    /// Logical script or resource path.
    input: String,

    /// Byte offset or script PC when available.
    offset: Option<usize>,

    /// Human-readable failure detail.
    reason: String,
}

impl MissionError {
    /// Creates an extraction error anchored at a script call.
    pub(crate) fn at(
        kind: MissionErrorKind,
        script: &str,
        pc: usize,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            input: script.to_owned(),
            offset: Some(pc),
            reason: reason.into(),
        }
    }

    /// Creates an extraction error without a specific script PC.
    pub(crate) fn without_offset(
        kind: MissionErrorKind,
        input: &str,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            input: input.to_owned(),
            offset: None,
            reason: reason.into(),
        }
    }

    /// Wraps a data-root or resource failure.
    pub(crate) fn from_asset(error: &AssetError) -> Self {
        let parts = error.owned_parts();

        Self {
            kind: MissionErrorKind::Asset,
            input: parts.input,
            offset: parts.offset,
            reason: parts.reason,
        }
    }

    /// Wraps a QVM-container failure for a logical script path.
    pub(crate) fn from_qvm(script: &str, error: &QvmError) -> Self {
        Self {
            kind: MissionErrorKind::QvmFormat,
            input: script.to_owned(),
            offset: Some(error.offset()),
            reason: error.to_string(),
        }
    }

    /// Wraps a bootstrap interpreter or recording failure.
    pub(crate) fn from_bootstrap(error: &BootstrapError) -> Self {
        Self {
            kind: MissionErrorKind::Bootstrap,
            input: error.script().to_owned(),
            offset: error.pc(),
            reason: error.reason().to_owned(),
        }
    }

    /// Returns the failure category.
    #[must_use]
    pub fn kind(&self) -> MissionErrorKind {
        self.kind
    }

    /// Returns the logical script or resource path.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Returns the script PC or byte offset when available.
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }

    /// Returns the failure reason text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Returns the pipeline stage owning this failure.
    #[must_use]
    pub fn stage(&self) -> DiagnosticStage {
        match self.kind {
            MissionErrorKind::Asset => DiagnosticStage::Assets,
            MissionErrorKind::QvmFormat => DiagnosticStage::Format,
            MissionErrorKind::Bootstrap => DiagnosticStage::Bootstrap,
            _ => DiagnosticStage::Extraction,
        }
    }

    /// Converts the error into the shared boundary diagnostic form.
    #[must_use]
    pub fn diagnostic(&self) -> BoundaryDiagnostic {
        let stage = self.stage();
        let reason = format!("{}: {}", self.kind, self.reason);

        BoundaryDiagnostic::new(stage, self.input.clone(), reason)
            .maybe_offset(self.offset)
            .build()
    }
}

impl fmt::Display for MissionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}: {}: {}",
            self.stage(),
            self.input,
            self.kind,
            self.reason
        )?;

        if let Some(offset) = self.offset {
            write!(formatter, " (pc/offset 0x{offset:x})")?;
        }

        Ok(())
    }
}

impl std::error::Error for MissionError {}
