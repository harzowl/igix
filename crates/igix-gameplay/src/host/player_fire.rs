//! Player weapon projectile-family dispatch and hit application.

use igix_mission::ColorRgb;

use crate::definitions::{AmmoDefinition, WeaponDefinition};
use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{ActorTarget, Combatant, ENGINE_TRACER_LIFE_TICKS, HitOutcome};

use super::GameplaySession;
use super::combat::required_weapon_real_extra;

/// Hit-test radius in metres used for one human AI actor sphere.
const ACTOR_HIT_RADIUS: f64 = 0.6;

/// Vertical centre offset in metres from an agent's feet.
const ACTOR_CENTRE_HEIGHT: f64 = 1.0;

/// Engine fallback tracer colour used only when no loaded ammo colour exists.
const ENGINE_TRACER_FALLBACK_COLOUR: ColorRgb = ColorRgb::WHITE;

/// Engine weapon type code for medipack use actions.
const WEAPON_TYPE_MEDIPACK: i32 = 6;

/// Authored knife stab trace yaw offsets in degrees.
const KNIFE_STAB_ANGLES_DEGREES: [f64; 3] = [-15.0, -5.0, 5.0];

/// Start and end tracer colours resolved from one loaded ammunition record.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TracerColours {
    /// Normalized RGB colour at the tracer start position.
    start: ColorRgb,

    /// Normalized RGB colour at the tracer end position.
    end: ColorRgb,
}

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
    PlayerFireKind::from_weapon(weapon).is_some()
}

impl PlayerFireKind {
    /// Selects the player firing action from loaded projectile task metadata.
    pub(super) fn from_weapon(weapon: &WeaponDefinition) -> Option<Self> {
        if let Some(task) = weapon.projectile_task_type.name() {
            if task.eq_ignore_ascii_case("TASKTYPE_GUNSHOT") {
                return Some(Self::Hitscan);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_KNIFESTAB") {
                return Some(Self::Melee);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_GRENADE") {
                return Some(Self::Grenade);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_MINE") {
                return Some(Self::Mine);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_MISSILE") {
                return Some(Self::Missile);
            }
        }

        (weapon.identity.weapon_type == WEAPON_TYPE_MEDIPACK).then_some(Self::Medipack)
    }
}

impl GameplaySession {
    /// Advances player primary fire from the loaded weapon definition.
    pub(super) fn advance_player_weapon(
        &mut self,
        input: &crate::player::PlayerInput,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let Some(weapon_id) = self
            .session_runtime
            .player_combat
            .advance(&self.session_definitions.definitions, input)
        else {
            return Ok(());
        };
        let Some(weapon) = self
            .session_definitions
            .definitions
            .weapon_by_id(weapon_id)
            .cloned()
        else {
            return Ok(());
        };
        let Some(kind) = PlayerFireKind::from_weapon(&weapon) else {
            return Ok(());
        };

        match kind {
            PlayerFireKind::Hitscan => self.fire_player_rays(&weapon, world, &[0.0], true),
            PlayerFireKind::Melee => {
                self.fire_player_rays(&weapon, world, &KNIFE_STAB_ANGLES_DEGREES, false)
            }
            PlayerFireKind::Grenade => {
                self.launch_player_grenade(&weapon)?;

                Ok(())
            }
            PlayerFireKind::Medipack => {
                self.fire_player_medipack(&weapon)?;

                Ok(())
            }
            PlayerFireKind::Mine => {
                self.launch_player_mine(&weapon)?;

                Ok(())
            }
            PlayerFireKind::Missile => self.launch_player_missile(&weapon),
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
        let camera = self.session_camera.last_camera;
        let range = f64::from(weapon.presentation.effective_range);
        let materials = self.session_definitions.definitions.materials.clone();
        let mut best: Option<HitOutcome> = None;

        for degrees in angles_degrees {
            let direction = rotate_y(camera.direction, degrees.to_radians());
            let outcome = HitOutcome::builder()
                .origin(camera.position)
                .direction(direction)
                .range(range)
                .weapon(weapon)
                .targets(&targets)
                .world(world)
                .materials(&materials)
                .build();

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

        let tracer_colours = tracer_colours(&self.session_definitions.definitions, weapon);

        let Some(outcome) = best else {
            if tracer {
                let degrees = angles_degrees.first().copied().unwrap_or(0.0);
                let direction = rotate_y(camera.direction, degrees.to_radians());
                let end = camera.position.offset_by(direction.scale(range));

                self.session_effects.effects.spawn_tracer(
                    camera.position,
                    end,
                    ENGINE_TRACER_LIFE_TICKS,
                    tracer_colours.start,
                    tracer_colours.end,
                );
            }

            return Ok(());
        };
        let tracer_origin = tracer.then_some(camera.position);

        self.apply_player_hit(outcome, tracer_origin, tracer_colours)
    }

    /// Restores player health from the medipack's authored per-round factor.
    fn fire_player_medipack(&mut self, weapon: &WeaponDefinition) -> Result<(), GameplayError> {
        let factor =
            required_weapon_real_extra(weapon, "Factor of human max damage to add for each round")?;

        self.session_player.player.heal_fraction(factor);

        Ok(())
    }

    /// Builds living AI actor hit spheres for player ray queries.
    fn player_hitscan_targets(&self) -> Vec<ActorTarget> {
        self.state
            .dynamic_state
            .ai
            .iter()
            .filter(|agent| agent.state != crate::systems::AiAgentState::Dead)
            .map(|agent| {
                let combatant = Combatant {
                    id: agent.core.id,
                    team: agent.core.team,
                    health: agent.core.health,
                    max_health: agent.vitals.max_health,
                    dead: agent.state == crate::systems::AiAgentState::Dead,
                };
                let centre = agent
                    .position
                    .offset_by(WorldVector::vertical(ACTOR_CENTRE_HEIGHT));

                ActorTarget {
                    combatant,
                    center: centre,
                    radius: ACTOR_HIT_RADIUS,
                }
            })
            .collect()
    }

    /// Applies one player hit outcome to effects, AI health and soldier task state.
    fn apply_player_hit(
        &mut self,
        outcome: HitOutcome,
        tracer_origin: Option<WorldVector>,
        tracer_colours: TracerColours,
    ) -> Result<(), GameplayError> {
        if let Some(origin) = tracer_origin {
            self.session_effects.effects.spawn_tracer(
                origin,
                outcome.point,
                ENGINE_TRACER_LIFE_TICKS,
                tracer_colours.start,
                tracer_colours.end,
            );
        }

        let shot_selector = self.session_flow.flow.tick() ^ outcome.distance.to_bits();

        let Some(target_id) = outcome.target else {
            if outcome.world_hit {
                let material_effect = outcome.material_index.and_then(|index| {
                    self.session_definitions
                        .definitions
                        .material_by_index(index as i32)
                        .map(|material| material.impact_effect(outcome.penetrated, shot_selector))
                });

                if let Some(effect) = &material_effect {
                    self.session_effects.effects.spawn_material_impact(
                        outcome.point,
                        outcome.normal,
                        effect,
                        false,
                    );
                    self.queue_effect_sound(
                        effect.impact_sound.as_deref().unwrap_or(""),
                        outcome.point,
                        false,
                    );
                } else {
                    self.session_effects
                        .effects
                        .spawn_actor_impact(outcome.point, false, None);
                }
            }

            return Ok(());
        };
        let Some(index) = self
            .state
            .dynamic_state
            .ai
            .iter()
            .position(|agent| agent.core.id == target_id)
        else {
            return Ok(());
        };
        let killed = self.damage_ai_agent(index, outcome.damage, outcome.point)?;
        let material_effect = self
            .session_definitions
            .definitions
            .material_by_name("Flesh")
            .map(|material| material.impact_effect(false, shot_selector));

        self.session_effects.effects.spawn_actor_impact(
            outcome.point,
            killed,
            material_effect.as_ref(),
        );

        if let Some(effect) = &material_effect {
            self.queue_effect_sound(
                effect.impact_sound.as_deref().unwrap_or(""),
                outcome.point,
                false,
            );
        }

        Ok(())
    }

    /// Queues material-driven footstep, landing and wet-weather sound events.
    pub(super) fn handle_player_motion_events(
        &mut self,
        events: &[crate::player::PlayerMotionEvent],
    ) {
        let raining =
            self.session_flow.flow.weather_states().iter().any(|state| {
                state.overlay.is_rain && state.overlay.active && state.overlay.fade > 0.0
            });

        for event in events {
            let material = self
                .session_definitions
                .definitions
                .material_by_index(i32::from(event.material));
            let fall_sound = match event.kind {
                crate::player::PlayerMotionEventKind::Landing { fall_sound_tier } => {
                    fall_sound_tier.map(|tier| format!("player_fall_{tier}"))
                }
                _ => None,
            };
            let (primary, rain) = match event.kind {
                crate::player::PlayerMotionEventKind::Landing { .. } => {
                    (material.and_then(|material| material.landing_sound()), None)
                }
                crate::player::PlayerMotionEventKind::Footstep { crouched: _ } => {
                    let index = self.state.sound_state.footstep_counter;

                    self.state.sound_state.footstep_counter =
                        self.state.sound_state.footstep_counter.wrapping_add(1);

                    (
                        material.and_then(|material| material.footstep_sound(index)),
                        raining
                            .then(|| material.and_then(|material| material.rain_sound()))
                            .flatten(),
                    )
                }
            };

            if let Some(sound) = primary {
                self.queue_effect_sound(&sound, event.position, false);
            }

            if let Some(sound) = rain {
                self.queue_effect_sound(&sound, event.position, false);
            }

            if let Some(sound) = fall_sound {
                self.queue_effect_sound(&sound, event.position, false);
            }
        }
    }
}

/// Resolves authored ammo tracer start/end colours for one weapon.
fn tracer_colours(
    definitions: &crate::definitions::GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> TracerColours {
    let ammo: Option<&AmmoDefinition> = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id);

    match ammo {
        Some(ammo) => TracerColours {
            start: color_bytes_to_unit(ammo.start_color),
            end: color_bytes_to_unit(ammo.end_color),
        },
        None => TracerColours {
            start: ENGINE_TRACER_FALLBACK_COLOUR,
            end: ENGINE_TRACER_FALLBACK_COLOUR,
        },
    }
}

/// Converts one authored byte colour into normalized float channels.
fn color_bytes_to_unit(color: crate::definitions::ColorBytes) -> ColorRgb {
    ColorRgb {
        red: f32::from(color.red) / 255.0,
        green: f32::from(color.green) / 255.0,
        blue: f32::from(color.blue) / 255.0,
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
