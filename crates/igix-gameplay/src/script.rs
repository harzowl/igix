//! Data-root script execution helpers for gameplay definition loading.

use std::fs;
use std::path::Path;

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_qvm::{RecordedCall, ScriptRuntime};

use crate::error::{GameplayError, GameplayErrorKind, read_script_bytes};

/// Creates a generic runtime with recording bindings for the named callbacks.
pub(crate) fn recording_runtime(names: &[&str]) -> Result<ScriptRuntime<()>, GameplayError> {
    ScriptRuntime::with_recording_bindings((), names)
        .map_err(|error| GameplayError::from_bootstrap(&error))
}

/// Executes one loose QVM script through a generic runtime and returns calls.
pub(crate) fn run_script(
    root: &DataRoot,
    logical_path: &str,
    names: &[&str],
) -> Result<Vec<RecordedCall>, GameplayError> {
    let mut runtime = recording_runtime(names)?;
    let bytes = read_script_bytes(root, logical_path)?;
    let script =
        QvmFile::parse(&bytes).map_err(|error| GameplayError::from_qvm(logical_path, &error))?;

    runtime
        .run(logical_path, &script)
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    Ok(runtime.recorded_calls().to_vec())
}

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
