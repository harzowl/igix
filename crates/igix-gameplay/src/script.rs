//! Data-root directory helpers for gameplay definition loading.

use std::fs;
use std::path::Path;

use igix_assets::DataRoot;

use crate::error::{GameplayError, GameplayErrorKind};

/// Lists child directories of `root/relative` in deterministic sorted order.
pub(crate) fn list_subdirectories(
    root: &DataRoot,
    relative: &str,
) -> Result<Vec<String>, GameplayError> {
    let path = root.path().join(relative);

    if !path.is_dir() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::Asset,
            relative,
            "required definition directory is missing",
        ));
    }

    let entries = fs::read_dir(&path).map_err(|error| {
        GameplayError::without_offset(
            GameplayErrorKind::Asset,
            relative,
            format!("cannot list definition directory: {}", error.kind()),
        )
    })?;

    sorted_directory_names(entries, relative)
}

/// Collects sorted directory names from one filesystem iterator.
fn sorted_directory_names(
    entries: fs::ReadDir,
    relative: &str,
) -> Result<Vec<String>, GameplayError> {
    let mut names = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|error| {
            GameplayError::without_offset(
                GameplayErrorKind::Asset,
                relative,
                format!("cannot read directory entry: {}", error.kind()),
            )
        })?;
        let path = entry.path();

        if !Path::new(&path).is_dir() {
            continue;
        }

        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        names.push(name.to_owned());
    }

    names.sort();

    Ok(names)
}
