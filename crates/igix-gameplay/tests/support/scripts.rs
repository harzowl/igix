//! Script-catalogue verification helpers for gameplay corpus tests.

use std::collections::BTreeSet;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::definitions::{
    AnimTriggerDefinition, GameplayDefinitions, MovieSubtitleCatalog, PhysicsObjectDefinition,
    load_mission_sound_definitions, load_player_profiles,
};
use igix_gameplay::flow::MissionFlowRuntime;
use igix_gameplay::systems::{
    verify_ai_script_file, verify_ai_scripts_with_globals, verify_common_ai_scripts,
};
use igix_mission::{MagicObjectDefinition, ScriptTaskCatalog};

pub(crate) fn definition_script_path(path: &str) -> bool {
    path == "humanplayer/humanplayer.qvm"
        || path == "material/material.qvm"
        || path == "common/sounds/sounds.qvm"
        || path == "weapons/weaponconfig.qvm"
        || (path.starts_with("weapons/") && path.ends_with("/weapon.qvm"))
        || (path.starts_with("ammo/") && path.ends_with("/ammo.qvm"))
}

pub(crate) fn verify_definition_scripts(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
) {
    let definitions = GameplayDefinitions::load(root).expect("load gameplay definitions");

    assert_eq!(definitions.weapons.len(), 24);
    PhysicsObjectDefinition::load_all(root).expect("load physics object definitions");
    AnimTriggerDefinition::load_all(root).expect("load animation triggers");
    verify_common_ai_scripts(root).expect("verify common AI profiles");

    for path in paths {
        if definition_script_path(path)
            || path.starts_with("physicsobj/")
            || path == "animtrigger/animtrigger.qvm"
        {
            handled.insert(path.clone());
        }
    }
}

pub(crate) fn verify_config_and_task_scripts(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
) {
    for path in paths {
        if path == "config.qvm" || path.starts_with("language/") {
            let catalog = load_player_profiles(root, path).expect("load config profile");
            assert_eq!(catalog.profiles.len(), 1, "{path}");
            handled.insert(path.clone());
        } else if path.starts_with("magicobj/") {
            MagicObjectDefinition::load_script(root, path).expect("load magic object script");
            handled.insert(path.clone());
        } else if path.starts_with("menusystem/") || path == "lod.qvm" {
            ScriptTaskCatalog::builder()
                .root(root)
                .logical_path(path)
                .build()
                .expect("load task script");
            handled.insert(path.clone());
        } else if path.starts_with("screens/") {
            let catalog = MovieSubtitleCatalog::builder()
                .root(root)
                .logical_path(path)
                .build()
                .expect("load movie subtitles");
            assert!(!catalog.texts.is_empty(), "{path}");
            handled.insert(path.clone());
        }
    }
}

pub(crate) fn verify_common_ai_files(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
) {
    for path in paths {
        if !path.starts_with("common/ai/") {
            continue;
        }

        if path == "common/ai/settings.qvm" {
            ScriptTaskCatalog::builder()
                .root(root)
                .logical_path(path)
                .build()
                .expect("load AI settings task script");
        } else {
            verify_ai_script_file(root, path).expect("verify common AI script");
        }

        handled.insert(path.clone());
    }
}

pub(crate) fn verify_mission_scripts(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
) {
    for level in 1..=14 {
        verify_level_mission_scripts(root, paths, handled, level);
    }
}

/// Verifies one mission level's sounds, flow and AI scripts.
fn verify_level_mission_scripts(
    root: &DataRoot,
    paths: &[String],
    handled: &mut BTreeSet<String>,
    level: i32,
) {
    let mission_rel = format!("location0/level{level}");
    let mission_path = MissionPath::parse(&mission_rel).expect("mission path");
    let mission = super::load_mission(root, &mission_path)
        .unwrap_or_else(|error| panic!("{mission_rel}: {error}"));
    let prefix = format!("missions/{mission_rel}/");
    let level_path = &mission.world_state.manifest.level_resource_path;
    let sound_path = format!("{level_path}/sounds/sounds.qvm");
    let sounds = load_mission_sound_definitions(root, level_path)
        .unwrap_or_else(|error| panic!("{mission_rel} sounds: {error}"));

    if paths.contains(&sound_path) {
        assert!(sounds.is_some(), "{sound_path}");
        handled.insert(sound_path);
    }

    for required in ["mission.qvm", "objects.qvm", "terrain/terrain.qvm"] {
        let path = format!("{prefix}{required}");

        assert!(paths.contains(&path), "missing mission script {path}");
        handled.insert(path);
    }

    let flow = MissionFlowRuntime::load(&mission)
        .unwrap_or_else(|error| panic!("{mission_rel} flow: {error}"));

    verify_ai_scripts_with_globals(root, &mission_rel, &mission, flow.globals_handle())
        .unwrap_or_else(|error| panic!("{mission_rel} AI: {error}"));

    let ai_prefix = format!("{prefix}ai/");

    for path in paths {
        if path.starts_with(&ai_prefix) {
            verify_ai_script_path(path, &ai_prefix, handled);
        }
    }
}

/// Verifies one numbered mission AI script path and marks it handled.
fn verify_ai_script_path(path: &str, ai_prefix: &str, handled: &mut BTreeSet<String>) {
    let stem = path
        .strip_prefix(ai_prefix)
        .and_then(|rest| rest.strip_suffix(".qvm"))
        .unwrap_or(path);

    assert!(
        stem.parse::<i32>().is_ok(),
        "unexpected mission AI script path {path}"
    );
    handled.insert(path.to_owned());
}
