//! Player proximity mines and direct-flight missile projectiles.

use crate::definitions::{WeaponDefinition, WeaponExtra};
use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{AiAgentState, AiScriptEventType};

use super::GameplaySession;
use super::combat::{GrenadeBlast, required_weapon_real_extra};

/// Maximum device integration substep in seconds.
const DEVICE_SUBSTEP_SECONDS: f64 = 1.0 / 30.0;

/// Fallback missile explosion radius in metres until an authored extra exists.
const DEFAULT_MISSILE_EXPLOSION_RADIUS: f64 = 5.0;

/// Fallback missile fragment count for the explosion descriptor.
const DEFAULT_MISSILE_FRAGMENTS: u32 = 4;

/// Converts one missile muzzle-velocity field into metres per second.
const MISSILE_MUZZLE_UNITS_PER_SECOND: f64 = 30.0;

/// Loaded proximity-mine behavior profile from weapon extras.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MineProfile {
    /// Seconds before the mine arms after placement.
    arming_seconds: f64,

    /// Seconds between activation and detonation.
    countdown_seconds: f64,

    /// Target proximity radius that activates the armed mine in metres.
    activate_radius: f64,

    /// Explosion radius in metres.
    explosion_radius: f64,

    /// Blast damage factor from the weapon definition.
    damage_factor: f32,
}

/// Loaded missile behavior profile from weapon fields and physics metadata.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MissileProfile {
    /// Direct-flight speed in metres per second.
    speed: f64,

    /// Maximum flight distance in metres.
    max_range: f64,

    /// Explosion radius in metres.
    explosion_radius: f64,

    /// Blast damage factor from the weapon definition.
    damage_factor: f32,
}

/// One deployed player proximity mine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerMine {
    /// World position where the mine was placed.
    position: WorldVector,

    /// Loaded behavior profile.
    profile: MineProfile,

    /// Remaining seconds before arming completes.
    arming_remaining: f64,

    /// Remaining countdown after activation, or `None` before activation.
    countdown_remaining: Option<f64>,
}

/// One in-flight player direct-flight missile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerMissile {
    /// Current world position.
    position: WorldVector,

    /// Normalized flight direction.
    direction: WorldVector,

    /// Direct-flight speed in metres per second.
    speed: f64,

    /// Distance already travelled in metres.
    distance: f64,

    /// Maximum flight distance in metres.
    max_range: f64,

    /// Loaded behavior profile.
    profile: MissileProfile,
}

impl GameplaySession {
    /// Places one proximity mine at the player's current feet when authored metadata exists.
    pub(super) fn launch_player_mine(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let Some(profile) = mine_profile(weapon)? else {
            return Ok(());
        };

        self.player_mines.push(PlayerMine {
            position: self.player.position(),
            profile,
            arming_remaining: profile.arming_seconds,
            countdown_remaining: None,
        });

        Ok(())
    }

    /// Launches one direct-flight missile from the player camera when authored metadata exists.
    pub(super) fn launch_player_missile(&mut self, weapon: &WeaponDefinition) {
        let Some(profile) = missile_profile(&self.definitions, weapon) else {
            return;
        };
        let camera = self.last_camera;
        let direction = camera.direction.normalized();

        self.player_missiles.push(PlayerMissile {
            position: camera.position.offset_by(direction.scale(0.35)),
            direction,
            speed: profile.speed,
            distance: 0.0,
            max_range: profile.max_range,
            profile,
        });
    }

    /// Advances armed proximity mines and all in-flight player missiles.
    pub(super) fn advance_player_devices(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Ok(());
        }

        self.advance_player_mines(delta_seconds)?;
        self.advance_player_missiles(delta_seconds, world)?;

        Ok(())
    }

    /// Advances mine arming, activation countdown and detonation.
    fn advance_player_mines(&mut self, delta_seconds: f64) -> Result<(), GameplayError> {
        let mines = std::mem::take(&mut self.player_mines);
        let mut remaining_mines = Vec::with_capacity(mines.len());

        for mut mine in mines {
            if mine.arming_remaining > 0.0 {
                mine.arming_remaining -= delta_seconds;

                if mine.arming_remaining > 0.0 {
                    remaining_mines.push(mine);

                    continue;
                }
            }

            if mine.countdown_remaining.is_none() && self.mine_triggered(&mine) {
                mine.countdown_remaining = Some(mine.profile.countdown_seconds.max(0.0));
            }

            if let Some(countdown) = mine.countdown_remaining.as_mut() {
                *countdown -= delta_seconds;

                if *countdown <= 0.0 {
                    self.detonate_mine(&mine)?;

                    continue;
                }
            }

            remaining_mines.push(mine);
        }

        self.player_mines = remaining_mines;

        Ok(())
    }

    /// Reports whether any living AI or the player is inside a mine's activation radius.
    fn mine_triggered(&self, mine: &PlayerMine) -> bool {
        let radius = mine.profile.activate_radius.max(0.0);
        let player_distance = self.player.position().minus(mine.position).length();

        if player_distance <= radius {
            return true;
        }

        self.ai.iter().any(|agent| {
            agent.state != AiAgentState::Dead
                && agent.position.minus(mine.position).length() <= radius
        })
    }

    /// Detonates one proximity mine with its loaded explosion radius and weapon damage factor.
    fn detonate_mine(&mut self, mine: &PlayerMine) -> Result<(), GameplayError> {
        let blast = GrenadeBlast {
            radius: mine.profile.explosion_radius,
            falloff: 0.0,
            damage_factor: mine.profile.damage_factor,
            fragments: 2,
        };

        self.apply_player_explosion(mine.position, blast, AiScriptEventType::Explosion)
    }

    /// Advances direct-flight missiles, smoke trails, world impacts and range expiry.
    fn advance_player_missiles(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let missiles = std::mem::take(&mut self.player_missiles);
        let mut remaining_missiles = Vec::with_capacity(missiles.len());

        for mut missile in missiles {
            let mut remaining = delta_seconds;
            let mut detonated = false;
            let mut smoke_spawned = false;

            while remaining > 1.0e-6 && !detonated {
                let dt = remaining.min(DEVICE_SUBSTEP_SECONDS);

                remaining -= dt;

                let travel = missile.speed * dt;
                let next = missile
                    .position
                    .offset_by(missile.direction.scale(travel.max(0.0)));

                missile.distance += travel.max(0.0);

                if let Some(hit) = world.segment_hit(missile.position, next) {
                    missile.position = hit.point;
                    detonated = true;
                } else {
                    missile.position = next;
                    detonated = missile.distance >= missile.max_range;
                }

                if !smoke_spawned {
                    self.effects.spawn_smoke(missile.position, 1, 12);
                    smoke_spawned = true;
                }

                if detonated {
                    self.detonate_missile(&missile)?;
                }
            }

            if !detonated {
                remaining_missiles.push(missile);
            }
        }

        self.player_missiles = remaining_missiles;

        Ok(())
    }

    /// Detonates one player missile at its current impact or range-expiry position.
    fn detonate_missile(&mut self, missile: &PlayerMissile) -> Result<(), GameplayError> {
        let blast = GrenadeBlast {
            radius: missile.profile.explosion_radius,
            falloff: 0.0,
            damage_factor: missile.profile.damage_factor,
            fragments: DEFAULT_MISSILE_FRAGMENTS,
        };

        self.apply_player_explosion(missile.position, blast, AiScriptEventType::Explosion)
    }
}

/// Reads proximity-mine timing and radius extras from one loaded weapon.
fn mine_profile(weapon: &WeaponDefinition) -> Result<Option<MineProfile>, GameplayError> {
    if !weapon
        .projectile_task_type
        .name()
        .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_MINE"))
    {
        return Ok(None);
    }

    Ok(Some(MineProfile {
        arming_seconds: f64::from(required_weapon_real_extra(
            weapon,
            "Proximitymine - Time before arming (seconds)",
        )?),
        countdown_seconds: f64::from(required_weapon_real_extra(
            weapon,
            "Proximitymine - Countdown time (seconds)",
        )?),
        activate_radius: f64::from(required_weapon_real_extra(
            weapon,
            "Proximitymine - Activate radius (meters)",
        )?),
        explosion_radius: f64::from(required_weapon_real_extra(
            weapon,
            "Proximitymine - Explosion radius (meters)",
        )?),
        damage_factor: weapon.damage_factor.max(0.0),
    }))
}

/// Resolves missile physics metadata and weapon flight fields for one launcher.
fn missile_profile(
    definitions: &crate::definitions::GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Option<MissileProfile> {
    if !weapon
        .projectile_task_type
        .name()
        .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_MISSILE"))
    {
        return None;
    }

    let model = extra_text(weapon, "Missile - Model")?;
    let physics = definitions.physics_objects.iter().find(|definition| {
        definition
            .task_type
            .as_symbol()
            .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_MISSILE"))
            && definition.model.eq_ignore_ascii_case(model)
    })?;
    let direct = physics.payload.iter().find_map(|value| {
        value
            .as_symbol()
            .filter(|symbol| symbol.to_ascii_uppercase().starts_with("MISSILE_TYPE_"))
    });

    if direct.is_some_and(|mode| !mode.eq_ignore_ascii_case("MISSILE_TYPE_MISSILE_DIRECT")) {
        return None;
    }

    Some(MissileProfile {
        speed: f64::from(weapon.muzzle_velocity.max(0.0)) * MISSILE_MUZZLE_UNITS_PER_SECOND,
        max_range: f64::from(weapon.effective_range.max(0.0)),
        explosion_radius: DEFAULT_MISSILE_EXPLOSION_RADIUS,
        damage_factor: weapon.damage_factor.max(0.0),
    })
}

/// Reads one named text weapon extra.
fn extra_text<'a>(weapon: &'a WeaponDefinition, name: &str) -> Option<&'a str> {
    weapon.extras.iter().find_map(|extra| match extra {
        WeaponExtra::Text { name: key, value } if key.eq_ignore_ascii_case(name) => {
            Some(value.as_str())
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use crate::GameplaySession;
    use crate::player::{CollisionBox, CollisionWorld, PlayerInput, WorldVector};
    use crate::systems::EffectDescriptor;
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_test_support::corpus_root;

    use crate::definitions::WeaponDefinition;

    use super::super::player_fire::{PlayerFireKind, weapon_fire_kind};
    use super::{mine_profile, missile_profile};

    /// Loads a level1 session and clones one named weapon definition.
    fn level1_session_with_weapon(constant: &str) -> (GameplaySession, WeaponDefinition) {
        let root = DataRoot::open(corpus_root()).expect("open corpus root");
        let mission_path = MissionPath::parse("location0/level1").expect("mission path");
        let session =
            GameplaySession::load(&root, &mission_path, WorldVector::new(0.0, 0.0, 0.0), 0.0)
                .expect("level1 session");
        let weapon = session
            .definitions()
            .weapons
            .iter()
            .find(|weapon| weapon.script_constant == constant)
            .cloned()
            .unwrap_or_else(|| panic!("missing {constant}"));

        (session, weapon)
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_player_mine_profile_and_detonation_follow_loaded_extras() {
        let (mut session, weapon) = level1_session_with_weapon("WEAPON_ID_PROXIMITYMINE");
        let profile = mine_profile(&weapon)
            .expect("mine profile query")
            .expect("mine profile");

        assert_eq!(
            (
                profile.arming_seconds,
                profile.countdown_seconds,
                profile.activate_radius,
                profile.explosion_radius,
                profile.damage_factor,
            ),
            (3.0, 0.5, 2.5, 3.5, 0.25)
        );
        assert_eq!(weapon_fire_kind(&weapon), Some(PlayerFireKind::Mine));

        session.launch_player_mine(&weapon).expect("launch mine");

        let world = CollisionWorld::default();
        let exploded = (0..130).any(|_| {
            session
                .advance(1.0 / 30.0, &PlayerInput::default(), &[], &world)
                .expect("mine step");

            session.effect_descriptors().iter().any(|descriptor| {
                matches!(
                    descriptor,
                    EffectDescriptor::Explosion { radius, .. }
                        if (radius - 3.5).abs() < 0.01
                )
            })
        });

        assert!(exploded, "armed proximity mine should detonate");
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_mine_profile_fails_closed_without_required_extra() {
        let (_session, mut weapon) = level1_session_with_weapon("WEAPON_ID_PROXIMITYMINE");
        let name = "Proximitymine - Countdown time (seconds)";

        weapon.extras.retain(|extra| {
            !matches!(extra, crate::definitions::WeaponExtra::Real { name: key, .. } if key.eq_ignore_ascii_case(name))
        });

        let error = mine_profile(&weapon).expect_err("missing mine extra must fail closed");

        assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
        assert!(error.reason().contains(name), "{}", error.reason());
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_player_missile_profile_and_impact_follow_loaded_metadata() {
        let (mut session, weapon) = level1_session_with_weapon("WEAPON_ID_RPG18");
        let profile = missile_profile(session.definitions(), &weapon).expect("missile profile");

        assert_eq!(profile.speed, 150.0);
        assert_eq!(profile.max_range, 600.0);
        assert_eq!(profile.explosion_radius, 5.0);
        assert_eq!(profile.damage_factor, 0.25);
        assert_eq!(weapon_fire_kind(&weapon), Some(PlayerFireKind::Missile));

        let camera = session.camera_pose();
        let ahead = camera
            .position
            .offset_by(camera.direction.normalized().scale(5.0));
        let wall = CollisionBox {
            min: ahead.offset_by(WorldVector::new(-1.0, -1.0, -1.0)),
            max: ahead.offset_by(WorldVector::new(1.0, 1.0, 1.0)),
        };
        let world = CollisionWorld::from_boxes(&[wall]);

        session.launch_player_missile(&weapon);

        let exploded = (0..30).any(|_| {
            session
                .advance(1.0 / 30.0, &PlayerInput::default(), &[], &world)
                .expect("missile step");

            session.effect_descriptors().iter().any(|descriptor| {
                matches!(
                    descriptor,
                    EffectDescriptor::Explosion { radius, .. }
                        if (radius - 5.0).abs() < 0.01
                )
            })
        });

        assert!(exploded, "missile should detonate on wall impact");
    }
}
