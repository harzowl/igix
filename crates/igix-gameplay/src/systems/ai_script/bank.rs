//! Mission and common AI QVM script loading with profile mapping.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;

use crate::error::{GameplayError, GameplayErrorKind, read_script_bytes};

/// Common AI type profile scripts loaded by the engine.
const COMMON_AI_PROFILES: [&str; 9] = [
    "rpg", "gunner", "sniper", "anya", "ekk", "priboi", "civilian", "patrol", "guard",
];

/// Validated script bytes and logical path loaded from one data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScriptSource {
    /// Logical path used in diagnostics.
    pub(super) logical_path: String,

    /// Original QVM bytes parsed on each execution.
    pub(super) bytes: Vec<u8>,
}

/// Loaded mission and common AI script sources keyed by task id or profile.
#[derive(Debug, Clone, Default)]
pub(super) struct AiScriptBank {
    /// Mission AI scripts keyed by numeric task id.
    mission: HashMap<i32, ScriptSource>,

    /// Common AI type scripts keyed by profile name.
    common: HashMap<String, ScriptSource>,
}

impl AiScriptBank {
    /// Loads all mission AI scripts and present common profile scripts.
    pub(super) fn load(root: &DataRoot, mission_rel: &str) -> Result<Self, GameplayError> {
        let mut bank = Self::default();

        load_mission_scripts(root, mission_rel, &mut bank.mission)?;
        load_common_scripts(root, &mut bank.common)?;

        Ok(bank)
    }

    /// Loads only common AI profile scripts for script-binding validation.
    pub(super) fn load_common(root: &DataRoot) -> Result<Self, GameplayError> {
        let mut bank = Self::default();

        load_common_scripts(root, &mut bank.common)?;

        Ok(bank)
    }

    /// Returns one mission script source by task id.
    pub(super) fn mission_script(&self, task_id: i32) -> Option<&ScriptSource> {
        self.mission.get(&task_id)
    }

    /// Returns one common profile script source by profile name.
    pub(super) fn common_script(&self, profile: &str) -> Option<&ScriptSource> {
        self.common.get(profile)
    }

    /// Returns loaded mission AI script task ids in ascending order.
    pub(super) fn mission_ids(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self.mission.keys().copied().collect();

        ids.sort_unstable();

        ids
    }

    /// Returns loaded common profile names in ascending order.
    pub(super) fn common_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.common.keys().cloned().collect();

        names.sort();

        names
    }

    /// Returns the number of loaded mission AI script files.
    pub(super) fn mission_count(&self) -> usize {
        self.mission.len()
    }

    /// Returns the number of loaded common AI profile script files.
    pub(super) fn common_count(&self) -> usize {
        self.common.len()
    }
}

/// Maps one task AI type string to its common AI profile script name.
pub(super) fn common_profile_for_ai_type(ai_type: &str) -> Option<&'static str> {
    if let Some(profile) = simple_profile(ai_type) {
        return Some(profile);
    }

    if ai_type.contains("GUARD") {
        return Some("guard");
    }

    if ai_type.contains("PATROL") {
        return Some("patrol");
    }

    None
}

/// Maps non-patrol and non-guard AI type families to profile names.
fn simple_profile(ai_type: &str) -> Option<&'static str> {
    match ai_type {
        "AITYPE_RPG" => Some("rpg"),
        "AITYPE_GUNNER" => Some("gunner"),
        "AITYPE_SNIPER" => Some("sniper"),
        "AITYPE_ANYA" => Some("anya"),
        "AITYPE_EKK" => Some("ekk"),
        "AITYPE_PRIBOI" => Some("priboi"),
        "AITYPE_CIVILIAN" => Some("civilian"),
        _ => None,
    }
}

/// Loads every `.qvm` file from the mission AI directory when present.
fn load_mission_scripts(
    root: &DataRoot,
    mission_rel: &str,
    output: &mut HashMap<i32, ScriptSource>,
) -> Result<(), GameplayError> {
    let relative = format!("missions/{mission_rel}/ai");

    for stem in script_stems(root, &relative)? {
        let Ok(task_id) = stem.parse::<i32>() else {
            continue;
        };
        let logical_path = format!("{relative}/{stem}.qvm");
        let source = load_validated_script(root, &logical_path)?;

        output.insert(task_id, source);
    }

    Ok(())
}

/// Loads each present common AI profile script from the common directory.
fn load_common_scripts(
    root: &DataRoot,
    output: &mut HashMap<String, ScriptSource>,
) -> Result<(), GameplayError> {
    for profile in COMMON_AI_PROFILES {
        let logical_path = format!("common/ai/{profile}.qvm");

        if !root.path().join(&logical_path).is_file() {
            continue;
        }

        let source = load_validated_script(root, &logical_path)?;

        output.insert(profile.to_owned(), source);
    }

    Ok(())
}

/// Returns sorted QVM file stems from one data-root directory.
fn script_stems(root: &DataRoot, relative: &str) -> Result<Vec<String>, GameplayError> {
    let directory = root.path().join(relative);

    if !directory.is_dir() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&directory).map_err(|error| {
        GameplayError::without_offset(
            GameplayErrorKind::Asset,
            relative,
            format!("cannot read AI script directory: {}", error.kind()),
        )
    })?;
    let mut stems: Vec<String> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| is_qvm_path(path))
        .filter_map(|path| {
            path.file_stem()
                .and_then(|value| value.to_str())
                .map(str::to_owned)
        })
        .collect();

    stems.sort();

    Ok(stems)
}

/// Reads and validates one AI QVM script file.
fn load_validated_script(
    root: &DataRoot,
    logical_path: &str,
) -> Result<ScriptSource, GameplayError> {
    let bytes = read_script_bytes(root, logical_path)?;

    QvmFile::parse(&bytes).map_err(|error| GameplayError::from_qvm(logical_path, &error))?;

    Ok(ScriptSource {
        logical_path: logical_path.to_owned(),
        bytes,
    })
}

/// Reports whether one path has a regular `.qvm` file name ending.
pub(super) fn is_qvm_path(path: &Path) -> bool {
    path.extension().and_then(|value| value.to_str()) == Some("qvm")
}
