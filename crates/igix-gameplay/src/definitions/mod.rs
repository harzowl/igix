//! Retail gameplay script loading and canonical definition models.

pub(crate) mod ammo;
pub(crate) mod material;
pub(crate) mod player;
mod player_motion;
mod reader;
pub(crate) mod sound;
mod tree;
mod types;
pub(crate) mod weapon;
pub(crate) mod weapon_core;
mod weapon_model;

use std::collections::{HashMap, HashSet};

use igix_assets::{AssetErrorKind, DataRoot};
use igix_qvm::RecordedCall;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::script::{list_subdirectories, run_script};

pub use ammo::AmmoDefinition;
pub use material::{
    GameMaterialDefinition, MaterialDefinition, MaterialImpactBlock, QMaterialValues,
};
pub use player::{HumanPlayerGeneral, PlayerAmmoLimit, PlayerDefinition, PlayerWeaponCategory};
pub use player_motion::{DirectionalMotion, DirectionalVelocity, PlayerLocomotion};
pub use sound::{SoundCatalog, SoundDefinition, SoundDefinitionKind};
pub use types::{ColorBytes, TaskTypeRef};
pub use weapon_model::{WeaponAnimations, WeaponDefinition, WeaponExtra};

use weapon::{apply_weapon_configs, parse_weapon_config_script};
use weapon_core::parse_weapon_seed;

/// Complete common retail gameplay definition catalog.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayDefinitions {
    /// Baseline weapon seed definitions before `weaponconfig.qvm` overrides.
    pub weapon_seeds: Vec<WeaponDefinition>,

    /// Final weapon definitions after applying all `WeaponConfig` records.
    pub weapons: Vec<WeaponDefinition>,

    /// Ammunition definitions loaded from `ammo/*/ammo.qvm`.
    pub ammo: Vec<AmmoDefinition>,

    /// Human-player cycle, categories, limits and tuning values.
    pub player: PlayerDefinition,

    /// Player root-motion velocities loaded from the retail animation set.
    pub locomotion: PlayerLocomotion,

    /// Active surface materials loaded from `material/material.qvm`.
    pub materials: Vec<MaterialDefinition>,

    /// Common `common/sounds/sounds.qvm` definition tree.
    pub sounds: SoundCatalog,
}

/// Loads all common retail gameplay definition scripts in startup order.
pub fn load_gameplay_definitions(root: &DataRoot) -> Result<GameplayDefinitions, GameplayError> {
    let mut symbols = base_symbols();
    let weapon_seeds = load_weapon_seeds(root, &mut symbols)?;
    let ammo = load_ammo(root, &mut symbols)?;
    let player = load_player(root, &symbols)?;
    let locomotion = PlayerLocomotion::load(root)?;
    let materials = load_materials(root)?;
    let weapon_config = load_weapon_config(root, &symbols)?;
    let weapons = apply_weapon_configs(&weapon_seeds, weapon_config, "weapons/weaponconfig.qvm")?;
    let sounds = load_sound_definitions(root, "common/sounds/sounds.qvm")?;

    Ok(GameplayDefinitions {
        weapon_seeds,
        weapons,
        ammo,
        player,
        locomotion,
        materials,
        sounds,
    })
}

/// Loads one sound definition script by logical path.
pub fn load_sound_definitions(
    root: &DataRoot,
    logical_path: &str,
) -> Result<SoundCatalog, GameplayError> {
    let calls = run_script(
        root,
        logical_path,
        &[
            "DefineGroup",
            "DefineSound",
            "DefineGraph",
            "DefineTriggerOnce",
        ],
    )?;

    sound::extract_sound_catalog(&calls)
}

/// Loads optional mission sound definitions when `sounds/sounds.qvm` exists.
pub fn load_mission_sound_definitions(
    root: &DataRoot,
    level_resource_path: &str,
) -> Result<Option<SoundCatalog>, GameplayError> {
    let logical = format!("{level_resource_path}/sounds/sounds.qvm");

    match run_script(
        root,
        &logical,
        &[
            "DefineGroup",
            "DefineSound",
            "DefineGraph",
            "DefineTriggerOnce",
        ],
    ) {
        Ok(calls) => sound::extract_sound_catalog(&calls).map(Some),
        Err(error)
            if error.kind() == GameplayErrorKind::Asset
                && root
                    .read_relative(&logical)
                    .err()
                    .is_some_and(|asset| asset.kind() == AssetErrorKind::MissingFile) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Builds the fixed enum-constant symbol table used by definition scripts.
fn base_symbols() -> HashMap<String, i32> {
    let entries = [
        ("WEAPONTYPE_GUN", 0),
        ("WEAPONTYPE_PISTOL", 1),
        ("WEAPONTYPE_SHOTGUN", 2),
        ("WEAPONTYPE_KNIFE", 3),
        ("WEAPONTYPE_GRENADE", 4),
        ("WEAPONTYPE_BINOCULAR", 5),
        ("WEAPONTYPE_MEDIPACK", 6),
        ("WEAPONTYPE_PROXIMITYMINE", 7),
        ("SIGHTDISPLAYTYPE_NONE", 0),
        ("SIGHTDISPLAYTYPE_CROSSHAIR", 1),
        ("AMMODISPLAYTYPE_NONE", 0),
        ("AMMODISPLAYTYPE_NORMAL", 1),
        ("AMMODISPLAYTYPE_CLIP", 2),
        ("AMMODISPLAYTYPE_BARREL", 3),
        ("AMMODISPLAYTYPE_SHELL", 4),
        ("AMMODISPLAYTYPE_GRENADE", 5),
    ];
    let pairs = entries
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value));

    pairs.collect()
}

/// Loads and registers all baseline `weapons/*/weapon.qvm` definitions.
fn load_weapon_seeds(
    root: &DataRoot,
    symbols: &mut HashMap<String, i32>,
) -> Result<Vec<WeaponDefinition>, GameplayError> {
    let directories = list_subdirectories(root, "weapons")?;
    let mut seeds = Vec::new();
    let mut ids = HashSet::new();

    for directory in directories {
        let logical = format!("weapons/{directory}/weapon.qvm");
        let calls = run_script(root, &logical, &["DefineWeaponType"])?;

        for call in &calls {
            if call.name != "DefineWeaponType" {
                continue;
            }

            let seed = parse_weapon_seed(call, symbols)?;

            if !ids.insert(seed.weapon_id) {
                return Err(duplicate(
                    &logical,
                    call.pc,
                    format!("duplicate weapon id {}", seed.weapon_id),
                ));
            }

            register_symbol(symbols, &seed.script_constant, seed.weapon_id, call)?;
            seeds.push(seed);
        }
    }

    if seeds.is_empty() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            "weapons",
            "no DefineWeaponType definitions were loaded",
        ));
    }

    Ok(seeds)
}

/// Loads all `ammo/*/ammo.qvm` definitions and registers their constants.
fn load_ammo(
    root: &DataRoot,
    symbols: &mut HashMap<String, i32>,
) -> Result<Vec<AmmoDefinition>, GameplayError> {
    let directories = list_subdirectories(root, "ammo")?;
    let mut ammo = Vec::new();
    let mut ids = HashSet::new();

    for directory in directories {
        let logical = format!("ammo/{directory}/ammo.qvm");
        let calls = run_script(root, &logical, &["DefineAmmoType"])?;

        for call in &calls {
            if call.name != "DefineAmmoType" {
                continue;
            }

            let definition = ammo::parse_ammo_definition(call)?;

            if !ids.insert(definition.ammo_id) {
                return Err(duplicate(
                    &logical,
                    call.pc,
                    format!("duplicate ammo id {}", definition.ammo_id),
                ));
            }

            register_symbol(
                symbols,
                &definition.script_constant,
                definition.ammo_id,
                call,
            )?;
            ammo.push(definition);
        }
    }

    if ammo.is_empty() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            "ammo",
            "no DefineAmmoType definitions were loaded",
        ));
    }

    Ok(ammo)
}

/// Loads player configuration from `humanplayer/humanplayer.qvm`.
fn load_player(
    root: &DataRoot,
    symbols: &HashMap<String, i32>,
) -> Result<PlayerDefinition, GameplayError> {
    let calls = run_script(
        root,
        "humanplayer/humanplayer.qvm",
        &[
            "DefineHumanPlayerGeneral",
            "DefineHumanPlayerWeaponCycle",
            "DefineHumanPlayerWeaponCategory",
            "DefineHumanPlayerAmmoLimit",
        ],
    )?;

    player::extract_player_definition(&calls, symbols)
}

/// Loads surface materials from `material/material.qvm`.
fn load_materials(root: &DataRoot) -> Result<Vec<MaterialDefinition>, GameplayError> {
    let calls = run_script(
        root,
        "material/material.qvm",
        &["SetActiveMaterial", "DefineQMaterial", "DefineGameMaterial"],
    )?;

    material::extract_materials(&calls)
}

/// Loads final weapon configuration tasks from `weapons/weaponconfig.qvm`.
fn load_weapon_config(
    root: &DataRoot,
    symbols: &HashMap<String, i32>,
) -> Result<Vec<weapon::WeaponConfigRecord>, GameplayError> {
    let calls = run_script(
        root,
        "weapons/weaponconfig.qvm",
        &["Task_DeclareParameters", "Task_New"],
    )?;

    parse_weapon_config_script(&calls, symbols)
}

/// Inserts one script constant into the definition symbol table.
fn register_symbol(
    symbols: &mut HashMap<String, i32>,
    name: &str,
    value: i32,
    call: &RecordedCall,
) -> Result<(), GameplayError> {
    if symbols.insert(name.to_owned(), value).is_some() {
        return Err(duplicate(
            &call.script,
            call.pc,
            format!("duplicate script constant '{name}'"),
        ));
    }

    Ok(())
}

/// Builds one duplicate-definition error at callback context.
fn duplicate(input: &str, offset: usize, reason: impl Into<String>) -> GameplayError {
    GameplayError::at(
        GameplayErrorKind::DuplicateDefinition,
        input,
        offset,
        reason,
    )
}
