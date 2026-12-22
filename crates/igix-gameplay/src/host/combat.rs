//! Authored AI weapon damage application against the player.

use crate::DataValue;
use crate::definitions::{
    GameplayDefinitions, PhysicsObjectDefinition, WeaponDefinition, WeaponExtra,
};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::systems::{ExplosionConfig, GrenadePhysics, blast_damage_at, deterministic_unit};

use super::GameplaySession;

/// Engine fallback fireball budget for procedural weapon explosions with no authored fireball count.
pub(super) const ENGINE_WEAPON_EXPLOSION_FIREBALLS: u32 = 1;

/// Engine fallback fragment budget for a proximity mine without an authored fragment count.
pub(super) const ENGINE_MINE_FRAGMENTS_FALLBACK: u32 = 2;

/// Engine fallback explosion radius in metres for a direct missile weapon.
///
/// Shipped missile weapon extras and physics payloads carry no blast-radius
/// field, so this explicitly labelled engine fallback remains until an
/// evidence-backed mapping or playtest confirmation exists.
pub(super) const ENGINE_MISSILE_EXPLOSION_RADIUS_FALLBACK: f64 = 5.0;

/// Engine fallback fragment budget for a direct missile explosion.
pub(super) const ENGINE_MISSILE_FRAGMENTS_FALLBACK: u32 = 4;

/// Authored grenade explosion profile read from loaded weapon extras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GrenadeBlast {
    /// Explosion radius in metres.
    pub(super) radius: f64,

    /// Linear falloff distance beyond the radius in metres.
    pub(super) falloff: f64,

    /// Explosion damage factor.
    pub(super) damage_factor: f32,

    /// Authored explosion fragment count from the physics definition.
    pub(super) fragments: u32,
}

impl GrenadeBlast {
    /// Builds one effect-runtime explosion configuration from a weapon blast profile.
    pub(super) fn engine_explosion_config(&self) -> ExplosionConfig {
        ExplosionConfig {
            tuning: crate::flow::types_effects::ExplosionTuning {
                radius: self.radius as f32,
                falloff_radius: self.falloff as f32,
                damage_scale: self.damage_factor,
                sound_name: String::new(),
                fragments: self.fragments,
                fireballs: ENGINE_WEAPON_EXPLOSION_FIREBALLS,
            },
        }
    }

    /// Computes one grenade blast's player damage with falloff and AI damage scale.
    pub(super) fn damage(&self, damage_scale: f32, distance: f64) -> f32 {
        blast_damage_at(
            distance,
            self.radius,
            self.falloff,
            self.damage_factor * damage_scale.max(0.0),
        )
    }
}

impl GameplayDefinitions {
    /// Resolves the loaded grenade blast profile.
    pub(super) fn grenade_blast(&self) -> Result<GrenadeBlast, GameplayError> {
        let weapon = grenade_weapon(self)?;

        self.grenade_blast_for_weapon(weapon)
    }

    /// Resolves one grenade-family weapon's authored explosion profile.
    pub(super) fn grenade_blast_for_weapon(
        &self,
        weapon: &WeaponDefinition,
    ) -> Result<GrenadeBlast, GameplayError> {
        let physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;
        let fragments = physics_fragments(Some(physics)).ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                "grenade physics definition is missing a positive fragment count",
            )
        })?;

        Ok(GrenadeBlast {
            radius: f64::from(required_weapon_real_extra(
                weapon,
                "Grenade - Explosion radius (meters)",
            )?),
            falloff: f64::from(required_weapon_real_extra(
                weapon,
                "Grenade - Explosion falloff (meters)",
            )?),
            damage_factor: required_weapon_real_extra(weapon, "Grenade - Explosion damage factor")?,
            fragments,
        })
    }

    /// Resolves loaded grenade physics dimensions, bounce count and rest threshold.
    pub(super) fn grenade_physics(&self) -> Result<GrenadePhysics, GameplayError> {
        let weapon = grenade_weapon(self)?;

        self.grenade_physics_for_weapon(weapon)
    }

    /// Resolves loaded physics parameters for one grenade-family weapon.
    pub(super) fn grenade_physics_for_weapon(
        &self,
        weapon: &WeaponDefinition,
    ) -> Result<GrenadePhysics, GameplayError> {
        let physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;
        let mut resolved = GrenadePhysics::default();
        let radius = physics
            .spec
            .secondary_tuning
            .max(physics.spec.tertiary_tuning)
            .max(physics.spec.quaternary_tuning)
            .max(0.0)
            * 0.5;

        resolved.mass = f64::from(physics.spec.primary_tuning.max(0.0));
        resolved.radius = f64::from(radius);
        resolved.max_bounces = physics.spec.penultimate_tuning.max(1.0).round() as u32;
        resolved.sleep_speed = f64::from(physics.spec.final_tuning.max(0.0));

        Ok(resolved)
    }

    /// Resolves the authored grenade detonation mode for one weapon.
    pub(super) fn grenade_explosion_mode(
        &self,
        weapon: &WeaponDefinition,
    ) -> Result<crate::definitions::physics::GrenadeExplosionMode, GameplayError> {
        let physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;
        let payload = physics.effect_payload();

        payload.grenade_explosion_mode().ok_or_else(|| {
            let reason = match payload.explosion_mode.as_deref() {
                Some(mode) => format!("unsupported grenade explosion mode '{mode}'"),
                None => "grenade physics definition is missing an authored explosion mode payload"
                    .to_owned(),
            };

            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                reason,
            )
        })
    }
}

/// Builds one missing-physics diagnostic for a grenade-family weapon.
fn missing_grenade_physics(weapon: &WeaponDefinition) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::UnknownDefinition,
        weapon.identity.script_constant.as_str(),
        format!(
            "missing TASKTYPE_GRENADE physics definition for model '{}'",
            weapon.presentation.gun_model.trim()
        ),
    )
}

/// Resolves the loaded grenade-family weapon definition.
fn grenade_weapon(definitions: &GameplayDefinitions) -> Result<&WeaponDefinition, GameplayError> {
    weapon_by_constant(definitions, "WEAPON_ID_GRENADE").ok_or_else(|| {
        GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            "weapon definitions",
            "missing WEAPON_ID_GRENADE definition",
        )
    })
}

/// Finds the loaded physics definition matching one grenade weapon model.
fn grenade_physics_object<'a>(
    definitions: &'a GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Option<&'a PhysicsObjectDefinition> {
    let model = weapon.presentation.gun_model.trim();

    definitions.physics_objects.iter().find(|definition| {
        matches!(
            &definition.task_type,
            DataValue::Symbol { name } if name.eq_ignore_ascii_case("TASKTYPE_GRENADE")
        ) && definition.spec.model.eq_ignore_ascii_case(model)
    })
}

/// Finds one loaded weapon by authored script constant.
fn weapon_by_constant<'a>(
    definitions: &'a GameplayDefinitions,
    script_constant: &str,
) -> Option<&'a WeaponDefinition> {
    definitions.weapons.iter().find(|weapon| {
        weapon
            .identity
            .script_constant
            .trim()
            .eq_ignore_ascii_case(script_constant)
    })
}

/// Reads the first positive integer payload entry as the authored fragment count.
fn physics_fragments(physics: Option<&PhysicsObjectDefinition>) -> Option<u32> {
    let value = physics?.spec.payload.first()?.as_i32()?;

    u32::try_from(value).ok().filter(|count| *count > 0)
}

/// Reads one named real TagItem extra from a weapon definition.
pub(super) fn weapon_real_extra(weapon: Option<&WeaponDefinition>, name: &str) -> Option<f32> {
    weapon?
        .presentation
        .extras
        .iter()
        .find_map(|extra| match extra {
            WeaponExtra::Real { name: key, value } if key.eq_ignore_ascii_case(name) => {
                Some(*value)
            }
            _ => None,
        })
}

/// Reads one required named real TagItem extra or fails closed.
pub(super) fn required_weapon_real_extra(
    weapon: &WeaponDefinition,
    name: &str,
) -> Result<f32, GameplayError> {
    weapon_real_extra(Some(weapon), name).ok_or_else(|| {
        GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            weapon.identity.script_constant.as_str(),
            format!("weapon definition is missing required '{name}' extra"),
        )
    })
}

/// Returns loaded knife effective range in metres for close-combat actions.
fn knife_range(definitions: &GameplayDefinitions) -> Result<f64, GameplayError> {
    let weapon = weapon_by_constant(definitions, "WEAPON_ID_KNIFE").ok_or_else(|| {
        GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            "weapon definitions",
            "missing WEAPON_ID_KNIFE definition",
        )
    })?;

    Ok(f64::from(weapon.presentation.effective_range.max(0.0)))
}

impl GameplaySession {
    /// Resolves one AI shot's player damage from the loaded weapon and profile.
    pub(super) fn ai_shot_damage(
        &self,
        agent_index: usize,
        distance: f64,
        tick: u64,
    ) -> Result<f32, GameplayError> {
        let Some(agent) = self.state.dynamic_state.ai.get(agent_index) else {
            return Ok(0.0);
        };
        let Some(weapon_id) = agent.combat.weapon_state.weapon_id else {
            return Ok(0.0);
        };
        let Some(config) = agent.combat.weapon_state.config else {
            return Ok(0.0);
        };
        let Some(weapon) = self
            .session_definitions
            .definitions
            .weapons
            .iter()
            .find(|weapon| weapon.identity.weapon_id == weapon_id)
        else {
            return Ok(0.0);
        };
        let knife_range = knife_range(&self.session_definitions.definitions)?;
        let close_roll = deterministic_unit(agent.core.id as u32, tick as u32, 0xC105);
        let close_damage = config.close_combat_damage_at(distance, knife_range, close_roll);

        if close_damage > 0.0 {
            return Ok(close_damage);
        }

        let max_range = f64::from(weapon.presentation.effective_range).max(1.0);
        let hit_probability = config.hit_probability_at(distance, max_range);
        let roll = deterministic_unit(
            agent.core.id as u32,
            tick as u32,
            agent.combat.ai_combat_shot.shot_sequence,
        );

        if roll > hit_probability {
            return Ok(0.0);
        }

        Ok((weapon.identity.damage_factor * config.ai_combat_core.damage_scale).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_test_support::corpus_root;

    use crate::player::WorldVector;

    use super::GameplaySession;

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_grenade_physics_consumes_primary_tuning_mass() {
        let root = DataRoot::open(corpus_root()).expect("load corpus root");
        let definitions =
            crate::definitions::GameplayDefinitions::load(&root).expect("load definitions");
        let physics = definitions.grenade_physics().expect("grenade physics");

        assert!((physics.mass - 0.3).abs() < 1.0e-6);
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn ai_shot_damage_fails_closed_without_knife_definition() {
        let root = DataRoot::open(corpus_root()).expect("load corpus root");
        let level = MissionPath::parse("location0/level1").expect("level path");
        let spawn = WorldVector::ZERO;
        let mut session = GameplaySession::builder()
            .root(&root)
            .mission_path(&level)
            .spawn_position(spawn)
            .spawn_yaw(0.0)
            .build()
            .expect("load session");
        let index = (0..session.state.dynamic_state.ai.len())
            .find(|index| {
                let combat = &session.state.dynamic_state.ai[*index].combat;

                combat.weapon_state.config.is_some() && combat.weapon_state.weapon_id.is_some()
            })
            .expect("configured armed AI agent");

        session
            .session_definitions
            .definitions
            .weapons
            .retain(|weapon| {
                !weapon
                    .identity
                    .script_constant
                    .eq_ignore_ascii_case("WEAPON_ID_KNIFE")
            });

        let error = session
            .ai_shot_damage(index, 1.0, 1)
            .expect_err("missing knife must fail");

        assert_eq!(error.kind(), crate::GameplayErrorKind::UnknownDefinition);
        assert!(
            error.reason().contains("WEAPON_ID_KNIFE"),
            "{}",
            error.reason()
        );
    }
}
