//! Player primary weapon runtime and hitscan damage application.

use igix_mission::TaskTree;

use crate::definitions::{GameplayDefinitions, WeaponDefinition};
use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{
    Combatant, Inventory, WeaponRuntime, apply_agent_damage, hitscan_fire, tick_weapon,
    weapon_runtime,
};

use super::GameplaySession;

/// Hit-test radius in metres used for one human AI actor sphere.
const ACTOR_HIT_RADIUS: f64 = 0.6;

/// Vertical centre offset in metres from an agent's feet.
const ACTOR_CENTRE_HEIGHT: f64 = 1.0;

/// Player weapon runtime, reserve inventory and authored starting weapon.
#[derive(Debug)]
pub(super) struct PlayerCombat {
    /// Active canonical weapon runtime, or `None` when definitions omit one.
    weapon: Option<WeaponRuntime>,

    /// Shared reserve ammunition inventory keyed by ammo id.
    inventory: Inventory,
}

impl PlayerCombat {
    /// Initializes the starting player weapon and ammunition limits from data.
    pub(super) fn from_definitions(
        definitions: &GameplayDefinitions,
        mission: &igix_mission::MissionData,
    ) -> Self {
        let mut inventory = Inventory::default();

        for limit in &definitions.player.ammo_limits {
            inventory.limits.insert(limit.key, limit.limit);
        }

        let weapon = initial_weapon(definitions, mission);

        if let Some(weapon) = weapon
            && let Some(ammo) = ammo_for_weapon(definitions, weapon)
            && let Some(limit) = inventory.limits.get(&ammo.ammo_id).copied()
            && limit > 0
        {
            inventory.add_ammo(ammo.ammo_id, limit);
        }

        Self {
            weapon: weapon.map(weapon_runtime),
            inventory,
        }
    }

    /// Returns the active weapon runtime state.
    pub(super) fn weapon(&self) -> Option<&WeaponRuntime> {
        self.weapon.as_ref()
    }

    /// Advances the weapon trigger and returns a fired weapon id when ready.
    fn fire_step(&mut self, trigger: bool) -> Option<i32> {
        let runtime = self.weapon.as_mut()?;

        if tick_weapon(runtime, trigger, false) {
            Some(runtime.weapon_id)
        } else {
            None
        }
    }
}

impl GameplaySession {
    /// Returns the player's current weapon runtime state.
    #[must_use]
    pub fn player_weapon(&self) -> Option<&WeaponRuntime> {
        self.player_combat.weapon()
    }

    /// Returns the player's reserve ammunition inventory.
    #[must_use]
    pub fn player_inventory(&self) -> &Inventory {
        &self.player_combat.inventory
    }

    /// Advances player primary fire from the loaded weapon definition.
    pub(super) fn advance_player_weapon(
        &mut self,
        input: &crate::player::PlayerInput,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let Some(weapon_id) = self.player_combat.fire_step(input.fire) else {
            return Ok(());
        };
        let Some(weapon) = weapon_by_id(&self.definitions, weapon_id) else {
            return Ok(());
        };
        let Some(ammo) = ammo_for_weapon(&self.definitions, weapon) else {
            return Ok(());
        };
        let targets: Vec<(Combatant, WorldVector, f64)> = self
            .ai
            .iter()
            .map(|agent| {
                let combatant = Combatant {
                    id: agent.id,
                    team: agent.team,
                    health: agent.health,
                    max_health: agent.max_health,
                    dead: agent.state == crate::systems::AiAgentState::Dead,
                };
                let centre =
                    agent
                        .position
                        .offset_by(WorldVector::new(0.0, ACTOR_CENTRE_HEIGHT, 0.0));

                (combatant, centre, ACTOR_HIT_RADIUS)
            })
            .collect();
        let camera = self.last_camera;
        let outcome = hitscan_fire(
            camera.position,
            camera.direction,
            f64::from(weapon.effective_range),
            weapon,
            ammo,
            &targets,
            world,
        );
        let Some(target_id) = outcome.target else {
            return Ok(());
        };
        let Some(index) = self.ai.iter().position(|agent| agent.id == target_id) else {
            return Ok(());
        };

        if apply_agent_damage(&mut self.ai[index], outcome.damage) {
            let task_id = self.ai[index].soldier_task_id;

            if task_id >= 0 {
                self.flow
                    .set_task_flag("HumanSoldier", task_id, "isDead", true)?;
            }
        }

        Ok(())
    }
}

/// Selects the player primary gun task or first authored weapon cycle entry.
fn initial_weapon<'a>(
    definitions: &'a GameplayDefinitions,
    mission: &igix_mission::MissionData,
) -> Option<&'a WeaponDefinition> {
    let tree = TaskTree::build(&mission.raw_tasks);
    let guns = super::ai_agents::gun_map(mission);
    let primary_gun = mission
        .human_players
        .first()
        .and_then(|player| {
            super::ai_agents::find_primary_gun(&tree, player.header.raw_task_index, &guns)
        })
        .and_then(|gun| {
            definitions
                .weapons
                .iter()
                .find(|weapon| weapon.script_constant.eq_ignore_ascii_case(&gun.weapon_id))
        });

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

/// Finds one loaded weapon by numeric id.
fn weapon_by_id(definitions: &GameplayDefinitions, weapon_id: i32) -> Option<&WeaponDefinition> {
    definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
}

/// Finds the loaded ammunition record matching a weapon calibre.
fn ammo_for_weapon<'a>(
    definitions: &'a GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Option<&'a crate::definitions::AmmoDefinition> {
    definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.calibre_id)
}
