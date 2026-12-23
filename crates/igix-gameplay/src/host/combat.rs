//! Authored AI weapon damage application against the player.

use std::collections::BTreeMap;

use crate::DataValue;
use crate::definitions::{
    GameplayDefinitions, PhysicsObjectDefinition, WeaponDefinition, WeaponExtra,
};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;
use crate::systems::{
    ExplosionConfig, GrenadeContactPoint, GrenadePhysics, blast_damage_at, deterministic_unit,
};

use super::GameplaySession;

/// Recovered engine fragment and fireball budgets for one weapon explosion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExplosionBudget {
    /// Number of 3D explosion fragments.
    pub fragments: u32,

    /// Number of fireball cards.
    pub fireballs: u32,
}

/// Recovered engine budget for thrown normal-grenade explosions.
///
/// `OnGrenadeUpdate` passes 3 fragments and 1 fireball to
/// `CreateRandomizedExplosion0Task` when a normal grenade detonates.
pub(super) const ENGINE_GRENADE_BLAST: ExplosionBudget = ExplosionBudget {
    fragments: 3,
    fireballs: 1,
};

/// Recovered engine budget for proximity-mine explosions.
///
/// `InitializeMineTask` and `SpawnMineTask` configure the Mine visual record
/// with 5 fragments and 1 fireball before `TriggerExplodeObjectExplosion`.
pub(super) const ENGINE_MINE_BLAST: ExplosionBudget = ExplosionBudget {
    fragments: 5,
    fireballs: 1,
};

/// Recovered engine explosion radius for a direct missile in metres.
///
/// `UpdateMissileTask` passes `10240.0` raw units (`2.5` m at 4096 raw
/// units/metre) as the Explosion0 radius before detonation.
pub(super) const ENGINE_MISSILE_EXPLOSION_RADIUS_METRES: f64 = 10240.0 / 4096.0;

/// Recovered engine explosion falloff radius for a direct missile in metres.
///
/// `UpdateMissileTask` passes `7168.0` raw units (`1.75` m) as the
/// Explosion0 falloff radius.
pub(super) const ENGINE_MISSILE_EXPLOSION_FALLOFF_METRES: f64 = 7168.0 / 4096.0;

/// Recovered engine budget for a direct missile explosion.
///
/// `UpdateMissileTask` passes `10` fragments and `5` fireballs to the
/// Explosion0 constructor.
pub(super) const ENGINE_MISSILE_BLAST: ExplosionBudget = ExplosionBudget {
    fragments: 10,
    fireballs: 5,
};

/// Authored grenade explosion profile read from loaded weapon extras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GrenadeBlast {
    /// Explosion radius in metres.
    pub(super) radius: f64,

    /// Linear falloff distance beyond the radius in metres.
    pub(super) falloff: f64,

    /// Explosion damage factor.
    pub(super) damage_factor: f32,

    /// Explosion fragment count from the recovered executable or authoring data.
    pub(super) fragments: u32,

    /// Explosion fireball count from the recovered executable or authoring data.
    pub(super) fireballs: u32,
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
                fireballs: self.fireballs,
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
        let _physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;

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
            fragments: ENGINE_GRENADE_BLAST.fragments,
            fireballs: ENGINE_GRENADE_BLAST.fireballs,
        })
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

        let raw_speed_to_metres =
            crate::systems::ai_grenade::ENGINE_RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND;

        resolved.mass = f64::from(physics.spec.primary_tuning.max(0.0));
        resolved.radius = f64::from(radius);
        resolved.rest_speed_threshold =
            f64::from(physics.spec.penultimate_tuning.max(0.0)) * raw_speed_to_metres;
        resolved.rest_energy_threshold = f64::from(physics.spec.final_tuning.max(0.0))
            * raw_speed_to_metres
            * raw_speed_to_metres;
        resolved.dimensions = crate::systems::GrenadeBoxDimensions {
            x: f64::from(physics.spec.secondary_tuning.max(0.0)),
            y: f64::from(physics.spec.quaternary_tuning.max(0.0)),
            z: f64::from(physics.spec.tertiary_tuning.max(0.0)),
        };

        Ok(resolved)
    }

    /// Resolves loaded model magic-vertex contact points for one grenade physics definition.
    pub(super) fn grenade_contact_points_for_weapon(
        &self,
        weapon: &WeaponDefinition,
        model_magic_vertices: &BTreeMap<String, Vec<WorldVector>>,
    ) -> Result<Vec<GrenadeContactPoint>, GameplayError> {
        let physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;
        let model = physics.spec.model.trim();

        if physics.spec.bones.is_empty() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                format!("grenade physics definition '{model}' has no authored contact points"),
            ));
        }

        let Some(points) = model_magic_vertices.get(model) else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                format!(
                    "grenade physics model '{model}' has no loaded model magic vertices for its contact points"
                ),
            ));
        };
        let mut contacts = Vec::with_capacity(physics.spec.bones.len());

        for (index, bone) in physics.spec.bones.iter().enumerate() {
            let vertex = usize::try_from(bone.kind)
                .ok()
                .and_then(|kind| points.get(kind))
                .ok_or_else(|| {
                    GameplayError::without_offset(
                        GameplayErrorKind::InvalidValue,
                        weapon.identity.script_constant.as_str(),
                        format!(
                            "grenade physics definition '{model}' contact point {index} references missing model magic vertex {}",
                            bone.kind
                        ),
                    )
                })?;

            if !bone.x.is_finite() || !bone.z.is_finite() {
                return Err(GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    weapon.identity.script_constant.as_str(),
                    format!(
                        "grenade physics definition '{model}' contact point {index} has non-finite restitution/friction"
                    ),
                ));
            }

            contacts.push(GrenadeContactPoint {
                local_position: *vertex,
                restitution: bone.x,
                friction: bone.z,
            });
        }

        Ok(contacts)
    }

    /// Resolves the authored player grenade fuse duration in seconds.
    ///
    /// The grenade physics payload leading float is the fuse duration; missing
    /// or invalid data fails closed rather than using a fixed fuse fallback.
    pub(super) fn grenade_fuse_seconds_for_weapon(
        &self,
        weapon: &WeaponDefinition,
    ) -> Result<f64, GameplayError> {
        let physics =
            grenade_physics_object(self, weapon).ok_or_else(|| missing_grenade_physics(weapon))?;

        physics.grenade_fuse_seconds().ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                "grenade physics definition is missing a positive finite fuse payload value",
            )
        })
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

impl GameplaySession {
    /// Resolves the loaded grenade rigid-body profile including model contact points.
    pub(super) fn grenade_physics(&self) -> Result<GrenadePhysics, GameplayError> {
        let weapon = grenade_weapon(&self.session_definitions.definitions)?;

        self.grenade_physics_for_weapon(weapon)
    }

    /// Resolves one grenade-family weapon's profile including model contact points.
    pub(super) fn grenade_physics_for_weapon(
        &self,
        weapon: &WeaponDefinition,
    ) -> Result<GrenadePhysics, GameplayError> {
        let definitions = &self.session_definitions.definitions;
        let mut physics = definitions.grenade_physics_for_weapon(weapon)?;

        physics.contact_points = definitions.grenade_contact_points_for_weapon(
            weapon,
            &self.session_runtime.model_geometry.model_magic_vertices,
        )?;

        Ok(physics)
    }
}

#[cfg(test)]
mod tests {
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_test_support::corpus_root;

    use crate::player::WorldVector;

    use super::GameplaySession;

    /// Loads retail gameplay definitions from the corpus root.
    fn retail_definitions() -> crate::definitions::GameplayDefinitions {
        let root = DataRoot::open(corpus_root()).expect("load corpus root");

        crate::definitions::GameplayDefinitions::load(&root).expect("load definitions")
    }

    /// Finds the loaded grenade weapon definition.
    fn grenade_weapon(
        definitions: &crate::definitions::GameplayDefinitions,
    ) -> &crate::definitions::WeaponDefinition {
        definitions
            .weapons
            .iter()
            .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_GRENADE")
            .expect("grenade weapon")
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_grenade_physics_consumes_primary_tuning_mass() {
        let definitions = retail_definitions();
        let weapon = grenade_weapon(&definitions);
        let physics = definitions
            .grenade_physics_for_weapon(weapon)
            .expect("grenade physics");
        let raw_speed = 30.0 / 4096.0;

        assert!((physics.mass - 0.3).abs() < 1.0e-6);
        assert!((physics.rest_speed_threshold - 3.0 * raw_speed).abs() < 1.0e-9);
        assert!((physics.rest_energy_threshold - 0.016 * raw_speed * raw_speed).abs() < 1.0e-12);
        assert!(!physics.is_at_rest(0.03));
        assert!(physics.is_at_rest(0.0005));
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_grenade_fuse_and_engine_burst_counts_follow_loaded_weapon() {
        let definitions = retail_definitions();
        let weapon = grenade_weapon(&definitions);
        let fuse = definitions
            .grenade_fuse_seconds_for_weapon(weapon)
            .expect("loaded grenade fuse");
        let blast = definitions
            .grenade_blast_for_weapon(weapon)
            .expect("loaded grenade blast");

        assert!((fuse - 4.0).abs() < 1.0e-6);
        assert_eq!(blast.fragments, 3);
        assert_eq!(blast.fireballs, 1);
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_grenade_fuse_fails_closed_when_payload_is_missing() {
        let mut definitions = retail_definitions();
        let physics = definitions
            .physics_objects
            .iter_mut()
            .find(|object| object.spec.model == "135_01_1")
            .expect("grenade physics");

        physics.spec.payload.clear();

        let weapon = definitions
            .weapons
            .iter()
            .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_GRENADE")
            .expect("grenade weapon")
            .clone();
        let error = definitions
            .grenade_fuse_seconds_for_weapon(&weapon)
            .expect_err("missing fuse payload must fail closed");

        assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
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
