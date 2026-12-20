//! Player primary weapon runtime and hitscan damage application.

use igix_mission::TaskTree;

use crate::definitions::{GameplayDefinitions, WeaponDefinition};
use crate::error::GameplayError;
use crate::player::{CollisionWorld, PlayerInput, WorldVector};
use crate::systems::{
    Combatant, Inventory, WeaponRuntime, apply_agent_damage, hitscan_fire, tick_weapon,
    weapon_runtime,
};

use super::GameplaySession;

/// 30 Hz reference tick rate used to convert authored reload seconds.
const TICKS_PER_SECOND: f64 = 30.0;

/// Hit-test radius in metres used for one human AI actor sphere.
const ACTOR_HIT_RADIUS: f64 = 0.6;

/// Vertical centre offset in metres from an agent's feet.
const ACTOR_CENTRE_HEIGHT: f64 = 1.0;

/// Lifetime of one rendered player-shot tracer in 30 Hz ticks.
const SHOT_TRACER_LIFE_TICKS: u32 = 2;

/// Player weapon runtime, reserve inventory and authored starting weapon.
#[derive(Debug)]
pub(super) struct PlayerCombat {
    /// Active canonical weapon runtime, or `None` when definitions omit one.
    weapon: Option<WeaponRuntime>,

    /// Shared reserve ammunition inventory keyed by ammo id.
    inventory: Inventory,

    /// Remaining reload ticks before the magazine refills.
    reload_remaining_ticks: i32,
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

            if limit.limit > 0 {
                inventory.add_ammo(limit.key, limit.limit);
            }
        }

        let weapon = initial_weapon(definitions, mission);

        Self {
            weapon: weapon.map(weapon_runtime),
            inventory,
            reload_remaining_ticks: 0,
        }
    }

    /// Returns the active weapon runtime state.
    pub(super) fn weapon(&self) -> Option<&WeaponRuntime> {
        self.weapon.as_ref()
    }

    /// Advances reload, switching and trigger state for one tick.
    fn advance(&mut self, definitions: &GameplayDefinitions, input: &PlayerInput) -> Option<i32> {
        if input.next_weapon {
            self.switch_to_next(definitions);
        }

        let was_reloading = self.reload_remaining_ticks > 0;
        let clip = self.weapon.as_ref().map_or(0, |runtime| runtime.clip);

        if input.reload || (!was_reloading && input.fire && clip <= 0) {
            self.begin_reload(definitions);
        }

        if self.reload_remaining_ticks > 0 {
            if was_reloading {
                self.reload_remaining_ticks -= 1;

                if self.reload_remaining_ticks == 0 {
                    self.finish_reload(definitions);
                }
            }

            if let Some(runtime) = self.weapon.as_mut() {
                tick_weapon(runtime, false, false);
            }

            return None;
        }

        let runtime = self.weapon.as_mut()?;

        if tick_weapon(runtime, input.fire, false) {
            Some(runtime.weapon_id)
        } else {
            None
        }
    }

    /// Starts an authored-duration reload when reserve ammunition exists.
    fn begin_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(runtime) = self.weapon.as_ref() else {
            return;
        };

        if runtime.reloading || self.reload_remaining_ticks > 0 {
            return;
        }

        let Some((capacity, _, reserve, duration)) =
            reload_context(definitions, runtime.weapon_id, &self.inventory)
        else {
            return;
        };

        if capacity <= 0 || runtime.clip >= capacity || reserve <= 0 {
            return;
        }

        if let Some(runtime) = self.weapon.as_mut() {
            runtime.reloading = true;
        }

        self.reload_remaining_ticks = duration;
    }

    /// Refills the magazine from reserve ammunition when reload finishes.
    fn finish_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(runtime) = self.weapon.as_mut() else {
            return;
        };

        runtime.reloading = false;

        let Some((capacity, ammo_id, reserve, _)) =
            reload_context(definitions, runtime.weapon_id, &self.inventory)
        else {
            return;
        };
        let loaded = (capacity - runtime.clip).max(0).min(reserve.max(0));

        if loaded > 0 {
            self.inventory.ammo.insert(ammo_id, reserve - loaded);
            runtime.clip += loaded;
        }
    }

    /// Switches to the next loaded entry in the authored weapon cycle.
    fn switch_to_next(&mut self, definitions: &GameplayDefinitions) {
        let cycle = &definitions.player.weapon_cycle;

        if cycle.is_empty() {
            return;
        }

        let current_id = self.weapon.as_ref().map(|runtime| runtime.weapon_id);
        let start = current_id
            .and_then(|weapon_id| cycle.iter().position(|id| *id == weapon_id))
            .map_or(0, |index| index + 1);

        for offset in 0..cycle.len() {
            let candidate = cycle[(start + offset) % cycle.len()];

            if Some(candidate) == current_id {
                continue;
            }

            if let Some(weapon) = weapon_by_id(definitions, candidate) {
                self.weapon = Some(weapon_runtime(weapon));
                self.reload_remaining_ticks = 0;

                return;
            }
        }
    }
}

/// Resolves capacity, ammo id, reserve count and reload ticks for one weapon.
fn reload_context(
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
        input: &PlayerInput,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let Some(weapon_id) = self.player_combat.advance(&self.definitions, input) else {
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
            .filter(|agent| agent.state != crate::systems::AiAgentState::Dead)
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

        self.effects
            .spawn_tracer(camera.position, outcome.point, SHOT_TRACER_LIFE_TICKS);

        let Some(target_id) = outcome.target else {
            if outcome.world_hit {
                self.effects.spawn_impact(outcome.point, false);
            }

            return Ok(());
        };
        let Some(index) = self.ai.iter().position(|agent| agent.id == target_id) else {
            return Ok(());
        };
        let killed = apply_agent_damage(&mut self.ai[index], outcome.damage);

        self.effects.spawn_impact(outcome.point, killed);

        if killed {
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
            igix_mission::find_primary_gun(&tree, player.header.raw_task_index, &guns)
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
