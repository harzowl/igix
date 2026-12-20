//! Player primary weapon runtime and hitscan damage application.

use igix_mission::MissionData;

use crate::definitions::GameplayDefinitions;
use crate::error::GameplayError;
use crate::player::{CollisionWorld, PlayerInput, WeaponHud, WorldVector};
use crate::systems::{
    Combatant, Inventory, WeaponRuntime, apply_agent_damage, hitscan_fire, tick_weapon,
};

use super::GameplaySession;
use super::player_loadout::{ammo_for_weapon, load_player_loadout, reload_context, weapon_by_id};

/// Hit-test radius in metres used for one human AI actor sphere.
const ACTOR_HIT_RADIUS: f64 = 0.6;

/// Vertical centre offset in metres from an agent's feet.
const ACTOR_CENTRE_HEIGHT: f64 = 1.0;

/// Lifetime of one rendered player-shot tracer in 30 Hz ticks.
const SHOT_TRACER_LIFE_TICKS: u32 = 2;

/// Player weapon runtimes, owned loadout, reserve inventory and selection cursors.
#[derive(Debug, Clone)]
pub(super) struct PlayerCombat {
    /// Per-weapon runtime states for all owned weapons in loadout order.
    weapons: Vec<WeaponRuntime>,

    /// Index of the active weapon in `weapons`.
    active_index: Option<usize>,

    /// Shared reserve ammunition inventory keyed by ammo id.
    inventory: Inventory,

    /// Remaining reload ticks before the active magazine refills.
    reload_remaining_ticks: i32,

    /// Category slot whose cursor was last advanced.
    active_category: Option<usize>,

    /// Per-category selection cursors from zero through eight.
    category_cursors: [usize; 9],
}

impl PlayerCombat {
    /// Initializes owned weapon runtimes, mission ammo reserves and limits from data.
    pub(super) fn from_definitions(
        definitions: &GameplayDefinitions,
        mission: &MissionData,
    ) -> Result<Self, GameplayError> {
        let loadout = load_player_loadout(definitions, mission)?;

        Ok(Self {
            weapons: loadout.weapons,
            active_index: loadout.active_index,
            inventory: loadout.inventory,
            reload_remaining_ticks: 0,
            active_category: None,
            category_cursors: [0; 9],
        })
    }

    /// Returns the active weapon runtime state.
    pub(super) fn weapon(&self) -> Option<&WeaponRuntime> {
        self.active_index.and_then(|index| self.weapons.get(index))
    }

    /// Returns the active weapon id when one exists.
    fn active_weapon_id(&self) -> Option<i32> {
        self.weapon().map(|runtime| runtime.weapon_id)
    }

    /// Advances reload, switching and trigger state for one tick.
    fn advance(&mut self, definitions: &GameplayDefinitions, input: &PlayerInput) -> Option<i32> {
        let mut switched = false;

        if let Some(slot) = input.weapon_category {
            switched = self.select_category(definitions, usize::from(slot));
        } else if input.next_weapon {
            switched = self.cycle_weapon(definitions, 1);
        } else if input.previous_weapon {
            switched = self.cycle_weapon(definitions, -1);
        }

        if switched {
            return None;
        }

        let was_reloading = self.reload_remaining_ticks > 0;
        let clip = self.weapon().map_or(0, |runtime| runtime.clip);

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

            if let Some(index) = self.active_index
                && let Some(runtime) = self.weapons.get_mut(index)
            {
                tick_weapon(runtime, false, false);
            }

            return None;
        }

        if input.fire
            && self
                .weapon()
                .is_some_and(|runtime| runtime.clip <= 0 && !runtime.reloading)
            && self.cycle_weapon(definitions, 1)
        {
            return None;
        }

        let index = self.active_index?;
        let runtime = self.weapons.get_mut(index)?;

        if tick_weapon(runtime, input.fire, false) {
            Some(runtime.weapon_id)
        } else {
            None
        }
    }

    /// Starts an authored-duration reload when reserve ammunition exists.
    fn begin_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(index) = self.active_index else {
            return;
        };
        let runtime = &self.weapons[index];

        if runtime.reloading || self.reload_remaining_ticks > 0 {
            return;
        }

        let weapon_id = runtime.weapon_id;
        let clip = runtime.clip;
        let Some((capacity, _, reserve, duration)) =
            reload_context(definitions, weapon_id, &self.inventory)
        else {
            return;
        };

        if capacity <= 0 || clip >= capacity || reserve <= 0 {
            return;
        }

        if let Some(runtime) = self.weapons.get_mut(index) {
            runtime.reloading = true;
        }

        self.reload_remaining_ticks = duration;
    }

    /// Refills the magazine from reserve ammunition when reload finishes.
    fn finish_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(index) = self.active_index else {
            return;
        };
        let runtime = &mut self.weapons[index];

        runtime.reloading = false;

        let weapon_id = runtime.weapon_id;
        let clip = runtime.clip;
        let Some((capacity, ammo_id, reserve, _)) =
            reload_context(definitions, weapon_id, &self.inventory)
        else {
            return;
        };
        let loaded = (capacity - clip).max(0).min(reserve.max(0));

        if loaded > 0 {
            self.inventory.ammo.insert(ammo_id, reserve - loaded);
            runtime.clip += loaded;
        }
    }

    /// Moves forward or backward through owned, selectable cycle entrants.
    fn cycle_weapon(&mut self, definitions: &GameplayDefinitions, direction: i32) -> bool {
        let cycle = &definitions.player.weapon_cycle;
        let count = cycle.len();

        if count == 0 || self.weapons.is_empty() {
            return false;
        }

        let current_id = self.active_weapon_id();
        let current_position =
            current_id.and_then(|weapon_id| cycle.iter().position(|id| *id == weapon_id));

        for step in 0..count {
            let index = if let Some(position) = current_position {
                (position as isize + direction as isize * (step as isize + 1))
                    .rem_euclid(count as isize) as usize
            } else if direction > 0 {
                step
            } else {
                count - 1 - step
            };
            let candidate = cycle[index];

            if Some(candidate) == current_id {
                continue;
            }

            if !self
                .weapons
                .iter()
                .any(|runtime| runtime.weapon_id == candidate)
            {
                continue;
            }

            if !self.weapon_selectable(definitions, candidate) {
                continue;
            }

            self.activate_weapon(candidate);
            self.active_category = None;

            return true;
        }

        false
    }

    /// Selects or cycles one owned weapon in an authored category group.
    fn select_category(&mut self, definitions: &GameplayDefinitions, group: usize) -> bool {
        let Some(category) = definitions.player.categories.get(group) else {
            return false;
        };
        let candidates: Vec<i32> = category
            .weapon_ids
            .iter()
            .copied()
            .filter(|weapon_id| {
                self.weapons
                    .iter()
                    .any(|runtime| runtime.weapon_id == *weapon_id)
                    && self.weapon_selectable(definitions, *weapon_id)
            })
            .collect();

        if candidates.is_empty() {
            return false;
        }

        if self.active_category != Some(group) {
            self.active_category = Some(group);
            self.category_cursors[group] = 0;
        }

        let cursor = self.category_cursors[group] % candidates.len();
        let target = candidates[cursor];

        self.category_cursors[group] = (cursor + 1) % candidates.len();

        if Some(target) == self.active_weapon_id() {
            return false;
        }

        self.activate_weapon(target);

        true
    }

    /// Reports whether one weapon can be selected given its ammo state.
    fn weapon_selectable(&self, definitions: &GameplayDefinitions, weapon_id: i32) -> bool {
        let Some(weapon) = weapon_by_id(definitions, weapon_id) else {
            return false;
        };

        if weapon.selectable_when_empty {
            return true;
        }

        let Some(runtime) = self
            .weapons
            .iter()
            .find(|runtime| runtime.weapon_id == weapon_id)
        else {
            return false;
        };
        let reserve = ammo_for_weapon(definitions, weapon)
            .and_then(|ammo| self.inventory.ammo.get(&ammo.ammo_id).copied())
            .unwrap_or(0);

        runtime.clip.max(0).saturating_add(reserve.max(0)) > 0
    }

    /// Activates one owned weapon runtime and cancels any reload in progress.
    fn activate_weapon(&mut self, weapon_id: i32) {
        let Some(index) = self
            .weapons
            .iter()
            .position(|runtime| runtime.weapon_id == weapon_id)
        else {
            return;
        };

        if let Some(active) = self.active_index
            && let Some(runtime) = self.weapons.get_mut(active)
        {
            runtime.reloading = false;
        }

        self.reload_remaining_ticks = 0;
        self.active_index = Some(index);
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

    /// Returns the active weapon HUD snapshot with loaded name and ammunition.
    #[must_use]
    pub fn player_weapon_hud(&self) -> Option<WeaponHud> {
        let runtime = self.player_combat.weapon()?;
        let weapon = weapon_by_id(&self.definitions, runtime.weapon_id)?;
        let name = if weapon.name.trim().is_empty() {
            weapon.script_constant.clone()
        } else {
            weapon.name.clone()
        };
        let reserve = ammo_for_weapon(&self.definitions, weapon).map(|ammo| {
            self.player_combat
                .inventory
                .ammo
                .get(&ammo.ammo_id)
                .copied()
                .unwrap_or(0)
        });

        Some(WeaponHud {
            name,
            clip: runtime.clip.max(0),
            reserve,
        })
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
