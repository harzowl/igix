//! Mission and common AI QVM script loading with profile mapping.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;

use crate::definitions::ai_config::AI_CONFIG_SCRIPT;
use crate::error::{GameplayError, GameplayErrorKind, read_script_bytes};

/// Engine dispatch order for the nine shared AI type scripts.
const AI_PROFILE_SCRIPTS: [&str; 9] = [
    "rpg", "gunner", "sniper", "anya", "ekk", "priboi", "civilian", "patrol", "guard",
];

/// Engine AI type names in their numeric script-constant order.
const AI_TYPE_NAMES: [&str; 29] = [
    "AITYPE_RPG",
    "AITYPE_GUNNER",
    "AITYPE_SNIPER",
    "AITYPE_ANYA",
    "AITYPE_EKK",
    "AITYPE_PRIBOI",
    "AITYPE_CIVILIAN",
    "AITYPE_PATROL_UZI",
    "AITYPE_PATROL_AK",
    "AITYPE_PATROL_SPAS",
    "AITYPE_PATROL_PISTOL",
    "AITYPE_GUARD_UZI",
    "AITYPE_GUARD_AK",
    "AITYPE_GUARD_SPAS",
    "AITYPE_GUARD_PISTOL",
    "AITYPE_SECURITY_PATROL_UZI",
    "AITYPE_SECURITY_PATROL_SPAS",
    "AITYPE_MAFIA_PATROL_UZI",
    "AITYPE_MAFIA_PATROL_AK",
    "AITYPE_MAFIA_PATROL_SPAS",
    "AITYPE_MAFIA_GUARD_UZI",
    "AITYPE_MAFIA_GUARD_AK",
    "AITYPE_MAFIA_GUARD_SPAS",
    "AITYPE_SPETNAZ_PATROL_UZI",
    "AITYPE_SPETNAZ_PATROL_AK",
    "AITYPE_SPETNAZ_PATROL_SPAS",
    "AITYPE_SPETNAZ_GUARD_UZI",
    "AITYPE_SPETNAZ_GUARD_AK",
    "AITYPE_SPETNAZ_GUARD_SPAS",
];

/// Engine dispatch table from AI type index to profile script index.
const AI_TYPE_PROFILE_INDICES: [usize; 29] = [
    0, 1, 2, 3, 4, 5, 6, 7, 7, 7, 7, 8, 8, 8, 8, 7, 7, 7, 7, 7, 8, 8, 8, 7, 7, 7, 8, 8, 8,
];

/// One script-visible AI type paired with its loaded common profile script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CommonAiProfileBinding {
    /// Script-visible `ai_type` token bound to the runtime.
    pub(super) ai_type: String,

    /// Loaded common profile script stem to execute.
    pub(super) profile: String,
}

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

    /// Loaded profile names keyed by task AI type token.
    ai_type_profiles: HashMap<String, String>,
}

impl AiScriptBank {
    /// Loads all mission AI scripts and present common profile scripts.
    pub(super) fn load(root: &DataRoot, mission_rel: &str) -> Result<Self, GameplayError> {
        let mut bank = Self::default();

        load_mission_scripts(root, mission_rel, &mut bank.mission)?;
        load_common_scripts(root, &mut bank.common)?;
        bank.rebuild_ai_type_profiles();

        Ok(bank)
    }

    /// Loads only common AI profile scripts for script-binding validation.
    pub(super) fn load_common(root: &DataRoot) -> Result<Self, GameplayError> {
        let mut bank = Self::default();

        load_common_scripts(root, &mut bank.common)?;
        bank.rebuild_ai_type_profiles();

        Ok(bank)
    }

    /// Builds the script-visible AI type to loaded profile mapping.
    fn rebuild_ai_type_profiles(&mut self) {
        self.ai_type_profiles.clear();

        for (ai_type, profile_index) in AI_TYPE_NAMES
            .iter()
            .zip(AI_TYPE_PROFILE_INDICES.iter().copied())
        {
            let profile = AI_PROFILE_SCRIPTS[profile_index];

            if self.common.contains_key(profile) {
                self.ai_type_profiles
                    .insert((*ai_type).to_owned(), profile.to_owned());
            }
        }
    }

    /// Returns the loaded profile script name for one task AI type token.
    pub(super) fn common_profile_for_ai_type(&self, ai_type: &str) -> Option<&str> {
        self.ai_type_profiles.get(ai_type).map(String::as_str)
    }

    /// Returns loaded profile bindings in engine AI type order.
    pub(super) fn profile_bindings(&self) -> Vec<CommonAiProfileBinding> {
        AI_TYPE_NAMES
            .iter()
            .filter_map(|ai_type| {
                self.ai_type_profiles
                    .get(*ai_type)
                    .map(|profile| CommonAiProfileBinding {
                        ai_type: (*ai_type).to_owned(),
                        profile: profile.clone(),
                    })
            })
            .collect()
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

/// Discovers and loads every common AI script except the tuning catalog.
fn load_common_scripts(
    root: &DataRoot,
    output: &mut HashMap<String, ScriptSource>,
) -> Result<(), GameplayError> {
    let relative = "common/ai";

    for stem in script_stems(root, relative)? {
        let logical_path = format!("{relative}/{stem}.qvm");

        if logical_path == AI_CONFIG_SCRIPT {
            continue;
        }

        let source = load_validated_script(root, &logical_path)?;

        output.insert(stem, source);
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
