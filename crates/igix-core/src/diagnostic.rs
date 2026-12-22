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
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[builder(start_fn = new)]
pub struct BoundaryDiagnostic {
    /// Pipeline stage that rejected the input.
    #[builder(start_fn)]
    pub stage: DiagnosticStage,

    /// Logical input identifier or repository-relative path.
    #[builder(start_fn, into)]
    pub input: String,

    /// Human-readable reason that excludes local environment details.
    #[builder(start_fn, into)]
    pub reason: String,

    /// Byte offset or script program counter when available. Defaults to `None`.
    pub offset: Option<usize>,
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
