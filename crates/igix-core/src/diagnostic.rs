//! Fail-closed boundary diagnostic vocabulary.

use std::fmt;

/// Pipeline stage that produced a fail-closed boundary diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagnosticStage {
    /// Command-line, environment, TOML or settings-value validation.
    Settings,

    /// Game data-root validation and resource lookup.
    Assets,

    /// Format container or payload decoding.
    Format,

    /// Bootstrap script decoding, execution or callback recording.
    Bootstrap,

    /// Typed mission extraction and schema validation.
    Extraction,

    /// Static world and scene assembly.
    Scene,

    /// Bevy renderer setup and scene collection.
    Render,

    /// Viewer window, input, capture or HUD behavior.
    Viewer,
}

impl fmt::Display for DiagnosticStage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Settings => "settings",
            Self::Assets => "assets",
            Self::Format => "format",
            Self::Bootstrap => "bootstrap",
            Self::Extraction => "extraction",
            Self::Scene => "scene",
            Self::Render => "render",
            Self::Viewer => "viewer",
        };

        formatter.write_str(label)
    }
}

/// Structured context for a failure at an IGIX input boundary.
///
/// The input field names a logical argument, mission path, script or resource
/// rather than a local filesystem location. Offset is a byte offset or script
/// program counter when the boundary has a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryDiagnostic {
    /// Pipeline stage that rejected the input.
    pub stage: DiagnosticStage,

    /// Logical input identifier or repository-relative path.
    pub input: String,

    /// Byte offset or script program counter when available.
    pub offset: Option<usize>,

    /// Human-readable reason that excludes local environment details.
    pub reason: String,
}

impl BoundaryDiagnostic {
    /// Creates a diagnostic without a byte offset.
    #[must_use]
    pub fn new(
        stage: DiagnosticStage,
        input: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            stage,
            input: input.into(),
            offset: None,
            reason: reason.into(),
        }
    }

    /// Adds a byte offset or script program counter to this diagnostic.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);

        self
    }
}

impl fmt::Display for BoundaryDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}: {}", self.stage, self.input, self.reason)?;

        if let Some(offset) = self.offset {
            write!(formatter, " (at byte {offset})")?;
        }

        Ok(())
    }
}

impl std::error::Error for BoundaryDiagnostic {}
