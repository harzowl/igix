//! Explicit settings source tracking derived from configuration audit trails.

use std::collections::BTreeSet;
use std::path::Path;

use repo_tools::config::{AssignmentSource, ConfigAudit, default_document, toml};

use super::Settings;

/// Setting keys supplied by a source other than generated defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExplicitSettings {
    /// Dotted setting keys treated as explicit viewer overrides.
    keys: BTreeSet<String>,
}

impl ExplicitSettings {
    /// Builds the explicit-key set from one loaded settings audit trail.
    ///
    /// Compiled defaults and auto-generated default config values are not
    /// explicit overrides. Command-line options, `--set`, environment values,
    /// edited TOML values and dynamic assignments are explicit.
    #[must_use]
    pub fn from_audit(audit: &ConfigAudit) -> Self {
        let defaults = default_document(&Settings::default());
        let mut keys = BTreeSet::new();

        for assignment in audit.assignments() {
            let key = assignment.detail.key.as_str();

            if key == "config.file" {
                continue;
            }

            if assignment_is_explicit(&assignment.source, key, &defaults) {
                keys.insert(key.to_owned());
            }
        }

        Self { keys }
    }

    /// Builds an explicit-key set directly from dotted keys for tests or adapters.
    #[must_use]
    pub fn from_keys(keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            keys: keys.into_iter().map(Into::into).collect(),
        }
    }

    /// Reports whether one dotted setting key was explicitly supplied.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }
}

/// Reports whether one audited source represents an explicit viewer override.
fn assignment_is_explicit(source: &AssignmentSource, key: &str, defaults: &toml::Value) -> bool {
    match source {
        AssignmentSource::Default | AssignmentSource::DefaultConfigFile { .. } => false,
        AssignmentSource::Toml { path, .. } => toml_value_differs(path, key, defaults),
        AssignmentSource::DedicatedOption { .. }
        | AssignmentSource::Set
        | AssignmentSource::Environment { .. }
        | AssignmentSource::Dynamic => true,
    }
}

/// Reports whether one TOML key differs from its compiled default value.
fn toml_value_differs(path: &Path, dotted_key: &str, defaults: &toml::Value) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return true;
    };
    let Ok(table) = toml::from_str::<toml::Value>(&text) else {
        return true;
    };
    let default_value = lookup_dotted(defaults, dotted_key);

    lookup_dotted(&table, dotted_key) != default_value
}

/// Traverses one dotted key inside a TOML value tree.
fn lookup_dotted<'a>(value: &'a toml::Value, dotted_key: &str) -> Option<&'a toml::Value> {
    let mut current = value;

    for part in dotted_key.split('.') {
        current = current.as_table()?.get(part)?;
    }

    Some(current)
}
