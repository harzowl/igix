//! Shared data-driven weapon, inventory, hitscan and damage runtime.

use std::collections::BTreeMap;

use crate::definitions::{MaterialDefinition, WeaponDefinition};
use crate::player::{CollisionWorld, WorldVector};

/// Logical 30 Hz firing cadence example.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponRuntime {
    /// Weapon definition id.
    pub weapon_id: i32,

    /// Rounds currently loaded in the magazine; negative values mean unlimited.
    pub clip: i32,

    /// Remaining burst rounds.
    pub burst: i32,

    /// Ticks until the next shot is ready.
    pub cooldown_ticks: i32,

    /// Rounds fired since the last reload/switch.
    pub shots_fired: u32,

    /// Cadence in 30 Hz ticks per shot.
    pub shot_interval_ticks: i32,

    /// Whether a reload is in progress.
    pub reloading: bool,
}

/// Ammunition storage table keyed by ammo id or calibre.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    /// Reserve ammo counts keyed by ammo id.
    pub ammo: BTreeMap<i32, i32>,

    /// Maximum reserve limits keyed by ammo id, or `-1` unlimited.
    pub limits: BTreeMap<i32, i32>,
}

impl Inventory {
    /// Adds reserve ammo and clamps it to the configured limit.
    pub fn add_ammo(&mut self, ammo_id: i32, amount: i32) {
        let limit = self.limits.get(&ammo_id).copied().unwrap_or(-1);
        let next = self
            .ammo
            .get(&ammo_id)
            .copied()
            .unwrap_or(0)
            .saturating_add(amount);
        let value = if limit >= 0 {
            next.clamp(0, limit)
        } else {
            next.max(0)
        };

        self.ammo.insert(ammo_id, value);
    }

    /// Consumes one reserve round when available.
    pub fn take_round(&mut self, ammo_id: i32) -> bool {
        let current = self.ammo.get(&ammo_id).copied().unwrap_or(0);

        if current <= 0 {
            return false;
        }

        self.ammo.insert(ammo_id, current - 1);

        true
    }
}

/// One combat-capable actor with health and team state.
#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    /// Stable actor id.
    pub id: i32,

    /// Team identifier for friendly/enemy filtering.
    pub team: i32,

    /// Remaining health in damage units.
    pub health: f32,

    /// Maximum health in damage units.
    pub max_health: f32,

    /// Whether the actor is dead.
    pub dead: bool,
}

/// One actor hit sphere tested by ray-based hitscan queries.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorTarget {
    /// Combatant state applied when this actor is hit.
    pub combatant: Combatant,

    /// Actor sphere centre in gameplay world coordinates.
    pub center: WorldVector,

    /// Actor hit sphere radius in metres.
    pub radius: f64,
}

/// Loaded actor model bounds expressed relative to the gameplay agent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorCollisionBounds {
    /// Offset from the agent's authored position to the loaded model bounds centre.
    pub center_offset: WorldVector,

    /// Radius enclosing the loaded model bounds in metres.
    pub radius: f64,
}

/// Nearest actor-sourced hit resolved along one hitscan ray.
struct NearestActorHit {
    /// Ray projection distance to the actor sphere in metres.
    distance: f64,

    /// Stable actor id of the intersected target.
    target_id: i32,

    /// Weapon damage before material response scaling.
    damage: f32,
}

/// Result of one hitscan query.
#[derive(Debug, Clone, PartialEq)]
pub struct HitOutcome {
    /// Target actor id when hit.
    pub target: Option<i32>,

    /// Resolved surface material table index when the hit matched a loaded material.
    pub material_index: Option<usize>,

    /// Resolved surface material name when the hit matched a loaded material.
    pub material_name: Option<String>,

    /// Distance to hit in metres.
    pub distance: f64,

    /// Whether the ray penetrated the struck surface according to authored material response.
    pub penetrated: bool,

    /// Authored ricochet chance computed for this surface angle.
    pub ricochet_chance: f32,

    /// Whether the sampled ricochet roll selected a ricochet.
    pub ricochets: bool,

    /// Damage applied after weapon and material rules.
    pub damage: f32,

    /// Whether the ray struck world geometry before any target.
    pub world_hit: bool,

    /// World-space endpoint of the fired ray or actor impact.
    pub point: WorldVector,

    /// World-space surface normal of the hit, when available.
    pub normal: WorldVector,

    /// Normalized ray direction in world space.
    pub direction: WorldVector,
}

impl WeaponRuntime {
    /// Builds runtime state for one canonical weapon definition.
    #[must_use]
    pub fn for_weapon(weapon: &WeaponDefinition) -> Self {
        let rpm = weapon.ballistics.rounds_per_minute.max(1);
        let ticks = ((60.0 / f64::from(rpm)) * 30.0).round().max(1.0) as i32;

        Self {
            weapon_id: weapon.identity.weapon_id,
            clip: weapon.ballistics.rounds_per_clip,
            burst: weapon.ballistics.max_rounds_per_burst.max(1),
            cooldown_ticks: 0,
            shots_fired: 0,
            shot_interval_ticks: ticks,
            reloading: false,
        }
    }

    /// Advances one weapon tick and returns whether a round can fire now.
    pub fn tick(&mut self, trigger: bool, reload: bool) -> bool {
        if self.cooldown_ticks > 0 {
            self.cooldown_ticks -= 1;
        }

        if reload {
            self.reloading = true;
        }

        if !trigger
            || self.reloading
            || self.cooldown_ticks > 0
            || self.clip == 0
            || self.burst <= 0
        {
            return false;
        }

        if self.clip > 0 {
            self.clip -= 1;
        }

        self.burst = (self.burst - 1).max(0);
        self.shots_fired += 1;
        self.cooldown_ticks = self.shot_interval_ticks;

        true
    }
}

impl Combatant {
    /// Applies damage to a combatant and returns whether it died.
    pub fn apply_damage(&mut self, damage: f32) -> bool {
        if self.dead {
            return true;
        }

        self.health = (self.health - damage.max(0.0)).max(0.0);

        if self.health <= 0.0 {
            self.dead = true;
        }

        self.dead
    }
}

/// Finds the nearest actor sphere intersected within one ray range.
fn nearest_actor_hit(
    origin: WorldVector,
    direction: WorldVector,
    range: f64,
    weapon: &WeaponDefinition,
    targets: &[ActorTarget],
) -> Option<NearestActorHit> {
    let mut nearest: Option<NearestActorHit> = None;

    for target in targets {
        let offset = target.center.minus(origin);
        let projection = offset.x * direction.x + offset.y * direction.y + offset.z * direction.z;

        if projection < 0.0 || projection > range {
            continue;
        }

        let closest = origin.offset_by(direction.scale(projection));

        if target.center.minus(closest).length() <= target.radius {
            // Each pellet is queried separately by the firing caller; multiply
            // by `Bullets/Round` at the caller's pellet loop, not per ray.
            let amount = weapon.identity.damage_factor;

            nearest = Some(NearestActorHit {
                distance: projection,
                target_id: target.combatant.id,
                damage: amount,
            });
        }
    }

    nearest
}

#[bon::bon]
impl HitOutcome {
    /// Fires one hitscan ray against actor spheres and world triangles.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn fire(
        origin: WorldVector,
        direction: WorldVector,
        range: f64,
        weapon: &WeaponDefinition,
        targets: &[ActorTarget],
        world: &CollisionWorld,
        materials: &[MaterialDefinition],

        #[builder(default = 0.0)] penetration_roll: f64,

        #[builder(default = 1.0)] ricochet_roll: f64,
    ) -> Self {
        let direction = direction.normalized();
        let mut best_distance = range;
        let mut best_target: Option<(i32, f32)> = None;
        let mut best_material: Option<&MaterialDefinition> = None;
        let mut normal = direction.scale(-1.0);

        if let Some(hit) = nearest_actor_hit(origin, direction, best_distance, weapon, targets) {
            best_distance = hit.distance;
            best_target = Some((hit.target_id, hit.damage));
        }

        let ray_end = origin.offset_by(direction.scale(best_distance.min(range)));
        let mut world_hit = false;

        if let Some(hit) = world.segment_hit(origin, ray_end)
            && hit.distance <= best_distance
        {
            best_distance = hit.distance;
            best_target = None;
            normal = hit.normal;
            best_material = usize::try_from(hit.material)
                .ok()
                .and_then(|index| materials.iter().find(|material| material.index == index));
            world_hit = true;
        }

        let base_damage = best_target.as_ref().map_or(0.0, |(_, amount)| *amount);
        let damage = base_damage;
        let ricochet_chance = best_material.map_or(0.0, |material| {
            let reversed = direction.scale(-1.0);
            let alignment = reversed.dot(normal).clamp(-1.0, 1.0);
            let angle = alignment.acos() as f32;

            material.ricochet_chance(angle, false)
        });
        let ricochets = ricochet_chance > 0.0 && ricochet_roll < f64::from(ricochet_chance);
        let penetrated = !ricochets
            && best_material.is_some_and(|material| {
                material.penetrated_with_roll(weapon.identity.penetration_power, penetration_roll)
            });
        let point = origin.offset_by(direction.scale(best_distance.min(range)));

        Self {
            target: best_target.map(|(id, _)| id),
            material_index: best_material.map(|material| material.index),
            material_name: best_material.map(|material| material.game_material.spec.name.clone()),
            distance: best_distance,
            penetrated,
            ricochet_chance,
            ricochets,
            damage,
            world_hit,
            point,
            normal,
            direction,
        }
    }
}
