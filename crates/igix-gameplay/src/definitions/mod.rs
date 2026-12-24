//! Retail gameplay script loading and canonical definition models.

pub(crate) mod ai_config;
pub(crate) mod ammo;
pub(crate) mod anim_trigger;
pub(crate) mod material;
pub(crate) mod physics;
pub(crate) mod player;
pub(crate) mod player_motion;
pub(crate) mod player_motion_clips;
pub(crate) mod profile;
pub(crate) mod reader;
pub(crate) mod script;
pub(crate) mod sound;
pub(crate) mod sound_playback;
pub(crate) mod sound_types;
pub(crate) mod state;
pub(crate) mod subtitle;
pub(crate) mod types;
pub(crate) mod weapon;
pub(crate) mod weapon_core;
pub mod weapon_model;

use igix_assets::{AssetErrorKind, DataRoot};
use igix_qvm::{ScriptRuntime, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::script::list_subdirectories;

pub use ai_config::{AiConfigCatalog, AiConfigProfile};
pub use ammo::AmmoDefinition;
pub use anim_trigger::{AnimTriggerDefinition, AnimTriggerEventType};
pub use material::{
    GameMaterialDefinition, MaterialDefinition, MaterialImpactBlock, MaterialImpactEffect,
    QMaterialComponent, QMaterialValues,
};
pub use physics::{
    MissilePhysicsPayload, MissileSmokeMode, MissileType, PhysicsBone, PhysicsEffectPayload,
    PhysicsObjectDefinition, PhysicsObjectSpec,
};
pub use player::{HumanPlayerGeneral, PlayerAmmoLimit, PlayerDefinition, PlayerWeaponCategory};
pub use player_motion::{DirectionalMotion, DirectionalVelocity, PlayerLocomotion};
pub(crate) use player_motion::{LocomotionClip, LocomotionClipEvent};
pub use profile::{
    PlayerCore, PlayerDisplay, PlayerFx, PlayerMouse, PlayerMusic, PlayerProfile,
    PlayerProfileCatalog, PlayerSpeech, ProfileInputRemap,
};
pub use sound::SoundCatalog;
pub use sound_playback::{SoundGraphSpec, SoundPlaybackSpec, SoundTriggerSpec};
pub use sound_types::{SoundBase, SoundDefinition, SoundDefinitionKind, SoundOffset};
pub use subtitle::{MovieSubtitleCatalog, MovieSubtitleFont, MovieSubtitleText};
pub use types::{ColorBytes, TaskTypeRef};
pub use weapon_model::{
    AmmoDisplayType, PlayerActionAnimation, PlayerAnimationClips, SightDisplayType,
    WeaponAnimations, WeaponDefinition, WeaponExtra, WeaponFireClipDurations,
};

use ammo::AmmoDefinitionBindings;
use anim_trigger::AnimTriggerDefinitionBindings;
use material::MaterialDefinitionBindings;
use physics::PhysicsDefinitionBindings;
use player::PlayerDefinitionBindings;
use profile::ProfileDefinitionBindings;
pub(crate) use script::{DefinitionRuntime, DefinitionRuntimeBindings};
use sound::SoundDefinitionBindings;
use state::DefinitionState;
use subtitle::SubtitleDefinitionBindings;
use weapon::WeaponDefinitionBindings;

/// Engine enum constants visible to definition scripts.
const ENGINE_CONSTANTS: [(&str, i32); 16] = [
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

    /// AI type and difficulty configuration from `common/ai/settings.qvm`.
    pub ai_configs: AiConfigCatalog,

    /// Physics-object definitions loaded from `physicsobj/**/*.qvm`.
    pub physics_objects: Vec<PhysicsObjectDefinition>,

    /// Animation-trigger definitions loaded from `animtrigger/animtrigger.qvm`.
    pub anim_triggers: Vec<AnimTriggerDefinition>,
}

impl GameplayDefinitions {
    /// Finds one loaded weapon definition by authored script constant.
    #[must_use]
    pub fn weapon_by_script_constant(&self, script_constant: &str) -> Option<&WeaponDefinition> {
        let constant = script_constant.trim();

        if constant.is_empty() {
            return None;
        }

        self.weapons.iter().find(|weapon| {
            weapon
                .identity
                .script_constant
                .trim()
                .eq_ignore_ascii_case(constant)
        })
    }

    /// Finds one loaded ammunition record by authored script constant.
    #[must_use]
    pub fn ammo_by_script_constant(&self, script_constant: &str) -> Option<&AmmoDefinition> {
        let constant = script_constant.trim();

        if constant.is_empty() {
            return None;
        }

        self.ammo
            .iter()
            .find(|ammo| ammo.script_constant.trim().eq_ignore_ascii_case(constant))
    }

    /// Finds one loaded surface material by its `SetActiveMaterial` table index.
    #[must_use]
    pub fn material_by_index(&self, index: i32) -> Option<&MaterialDefinition> {
        let index = usize::try_from(index).ok()?;

        self.materials
            .iter()
            .find(|material| material.index == index)
    }

    /// Finds one loaded surface material by its authored material name.
    #[must_use]
    pub fn material_by_name(&self, name: &str) -> Option<&MaterialDefinition> {
        let name = name.trim();

        if name.is_empty() {
            return None;
        }

        self.materials
            .iter()
            .find(|material| material.game_material.spec.name.eq_ignore_ascii_case(name))
    }
}

/// Builds the shared definition runtime with all native callback bindings.
pub(crate) fn definition_runtime() -> Result<DefinitionRuntime, GameplayError> {
    let mut runtime = ScriptRuntime::new(DefinitionState::default());

    register_engine_constants(&mut runtime)?;
    runtime
        .register_weapon_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_ammo_definition()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_player_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_material_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_profile_lifecycle()
        .and_then(|()| runtime.register_profile_input())
        .and_then(|()| runtime.register_profile_graphics())
        .and_then(|()| runtime.register_profile_sound())
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_physics_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_anim_trigger_definition()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .register_subtitle_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    Ok(runtime)
}

/// Builds a fresh runtime with sound catalog bindings and engine constants.
fn sound_runtime() -> Result<DefinitionRuntime, GameplayError> {
    let mut runtime = ScriptRuntime::new(DefinitionState::default());

    register_engine_constants(&mut runtime)?;
    runtime
        .register_sound_definitions()
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    Ok(runtime)
}

/// Registers engine enum constants used by script arguments.
fn register_engine_constants(runtime: &mut DefinitionRuntime) -> Result<(), GameplayError> {
    for (name, value) in ENGINE_CONSTANTS {
        runtime
            .registry_mut()
            .register_constant(name, Value::Int { value })
            .map_err(|error| GameplayError::from_bootstrap(&error))?;
    }

    Ok(())
}

impl GameplayDefinitions {
    /// Loads all common retail gameplay definition scripts in startup order.
    pub fn load(root: &DataRoot) -> Result<Self, GameplayError> {
        let mut runtime = definition_runtime()?;
        let weapon_seeds = load_weapon_seeds(root, &mut runtime)?;
        let ammo = load_ammo(root, &mut runtime)?;
        let player = load_player(root, &mut runtime)?;
        let locomotion = PlayerLocomotion::load(root)?;
        let materials = load_materials(root, &mut runtime)?;
        let weapon_config = load_weapon_config(root, &mut runtime)?;
        let weapons = WeaponDefinition::apply_configs(
            &weapon_seeds,
            weapon_config,
            "weapons/weaponconfig.qvm",
        )?;
        let sounds = load_sound_definitions(root, "common/sounds/sounds.qvm")?;
        let ai_configs = AiConfigCatalog::load(root)?;
        let physics_objects = runtime.load_physics_objects(root)?;
        let anim_triggers = AnimTriggerDefinition::load_all(root)?;

        Ok(Self {
            weapon_seeds,
            weapons,
            ammo,
            player,
            locomotion,
            materials,
            sounds,
            ai_configs,
            physics_objects,
            anim_triggers,
        })
    }
}

/// Loads one sound definition script by logical path.
pub fn load_sound_definitions(
    root: &DataRoot,
    logical_path: &str,
) -> Result<SoundCatalog, GameplayError> {
    let mut runtime = sound_runtime()?;

    runtime.run_definition_script(root, logical_path)?;

    std::mem::take(&mut runtime.state_mut().core_state.sounds).finish()
}

/// Loads optional mission sound definitions when `sounds/sounds.qvm` exists.
pub fn load_mission_sound_definitions(
    root: &DataRoot,
    level_resource_path: &str,
) -> Result<Option<SoundCatalog>, GameplayError> {
    let logical = format!("{level_resource_path}/sounds/sounds.qvm");

    match load_sound_definitions(root, &logical) {
        Ok(catalog) => Ok(Some(catalog)),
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

/// Loads and registers all baseline `weapons/*/weapon.qvm` definitions.
fn load_weapon_seeds(
    root: &DataRoot,
    runtime: &mut DefinitionRuntime,
) -> Result<Vec<WeaponDefinition>, GameplayError> {
    let directories = list_subdirectories(root, "weapons")?;

    for directory in directories {
        let logical = format!("weapons/{directory}/weapon.qvm");

        runtime.run_definition_script(root, &logical)?;
    }

    let seeds = std::mem::take(&mut runtime.state_mut().core_state.weapon_seeds);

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
    runtime: &mut DefinitionRuntime,
) -> Result<Vec<AmmoDefinition>, GameplayError> {
    let directories = list_subdirectories(root, "ammo")?;

    for directory in directories {
        let logical = format!("ammo/{directory}/ammo.qvm");

        runtime.run_definition_script(root, &logical)?;
    }

    let ammo = std::mem::take(&mut runtime.state_mut().core_state.ammo);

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
    runtime: &mut DefinitionRuntime,
) -> Result<PlayerDefinition, GameplayError> {
    runtime.run_definition_script(root, "humanplayer/humanplayer.qvm")?;

    std::mem::take(&mut runtime.state_mut().core_state.player).finish()
}

/// Loads surface materials from `material/material.qvm`.
fn load_materials(
    root: &DataRoot,
    runtime: &mut DefinitionRuntime,
) -> Result<Vec<MaterialDefinition>, GameplayError> {
    runtime.run_definition_script(root, "material/material.qvm")?;

    std::mem::take(&mut runtime.state_mut().core_state.materials).finish()
}

/// Loads final weapon configuration tasks from `weapons/weaponconfig.qvm`.
fn load_weapon_config(
    root: &DataRoot,
    runtime: &mut DefinitionRuntime,
) -> Result<Vec<weapon::WeaponConfigRecord>, GameplayError> {
    runtime.run_definition_script(root, "weapons/weaponconfig.qvm")?;

    Ok(std::mem::take(&mut runtime.state_mut().core_state.weapon_config).records)
}

/// Loads player profiles from one configuration QVM script.
pub fn load_player_profiles(
    root: &DataRoot,
    logical_path: &str,
) -> Result<PlayerProfileCatalog, GameplayError> {
    script::load_definition_file(root, logical_path, |state| {
        std::mem::take(&mut state.core_state.profiles)
    })
}
