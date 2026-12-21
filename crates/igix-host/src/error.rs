//! Structured diagnostics at the viewer host boundary.

use std::fmt;

use igix_core::{BoundaryDiagnostic, DiagnosticStage};

/// Failure reported before or during viewer host startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError {
    /// Shared diagnostic vocabulary carrying stage, input and reason.
    diagnostic: BoundaryDiagnostic,
}

impl HostError {
    /// Creates one host diagnostic from a stage, logical input and reason.
    pub(crate) fn new(
        stage: DiagnosticStage,
        input: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            diagnostic: BoundaryDiagnostic::builder()
                .stage(stage)
                .input(input)
                .reason(reason)
                .build(),
        }
    }

    /// Creates one settings-stage diagnostic for a profile or viewer option.
    pub(crate) fn settings(input: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(DiagnosticStage::Settings, input, reason)
    }

    /// Creates one settings-stage diagnostic for an unsupported input token.
    pub(crate) fn unsupported_input(input_path: &str, label: &str, token: &str) -> Self {
        Self::settings(input_path, format!("unsupported {label} token `{token}`"))
    }

    /// Returns the shared diagnostic record.
    #[must_use]
    pub fn diagnostic(&self) -> &BoundaryDiagnostic {
        &self.diagnostic
    }

    /// Returns the pipeline stage that rejected the viewer session.
    #[must_use]
    pub fn stage(&self) -> DiagnosticStage {
        self.diagnostic.stage
    }

    /// Returns the logical input path or argument that failed.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.diagnostic.input
    }

    /// Returns the human-readable reason without local environment details.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.diagnostic.reason
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.diagnostic.fmt(formatter)
    }
}

impl std::error::Error for HostError {}
