//! Mission-driven player loadout and ammunition resolution helpers.

use igix_mission::{MissionData, TaskTree};

use crate::definitions::{AmmoDefinition, GameplayDefinitions, WeaponDefinition};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::systems::{Inventory, WeaponRuntime, weapon_runtime};

/// 30 Hz reference tick rate used to convert authored reload seconds.
const TICKS_PER_SECOND: f64 = 30.0;

/// Initial owned weapon runtimes, active weapon index and reserve inventory.
pub(super) struct PlayerLoadout {
    /// Per-weapon runtime states for owned weapons in loadout order.
    pub(super) weapons: Vec<WeaponRuntime>,

    /// Active weapon index when one exists.
    pub(super) active_index: Option<usize>,

    /// Reserve inventory with limits and mission ammo additions applied.
    pub(super) inventory: Inventory,
}

/// Resolves mission-owned weapons, ammo reserves and limits into a starting loadout.
pub(super) fn load_player_loadout(
    definitions: &GameplayDefinitions,
    mission: &MissionData,
) -> Result<PlayerLoadout, GameplayError> {
    let mut inventory = Inventory::default();

    for limit in &definitions.player.ammo_limits {
        inventory.limits.insert(limit.key, limit.limit);
    }

    let tree = TaskTree::build(&mission.raw_tasks);
    let mut owned_ids = Vec::new();
    let player_raw = mission
        .human_players
        .first()
        .map(|player| player.header.raw_task_index);

    if let Some(player_raw) = player_raw {
        collect_owned_weapons(definitions, mission, &tree, player_raw, &mut owned_ids)?;
        apply_mission_ammo(definitions, mission, &tree, player_raw, &mut inventory)?;
    }

    let primary = initial_weapon(definitions, mission, &tree);

    if owned_ids.is_empty()
        && let Some(weapon) = primary
    {
        owned_ids.push(weapon.weapon_id);
    }

    let weapons: Vec<WeaponRuntime> = owned_ids
        .iter()
        .filter_map(|weapon_id| weapon_by_id(definitions, *weapon_id))
        .map(weapon_runtime)
        .collect();
    let active_index = primary
        .and_then(|weapon| {
            weapons
                .iter()
                .position(|runtime| runtime.weapon_id == weapon.weapon_id)
        })
        .or_else(|| (!weapons.is_empty()).then_some(0));

    Ok(PlayerLoadout {
        weapons,
        active_index,
        inventory,
    })
}

/// Collects unique owned weapon ids from player `Gun` descendants.
fn collect_owned_weapons(
    definitions: &GameplayDefinitions,
    mission: &MissionData,
    tree: &TaskTree,
    player_raw: usize,
    owned_ids: &mut Vec<i32>,
) -> Result<(), GameplayError> {
    for gun in &mission.guns {
        if !is_descendant_of(tree, gun.header.raw_task_index, player_raw) {
            continue;
        }

        let weapon = weapon_by_constant(definitions, &gun.weapon_id)
            .ok_or_else(|| unknown_loadout_weapon(&gun.weapon_id))?;

        if !owned_ids.contains(&weapon.weapon_id) {
            owned_ids.push(weapon.weapon_id);
        }
    }

    Ok(())
}

/// Applies player `AddAmmo` descendants through loaded ammo script constants.
fn apply_mission_ammo(
    definitions: &GameplayDefinitions,
    mission: &MissionData,
    tree: &TaskTree,
    player_raw: usize,
    inventory: &mut Inventory,
) -> Result<(), GameplayError> {
    for record in &mission.add_ammo {
        if !is_descendant_of(tree, record.header.raw_task_index, player_raw) {
            continue;
        }

        let ammo = ammo_by_constant(definitions, &record.ammo_id)
            .ok_or_else(|| unknown_loadout_ammo(&record.ammo_id))?;

        inventory.add_ammo(ammo.ammo_id, record.amount);
    }

    Ok(())
}

/// Reports whether one raw task descends from another raw task index.
fn is_descendant_of(tree: &TaskTree, mut index: usize, ancestor: usize) -> bool {
    while let Some(parent) = tree.parent(index) {
        if parent == ancestor {
            return true;
        }

        index = parent;
    }

    false
}

/// Selects the player primary gun task or first authored weapon cycle entry.
fn initial_weapon<'a>(
    definitions: &'a GameplayDefinitions,
    mission: &MissionData,
    tree: &TaskTree,
) -> Option<&'a WeaponDefinition> {
    let guns = super::ai_agents::gun_map(mission);
    let primary_gun = mission
        .human_players
        .first()
        .and_then(|player| {
            igix_mission::find_primary_gun(tree, player.header.raw_task_index, &guns)
        })
        .and_then(|gun| weapon_by_constant(definitions, &gun.weapon_id));

    if primary_gun.is_some() {
        return primary_gun;
    }

    definitions
        .player
        .weapon_cycle
        .iter()
        .filter_map(|weapon_id| weapon_by_id(definitions, *weapon_id))
        .find(|weapon| weapon.rounds_per_clip > 0)
        .or_else(|| {
            definitions
                .player
                .weapon_cycle
                .iter()
                .find_map(|weapon_id| weapon_by_id(definitions, *weapon_id))
        })
}

/// Builds an unknown player loadout weapon error.
fn unknown_loadout_weapon(weapon_id: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::UnknownDefinition,
        "missions/player_loadout",
        format!("player gun task references unknown weapon id '{weapon_id}'"),
    )
}

/// Builds an unknown player loadout ammunition error.
fn unknown_loadout_ammo(ammo_id: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::UnknownDefinition,
        "missions/player_loadout",
        format!("player AddAmmo task references unknown ammo id '{ammo_id}'"),
    )
}

/// Finds one loaded weapon by authored script constant.
fn weapon_by_constant<'a>(
    definitions: &'a GameplayDefinitions,
    script_constant: &str,
) -> Option<&'a WeaponDefinition> {
    let script_constant = script_constant.trim();

    definitions.weapons.iter().find(|weapon| {
        weapon
            .script_constant
            .trim()
            .eq_ignore_ascii_case(script_constant)
    })
}

/// Finds one loaded ammunition record by authored script constant.
fn ammo_by_constant<'a>(
    definitions: &'a GameplayDefinitions,
    script_constant: &str,
) -> Option<&'a AmmoDefinition> {
    let script_constant = script_constant.trim();

    definitions.ammo.iter().find(|ammo| {
        ammo.script_constant
            .trim()
            .eq_ignore_ascii_case(script_constant)
    })
}

/// Resolves capacity, ammo id, reserve count and reload ticks for one weapon.
pub(super) fn reload_context(
    definitions: &GameplayDefinitions,
    weapon_id: i32,
    inventory: &Inventory,
) -> Option<(i32, i32, i32, i32)> {
    let weapon = weapon_by_id(definitions, weapon_id)?;
    let ammo = ammo_for_weapon(definitions, weapon)?;
    let capacity = weapon.rounds_per_clip.max(0);
    let reserve = inventory.ammo.get(&ammo.ammo_id).copied().unwrap_or(0);

    Some((
        capacity,
        ammo.ammo_id,
        reserve,
        reload_ticks(weapon.reload_time),
    ))
}

/// Converts one authored reload duration into 30 Hz ticks.
fn reload_ticks(seconds: f32) -> i32 {
    (f64::from(seconds.max(0.0)) * TICKS_PER_SECOND)
        .ceil()
        .max(1.0) as i32
}

/// Finds one loaded weapon by numeric id.
pub(super) fn weapon_by_id(
    definitions: &GameplayDefinitions,
    weapon_id: i32,
) -> Option<&WeaponDefinition> {
    definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
}

/// Finds the loaded ammunition record matching a weapon calibre.
pub(super) fn ammo_for_weapon<'a>(
    definitions: &'a GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Option<&'a AmmoDefinition> {
    definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.calibre_id)
}
