//! Relative mission-path validation.

use std::fmt;

/// Validated mission path relative to the game data `missions/` directory.
///
/// The path uses forward-slash-separated segments containing only ASCII
/// letters, digits, underscores and hyphens. Absolute paths, backslashes,
/// colons, empty segments and dot segments are rejected before any lookup.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MissionPath {
    /// Validated relative path text.
    inner: String,
}

/// Rejection reason for an unsafe or malformed mission path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionPathError {
    /// Original rejected input for diagnostic display.
    input: String,

    /// Rule the input violated, stated without environment details.
    reason: &'static str,
}

impl MissionPath {
    /// Parses a relative mission path such as `location0/level1`.
    pub fn parse(value: &str) -> Result<Self, MissionPathError> {
        if value.is_empty() {
            return Err(MissionPathError::new(value, "mission path is empty"));
        }

        if value.starts_with('/') || value.contains('\\') || value.contains(':') {
            return Err(MissionPathError::new(
                value,
                "mission path must be relative to the missions directory",
            ));
        }

        for segment in value.split('/') {
            if segment.is_empty() {
                return Err(MissionPathError::new(
                    value,
                    "mission path has an empty segment",
                ));
            }

            if segment == "." || segment == ".." {
                return Err(MissionPathError::new(
                    value,
                    "mission path must not contain dot segments",
                ));
            }

            if segment.chars().any(|character| {
                !(character.is_ascii_alphanumeric() || character == '_' || character == '-')
            }) {
                return Err(MissionPathError::new(
                    value,
                    "mission path segment contains an unsupported character",
                ));
            }
        }

        Ok(Self {
            inner: value.to_string(),
        })
    }

    /// Returns the validated mission path as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.inner
    }
}

impl fmt::Display for MissionPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.inner)
    }
}

impl AsRef<str> for MissionPath {
    fn as_ref(&self) -> &str {
        &self.inner
    }
}

impl MissionPathError {
    /// Creates a path error for an input and rule violation.
    fn new(input: &str, reason: &'static str) -> Self {
        Self {
            input: input.to_string(),
            reason,
        }
    }
}

impl fmt::Display for MissionPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid mission path '{}': {}",
            self.input, self.reason
        )
    }
}

impl std::error::Error for MissionPathError {}
