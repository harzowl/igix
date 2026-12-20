//! Player weapon projectile-family dispatch and hit application.

use crate::definitions::WeaponDefinition;
use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{Combatant, HitOutcome, apply_agent_damage, hitscan_fire};

use super::GameplaySession;
use super::combat::weapon_real_extra;
use super::player_loadout::weapon_by_id;

/// Hit-test radius in metres used for one human AI actor sphere.
const ACTOR_HIT_RADIUS: f64 = 0.6;

/// Vertical centre offset in metres from an agent's feet.
const ACTOR_CENTRE_HEIGHT: f64 = 1.0;

/// Lifetime of one rendered player-shot tracer in 30 Hz ticks.
const SHOT_TRACER_LIFE_TICKS: u32 = 2;

/// Engine weapon type code for medipack use actions.
const WEAPON_TYPE_MEDIPACK: i32 = 6;

/// Authored knife stab trace yaw offsets in degrees.
const KNIFE_STAB_ANGLES_DEGREES: [f64; 3] = [-15.0, -5.0, 5.0];

/// Action family selected by one weapon's authored projectile task type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlayerFireKind {
    /// Instant hitscan shot with tracer and impact feedback.
    Hitscan,

    /// Angled close-combat stab traces with impact feedback.
    Melee,

    /// Thrown ballistics grenade-family projectile.
    Grenade,

    /// Medipack health restore action.
    Medipack,

    /// Armed proximity mine placement action.
    Mine,

    /// Direct-flight missile launch action.
    Missile,
}

/// Reports whether the player weapon has a supported scripted firing path.
pub(super) fn weapon_fire_supported(weapon: &WeaponDefinition) -> bool {
    weapon_fire_kind(weapon).is_some()
}

/// Selects the player firing action from loaded projectile task metadata.
pub(super) fn weapon_fire_kind(weapon: &WeaponDefinition) -> Option<PlayerFireKind> {
    if let Some(task) = weapon.projectile_task_type.name() {
        if task.eq_ignore_ascii_case("TASKTYPE_GUNSHOT") {
            return Some(PlayerFireKind::Hitscan);
        }

        if task.eq_ignore_ascii_case("TASKTYPE_KNIFESTAB") {
            return Some(PlayerFireKind::Melee);
        }

        if task.eq_ignore_ascii_case("TASKTYPE_GRENADE") {
            return Some(PlayerFireKind::Grenade);
        }

        if task.eq_ignore_ascii_case("TASKTYPE_MINE") {
            return Some(PlayerFireKind::Mine);
        }

        if task.eq_ignore_ascii_case("TASKTYPE_MISSILE") {
            return Some(PlayerFireKind::Missile);
        }
    }

    (weapon.weapon_type == WEAPON_TYPE_MEDIPACK).then_some(PlayerFireKind::Medipack)
}

impl GameplaySession {
    /// Advances player primary fire from the loaded weapon definition.
    pub(super) fn advance_player_weapon(
        &mut self,
        input: &crate::player::PlayerInput,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let Some(weapon_id) = self.player_combat.advance(&self.definitions, input) else {
            return Ok(());
        };
        let Some(weapon) = weapon_by_id(&self.definitions, weapon_id).cloned() else {
            return Ok(());
        };
        let Some(kind) = weapon_fire_kind(&weapon) else {
            return Ok(());
        };

        match kind {
            PlayerFireKind::Hitscan => self.fire_player_rays(&weapon, world, &[0.0], true),
            PlayerFireKind::Melee => {
                self.fire_player_rays(&weapon, world, &KNIFE_STAB_ANGLES_DEGREES, false)
            }
            PlayerFireKind::Grenade => {
                self.launch_player_grenade(&weapon);

                Ok(())
            }
            PlayerFireKind::Medipack => {
                self.fire_player_medipack(&weapon);

                Ok(())
            }
            PlayerFireKind::Mine => {
                self.launch_player_mine(&weapon);

                Ok(())
            }
            PlayerFireKind::Missile => {
                self.launch_player_missile(&weapon);

                Ok(())
            }
        }
    }

    /// Fires authored player ray traces and applies hit feedback and damage.
    fn fire_player_rays(
        &mut self,
        weapon: &WeaponDefinition,
        world: &CollisionWorld,
        angles_degrees: &[f64],
        tracer: bool,
    ) -> Result<(), GameplayError> {
        let targets = self.player_hitscan_targets();
        let camera = self.last_camera;
        let range = f64::from(weapon.effective_range);
        let mut best: Option<HitOutcome> = None;

        for degrees in angles_degrees {
            let direction = rotate_y(camera.direction, degrees.to_radians());
            let outcome = hitscan_fire(camera.position, direction, range, weapon, &targets, world);

            if outcome.target.is_none() && !outcome.world_hit {
                continue;
            }

            if best
                .as_ref()
                .is_none_or(|current| outcome.distance < current.distance)
            {
                best = Some(outcome);
            }
        }

        let Some(outcome) = best else {
            if tracer {
                let degrees = angles_degrees.first().copied().unwrap_or(0.0);
                let direction = rotate_y(camera.direction, degrees.to_radians());
                let end = camera.position.offset_by(direction.scale(range));

                self.effects
                    .spawn_tracer(camera.position, end, SHOT_TRACER_LIFE_TICKS);
            }

            return Ok(());
        };
        let tracer_origin = tracer.then_some(camera.position);

        self.apply_player_hit(outcome, tracer_origin)
    }

    /// Restores player health from the medipack's authored per-round factor.
    fn fire_player_medipack(&mut self, weapon: &WeaponDefinition) {
        let factor = weapon_real_extra(
            Some(weapon),
            "Factor of human max damage to add for each round",
        )
        .unwrap_or(0.0);

        self.player.heal_fraction(factor);
    }

    /// Builds living AI actor hit spheres for player ray queries.
    fn player_hitscan_targets(&self) -> Vec<(Combatant, WorldVector, f64)> {
        self.ai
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
            .collect()
    }

    /// Applies one player hit outcome to effects, AI health and soldier task state.
    fn apply_player_hit(
        &mut self,
        outcome: HitOutcome,
        tracer_origin: Option<WorldVector>,
    ) -> Result<(), GameplayError> {
        if let Some(origin) = tracer_origin {
            self.effects
                .spawn_tracer(origin, outcome.point, SHOT_TRACER_LIFE_TICKS);
        }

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

/// Rotates one direction around the vertical axis by an authored yaw angle.
fn rotate_y(direction: WorldVector, radians: f64) -> WorldVector {
    let (sin, cos) = radians.sin_cos();

    WorldVector::new(
        direction.x * cos + direction.z * sin,
        direction.y,
        -direction.x * sin + direction.z * cos,
    )
}
