//! Structured failures at the world-assembly boundary.

use std::fmt;

use igix_assets::AssetError;
use igix_core::{BoundaryDiagnostic, DiagnosticStage};
use igix_formats_loop::LoopError;
use igix_formats_mef::MefError;
use igix_formats_mtp::MtpError;
use igix_formats_terrain::TerrainError;
use igix_mission::MissionError;

/// Category of failure while assembling the static world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldErrorKind {
    /// Data-root validation, archive mounting or loose-file read failure.
    Asset,

    /// Mission bootstrap loading or typed extraction failed.
    Mission,

    /// A container, model, texture, mapping or terrain parser rejected bytes.
    Format,

    /// Required mission context such as the player spawn or sky is absent.
    MissingContext,

    /// A placed model has no entry in the level or common MTP package.
    MissingModelMapping,

    /// A placed model uses geometry outside the supported formats or lacks a skinned rig binding.
    UnsupportedModelFormat,

    /// Terrain tables, modifiers or geometry disagreed with each other.
    InvalidTerrain,

    /// A typed mission record cannot form a coherent static scene transform.
    InvalidScene,
}

impl fmt::Display for WorldErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Asset => "asset failure",
            Self::Mission => "mission failure",
            Self::Format => "format failure",
            Self::MissingContext => "missing required mission context",
            Self::MissingModelMapping => "missing model mapping",
            Self::UnsupportedModelFormat => "unsupported model format",
            Self::InvalidTerrain => "invalid terrain data",
            Self::InvalidScene => "invalid static scene record",
        };

        formatter.write_str(text)
    }
}

/// World-assembly failure naming the pipeline stage and logical input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldError {
    /// Validation category used by callers and tests.
    kind: WorldErrorKind,

    /// Pipeline stage owning the failure.
    stage: DiagnosticStage,

    /// Logical mission, script, archive, resource or terrain input.
    input: String,

    /// Byte offset or script PC when the underlying boundary provides one.
    offset: Option<usize>,

    /// Human-readable failure detail without local filesystem paths.
    reason: String,
}

impl WorldError {
    /// Creates one scene-stage error with shared detail construction.
    fn scene(kind: WorldErrorKind, input: &str, reason: impl Into<String>) -> Self {
        Self {
            kind,
            stage: DiagnosticStage::Scene,
            input: input.to_owned(),
            offset: None,
            reason: reason.into(),
        }
    }

    /// Creates one scene-stage error for malformed typed mission context.
    pub(crate) fn context(kind: WorldErrorKind, input: &str, reason: impl Into<String>) -> Self {
        Self::scene(kind, input, reason)
    }

    /// Creates one format-stage error anchored at a logical input path.
    pub(crate) fn format(input: &str, offset: Option<usize>, reason: impl Into<String>) -> Self {
        Self {
            kind: WorldErrorKind::Format,
            stage: DiagnosticStage::Format,
            input: input.to_owned(),
            offset,
            reason: reason.into(),
        }
    }

    /// Creates one format-stage error with a required byte offset.
    pub(crate) fn format_at(input: &str, offset: usize, reason: impl Into<String>) -> Self {
        Self::format(input, Some(offset), reason)
    }

    /// Creates one terrain-stage error for inconsistent static terrain inputs.
    pub(crate) fn terrain(input: &str, reason: impl Into<String>) -> Self {
        Self::scene(WorldErrorKind::InvalidTerrain, input, reason)
    }

    /// Wraps an asset-root, archive or lookup failure with its owning stage.
    pub(crate) fn from_asset(error: &AssetError) -> Self {
        let parts = error.owned_parts();

        Self {
            kind: WorldErrorKind::Asset,
            stage: DiagnosticStage::Assets,
            input: parts.input,
            offset: parts.offset,
            reason: parts.reason,
        }
    }

    /// Wraps a mission extraction failure while preserving its script context.
    pub(crate) fn from_mission(error: &MissionError) -> Self {
        Self {
            kind: WorldErrorKind::Mission,
            stage: error.stage(),
            input: error.input().to_owned(),
            offset: error.offset(),
            reason: format!("{}: {}", error.kind(), error.reason()),
        }
    }

    /// Wraps an MTP package parse failure for one logical package path.
    pub(crate) fn from_mtp(input: &str, error: &MtpError) -> Self {
        Self::format(input, Some(error.offset()), error.to_string())
    }

    /// Wraps a MEF model parse failure for one logical model resource.
    pub(crate) fn from_mef(input: &str, error: &MefError) -> Self {
        Self::format(input, Some(error.offset()), error.to_string())
    }

    /// Wraps a LOOP texture parse failure for one logical texture input.
    pub(crate) fn from_loop(input: &str, error: &LoopError) -> Self {
        Self::format(input, Some(error.offset()), error.to_string())
    }

    /// Wraps a terrain file parse failure for one logical terrain input.
    pub(crate) fn from_terrain(input: &str, error: &TerrainError) -> Self {
        Self::format(input, Some(error.offset()), error.to_string())
    }

    /// Returns the failure category chosen for tests and diagnostics.
    #[must_use]
    pub fn kind(&self) -> WorldErrorKind {
        self.kind
    }

    /// Returns the pipeline stage that owned the rejected input.
    #[must_use]
    pub fn stage(&self) -> DiagnosticStage {
        self.stage
    }

    /// Returns the logical input path or record context.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Returns the byte offset or script PC when the boundary had one.
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }

    /// Returns the failure detail text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Converts this failure into the shared boundary diagnostic vocabulary.
    #[must_use]
    pub fn diagnostic(&self) -> BoundaryDiagnostic {
        BoundaryDiagnostic::builder()
            .stage(self.stage)
            .maybe_offset(self.offset)
            .reason(format!("{}: {}", self.kind, self.reason))
            .input(self.input.clone())
            .build()
    }
}

impl fmt::Display for WorldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.diagnostic())
    }
}

impl std::error::Error for WorldError {}
