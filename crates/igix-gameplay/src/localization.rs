//! Localized retail message resources loaded from `language/<locale>/messages.res`.

use std::collections::BTreeMap;

use igix_assets::DataRoot;
use igix_formats_ilff::{ArchiveValue, ResourceArchive};

use crate::error::{GameplayError, GameplayErrorKind};

/// Fallback English locale directory used when the configured locale is absent.
const FALLBACK_LOCALE: &str = "english";

/// Localized text table keyed by authored `StatusMessage.Text` resource name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageCatalog {
    /// Message entries keyed by exact authored resource name.
    entries: BTreeMap<String, String>,
}

#[bon::bon]
impl MessageCatalog {
    /// Creates an empty catalog for roots without a messages resource.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Loads the configured locale message table, falling back to English.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn load(root: &DataRoot, language: &str) -> Result<Self, GameplayError> {
        let candidates = locale_candidate_paths(language);

        for path in &candidates {
            let bytes = match root.read_relative(path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == igix_assets::AssetErrorKind::MissingFile => continue,
                Err(error) => return Err(GameplayError::from_asset(&error)),
            };

            return Self::parse(path, &bytes);
        }

        Ok(Self::empty())
    }

    /// Parses one ILFF message archive into localized text entries.
    fn parse(path: &str, bytes: &[u8]) -> Result<Self, GameplayError> {
        let archive = ResourceArchive::parse(bytes).map_err(|error| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidDeclaration,
                path,
                format!("invalid message resource archive: {error}"),
            )
        })?;
        let mut entries = BTreeMap::new();

        for entry in archive.entries() {
            let ArchiveValue::CStr { data } = entry.value() else {
                return Err(GameplayError::without_offset(
                    GameplayErrorKind::InvalidDeclaration,
                    path,
                    format!("message '{}' is not a CSTR resource", entry.name()),
                ));
            };
            let text = String::from_utf8_lossy(data)
                .trim_end_matches('\0')
                .to_owned();

            entries.insert(entry.name().trim_matches('\0').to_owned(), text);
        }

        Ok(Self { entries })
    }

    /// Resolves one authored message key to localized text.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key.trim()).map(String::as_str)
    }

    /// Returns the number of loaded localized message entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether the catalog contains no message entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Builds ordered locale candidate paths with lowercase fallback and English.
fn locale_candidate_paths(language: &str) -> Vec<String> {
    let trimmed = language.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut candidates = Vec::new();

    for locale in [trimmed.to_owned(), lower, FALLBACK_LOCALE.to_owned()] {
        if locale.is_empty() {
            continue;
        }

        let path = format!("language/{locale}/messages.res");

        if !candidates.contains(&path) {
            candidates.push(path);
        }
    }

    candidates
}
