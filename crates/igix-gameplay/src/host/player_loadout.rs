//! Mission-driven player loadout and ammunition resolution helpers.

use igix_mission::{MissionData, TaskTree};

use crate::definitions::{AmmoDefinition, GameplayDefinitions, WeaponDefinition};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::systems::{Inventory, WeaponRuntime};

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

impl PlayerLoadout {
    /// Resolves mission-owned weapons, ammo reserves and limits into a starting loadout.
    pub(super) fn load(
        definitions: &GameplayDefinitions,
        mission: &MissionData,
    ) -> Result<Self, GameplayError> {
        let mut inventory = Inventory::default();

        for limit in &definitions.player.ammo_limits {
            inventory.limits.insert(limit.key, limit.limit);
        }

        let tree = TaskTree::build(&mission.world_state.raw_tasks);
        let mut owned_ids = Vec::new();
        let player_raw = mission
            .world_state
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
            owned_ids.push(weapon.identity.weapon_id);
        }

        let weapons: Vec<WeaponRuntime> = owned_ids
            .iter()
            .filter_map(|weapon_id| definitions.weapon_by_id(*weapon_id))
            .map(WeaponRuntime::for_weapon)
            .collect();
        let active_index = primary
            .and_then(|weapon| {
                weapons
                    .iter()
                    .position(|runtime| runtime.weapon_id == weapon.identity.weapon_id)
            })
            .or_else(|| (!weapons.is_empty()).then_some(0));

        Ok(Self {
            weapons,
            active_index,
            inventory,
        })
    }
}

/// Collects unique owned weapon ids from player `Gun` descendants.
fn collect_owned_weapons(
    definitions: &GameplayDefinitions,
    mission: &MissionData,
    tree: &TaskTree,
    player_raw: usize,
    owned_ids: &mut Vec<i32>,
) -> Result<(), GameplayError> {
    for gun in &mission.model_state.guns {
        if !is_descendant_of(tree, gun.header.raw_task_index, player_raw) {
            continue;
        }

        let weapon = definitions
            .weapon_by_script_constant(&gun.weapon_id)
            .ok_or_else(|| unknown_loadout_weapon(&gun.weapon_id))?;

        if !owned_ids.contains(&weapon.identity.weapon_id) {
            owned_ids.push(weapon.identity.weapon_id);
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
    for record in &mission.model_state.add_ammo {
        if !is_descendant_of(tree, record.header.raw_task_index, player_raw) {
            continue;
        }

        let ammo = definitions
            .ammo_by_script_constant(&record.ammo_id)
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
        .world_state
        .human_players
        .first()
        .and_then(|player| tree.find_primary_gun(player.header.raw_task_index, &guns))
        .and_then(|gun| definitions.weapon_by_script_constant(&gun.weapon_id));

    if primary_gun.is_some() {
        return primary_gun;
    }

    definitions
        .player
        .weapon_cycle
        .iter()
        .filter_map(|weapon_id| definitions.weapon_by_id(*weapon_id))
        .find(|weapon| weapon.ballistics.rounds_per_clip > 0)
        .or_else(|| {
            definitions
                .player
                .weapon_cycle
                .iter()
                .find_map(|weapon_id| definitions.weapon_by_id(*weapon_id))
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

/// Resolved magazine capacity, reserve ammo state and reload duration for one weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ReloadContext {
    /// Magazine capacity clamped to a non-negative round count.
    pub(super) capacity: i32,

    /// Ammo definition id whose reserve count refills the magazine.
    pub(super) ammo_id: i32,

    /// Reserve rounds currently available for reloading.
    pub(super) reserve: i32,

    /// Authored reload duration converted to 30 Hz ticks.
    pub(super) duration_ticks: i32,
}

impl ReloadContext {
    /// Resolves capacity, ammo id, reserve count and reload ticks for one weapon.
    pub(super) fn resolve(
        definitions: &GameplayDefinitions,
        weapon_id: i32,
        inventory: &Inventory,
    ) -> Option<Self> {
        let weapon = definitions.weapon_by_id(weapon_id)?;
        let ammo = definitions.ammo_for_weapon(weapon)?;
        let capacity = weapon.ballistics.rounds_per_clip.max(0);
        let reserve = inventory.ammo.get(&ammo.ammo_id).copied().unwrap_or(0);

        Some(Self {
            capacity,
            ammo_id: ammo.ammo_id,
            reserve,
            duration_ticks: reload_ticks(weapon.ballistics.reload_time),
        })
    }
}

/// Converts one authored reload duration into 30 Hz ticks.
fn reload_ticks(seconds: f32) -> i32 {
    (f64::from(seconds.max(0.0)) * TICKS_PER_SECOND)
        .ceil()
        .max(1.0) as i32
}

impl GameplayDefinitions {
    /// Finds one loaded weapon by numeric id.
    pub(super) fn weapon_by_id(&self, weapon_id: i32) -> Option<&WeaponDefinition> {
        self.weapons
            .iter()
            .find(|weapon| weapon.identity.weapon_id == weapon_id)
    }

    /// Finds the loaded ammunition record matching a weapon calibre.
    pub(super) fn ammo_for_weapon<'a>(
        &'a self,
        weapon: &WeaponDefinition,
    ) -> Option<&'a AmmoDefinition> {
        self.ammo
            .iter()
            .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id)
    }
}
