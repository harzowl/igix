//! Player weapon projectile-family dispatch and hit application.

use igix_mission::ColorRgb;

use crate::definitions::{AmmoDefinition, WeaponDefinition};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::{CollisionWorld, WorldVector};
use crate::random::PseudoRandomState;
use crate::systems::{ActorTarget, AiEvent, AiScriptEventType, Combatant, HitOutcome};

use super::GameplaySession;
use super::combat::required_weapon_real_extra;
use super::session_parts::PlayerFireLoopSound;

/// Engine weapon type code for medipack use actions when task metadata is absent.
const WEAPON_TYPE_MEDIPACK: i32 = 6;

/// Recovered engine knife stab trace yaw offsets in degrees.
const KNIFE_STAB_ANGLES_DEGREES: [f64; 3] = [-15.0, -5.0, 5.0];

/// First trigger shot index that uses maximum rather than minimum spread.
const FIRST_MAX_SPREAD_SHOT_INDEX: i32 = 4;

/// Recovered Dragunov scope FOV tangent step per update.
const DRAGUNOV_ZOOM_STEP: f64 = 0.9;

/// Recovered MP5SD aim FOV tangent step per update.
const MP5SD_ZOOM_STEP: f64 = 0.8;

/// Baseline horizontal half-FOV tangent (`tan(45 degrees)`).
const BASELINE_FOV_TANGENT: f64 = 1.0;

/// Recovered binocular zoom-in FOV tangent step.
const BINOCULAR_ZOOM_STEP: f64 = 0.95;

/// Recovered take-off sound definition named by `EnterPlayerState1C`.
///
/// The state entry calls `FindSoundDefinitionTaskByName(weapon, "jump_1")`;
/// the sample, gain and distance come from `common/sounds/sounds.qvm`.
const PLAYER_JUMP_SOUND_NAME: &str = "jump_1";

/// Loaded optic zoom task family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZoomWeaponKind {
    /// `TASKTYPE_GUNDRAGUNOV` scope.
    Dragunov,

    /// `TASKTYPE_GUNMP5SD` aim mode.
    Mp5sd,
}

impl ZoomWeaponKind {
    /// Resolves the loaded task type to one supported zoom family.
    fn from_weapon(weapon: &WeaponDefinition) -> Option<Self> {
        let task = weapon.weapon_task_type.name()?;

        if task.eq_ignore_ascii_case("TASKTYPE_GUNDRAGUNOV") {
            Some(Self::Dragunov)
        } else if task.eq_ignore_ascii_case("TASKTYPE_GUNMP5SD") {
            Some(Self::Mp5sd)
        } else {
            None
        }
    }

    /// Returns the recovered per-update FOV tangent step factor.
    fn step_factor(self) -> f64 {
        match self {
            Self::Dragunov => DRAGUNOV_ZOOM_STEP,
            Self::Mp5sd => MP5SD_ZOOM_STEP,
        }
    }
}

/// Loaded zoom optic profile resolved from one weapon definition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ZoomProfile {
    /// Loaded zoom task family controlling toggle behaviour.
    kind: ZoomWeaponKind,

    /// Minimum horizontal half-FOV tangent from `Zoom - Min FOV (degrees)`.
    min_tangent: f64,

    /// Per-update tangent step factor while aiming.
    step_factor: f64,
}

/// Loaded binocular FOV profile resolved from one weapon definition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BinocularProfile {
    /// Default horizontal half-FOV tangent on activation.
    default_tangent: f64,

    /// Minimum zoomed-in horizontal half-FOV tangent.
    min_tangent: f64,

    /// Maximum zoomed-out horizontal half-FOV tangent.
    max_tangent: f64,
}

/// Start and end tracer colours resolved from one loaded ammunition record.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TracerColours {
    /// Normalized RGB colour at the tracer start position.
    start: ColorRgb,

    /// Normalized RGB colour at the tracer end position.
    end: ColorRgb,
}

/// One pending tracer segment anchored at the shot origin.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingTracer {
    /// Ray start position in metres.
    origin: WorldVector,

    /// Authored start/end colour gradient.
    colours: TracerColours,

    /// Effective range in metres used to normalize the tracer gradient fractions.
    range: f64,
}

/// One sampled point inside the unit disk for recoil randomization.
#[derive(Debug, Clone, Copy, PartialEq)]
struct UnitDiskPoint {
    /// Horizontal disk coordinate in `-1..=1`.
    x: f64,

    /// Vertical disk coordinate in `-1..=1`.
    y: f64,
}

/// One resolved per-tick weapon view-recoil offset in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct ViewRecoil {
    /// Upward pitch recoil in degrees.
    pub(super) pitch_degrees: f64,

    /// Lateral yaw recoil in degrees.
    pub(super) yaw_degrees: f64,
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
    /// Selects the player firing action from loaded weapon and projectile task metadata.
    pub(super) fn from_weapon(weapon: &WeaponDefinition) -> Option<Self> {
        if let Some(task) = weapon.weapon_task_type.name() {
            if task.eq_ignore_ascii_case("TASKTYPE_PROXIMITYMINE") {
                return Some(Self::Mine);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_MEDIPACK") {
                return Some(Self::Medipack);
            }

            if task.eq_ignore_ascii_case("TASKTYPE_BINOCULAR") {
                return None;
            }
        }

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
        let shot = self
            .session_runtime
            .player_combat
            .advance(&self.session_definitions.definitions, input);
        let shot_fired = shot.is_some();
        let active_weapon_id = self
            .session_runtime
            .player_combat
            .weapon()
            .map(|runtime| runtime.weapon_id);
        let mut recoil = ViewRecoil::default();

        if let Some(shot) = shot
            && let Some(weapon) = self
                .session_definitions
                .definitions
                .weapon_by_id(shot.weapon_id)
                .cloned()
            && let Some(kind) = PlayerFireKind::from_weapon(&weapon)
        {
            match kind {
                PlayerFireKind::Hitscan => {
                    recoil = self.fire_player_hitscan(&weapon, shot.trigger_shot_index, world)?;
                }
                PlayerFireKind::Melee => {
                    self.fire_player_melee_rays(&weapon, world, &KNIFE_STAB_ANGLES_DEGREES)?;
                }
                PlayerFireKind::Grenade => self.launch_player_grenade(&weapon)?,
                PlayerFireKind::Medipack => self.fire_player_medipack(&weapon)?,
                PlayerFireKind::Mine => self.launch_player_mine(&weapon)?,
                PlayerFireKind::Missile => self.launch_player_missile(&weapon)?,
            }
        }

        let secondary_pressed = self
            .session_runtime
            .player_combat
            .alternate_fire_pressed(input.weapon.alternate_fire);
        let action_locked = self.session_runtime.player_combat.blocks_weapon_actions();

        if secondary_pressed
            && !input.fire
            && !action_locked
            && let Some(weapon) = active_weapon_id
                .and_then(|weapon_id| self.session_definitions.definitions.weapon_by_id(weapon_id))
                .cloned()
            && self.fire_player_m203(&weapon)?
        {
            self.session_runtime.player_combat.restart_fire_animation(
                crate::definitions::PlayerActionAnimation::Variant { index: 1 },
            );
        }

        self.update_player_fire_loop(input, active_weapon_id, shot_fired);
        self.update_player_zoom(input, active_weapon_id, secondary_pressed)?;
        self.session_player
            .player
            .apply_weapon_recoil(recoil.pitch_degrees, recoil.yaw_degrees);
        self.session_camera.last_camera = self.session_player.player.camera_pose(world);

        Ok(())
    }

    /// Applies loaded binocular and toggleable zoom optics FOV transitions.
    fn update_player_zoom(
        &mut self,
        input: &crate::player::PlayerInput,
        active_weapon_id: Option<i32>,
        alternate_fire_pressed: bool,
    ) -> Result<(), GameplayError> {
        let switched = self
            .session_runtime
            .player_combat
            .sync_aim_weapon(active_weapon_id);

        if switched {
            self.reset_player_zoom();
        }

        if self.session_runtime.player_combat.blocks_weapon_actions() {
            self.reset_player_zoom();

            return Ok(());
        }

        if self.update_binocular_view(input, active_weapon_id)? {
            self.session_runtime.player_combat.set_aim_active(false);

            return Ok(());
        }

        let Some(weapon) = active_weapon_id
            .and_then(|weapon_id| self.session_definitions.definitions.weapon_by_id(weapon_id))
            .cloned()
        else {
            self.reset_player_zoom();

            return Ok(());
        };
        let Some(profile) = zoom_profile(&weapon)? else {
            self.reset_player_zoom();

            return Ok(());
        };
        let current = self.session_player.player.weapon_fov_scale();

        match profile.kind {
            ZoomWeaponKind::Mp5sd => {
                if self.session_runtime.player_combat.aim_active() {
                    if alternate_fire_pressed {
                        self.session_runtime.player_combat.set_aim_active(false);
                    }

                    if profile.min_tangent < current {
                        let next = (current * profile.step_factor).max(profile.min_tangent);
                        self.session_player.player.set_weapon_fov_scale(next);
                    }
                } else {
                    if alternate_fire_pressed {
                        self.session_runtime.player_combat.set_aim_active(true);
                    }

                    let mut next = current;

                    if next < BASELINE_FOV_TANGENT {
                        next *= 1.25;
                    }

                    if BASELINE_FOV_TANGENT < next {
                        next = BASELINE_FOV_TANGENT;
                    }

                    self.session_player.player.set_weapon_fov_scale(next);
                }
            }
            ZoomWeaponKind::Dragunov => {
                if self.session_runtime.player_combat.aim_active() {
                    if alternate_fire_pressed {
                        self.session_runtime.player_combat.set_aim_active(false);
                        self.session_player
                            .player
                            .set_weapon_fov_scale(BASELINE_FOV_TANGENT);
                    } else if input.weapon.alternate_fire && profile.min_tangent < current {
                        let next = (current * profile.step_factor).max(profile.min_tangent);
                        self.session_player.player.set_weapon_fov_scale(next);
                    }
                } else if alternate_fire_pressed {
                    self.session_runtime.player_combat.set_aim_active(true);
                }
            }
        }

        Ok(())
    }

    /// Restores baseline first-person FOV and clears active optic or binocular state.
    fn reset_player_zoom(&mut self) {
        self.session_runtime.player_combat.set_aim_active(false);
        self.session_player.player.set_binocular_state(false, 1.0);
        self.session_player
            .player
            .set_weapon_fov_scale(BASELINE_FOV_TANGENT);
    }

    /// Updates binocular active state and loaded FOV bounds; returns active state.
    fn update_binocular_view(
        &mut self,
        input: &crate::player::PlayerInput,
        active_weapon_id: Option<i32>,
    ) -> Result<bool, GameplayError> {
        let was_active = self.session_player.player.binocular_active();
        let active = if input.weapon.binoculars {
            !was_active
        } else {
            was_active
        };

        if !active {
            self.session_player.player.set_binocular_state(false, 1.0);

            return Ok(false);
        }

        let weapon = self.binocular_weapon(active_weapon_id)?;
        let profile = binocular_profile(&weapon)?;
        let mut tangent = if input.weapon.binoculars || !was_active {
            profile.default_tangent
        } else {
            self.session_player.player.binocular_fov_tangent()
        };

        if input.weapon.zoom_in {
            tangent = (tangent * BINOCULAR_ZOOM_STEP).max(profile.min_tangent);
        }

        if input.weapon.zoom_out {
            tangent = (tangent / BINOCULAR_ZOOM_STEP).min(profile.max_tangent);
        }

        self.session_player
            .player
            .set_binocular_state(true, tangent);
        self.session_player.player.set_weapon_fov_scale(tangent);

        Ok(true)
    }

    /// Resolves the loaded binocular weapon definition for the active task.
    fn binocular_weapon(
        &self,
        active_weapon_id: Option<i32>,
    ) -> Result<WeaponDefinition, GameplayError> {
        let definitions = &self.session_definitions.definitions;
        let weapon = active_weapon_id
            .and_then(|weapon_id| definitions.weapon_by_id(weapon_id))
            .filter(|weapon| is_binocular_weapon(weapon))
            .or_else(|| {
                definitions
                    .weapons
                    .iter()
                    .find(|weapon| is_binocular_weapon(weapon))
            })
            .cloned();

        weapon.ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                "weapon definitions",
                "missing TASKTYPE_BINOCULAR weapon definition",
            )
        })
    }

    /// Fires one loaded hitscan trigger pull with spread, recoil, sound and detection.
    pub(super) fn fire_player_hitscan(
        &mut self,
        weapon: &WeaponDefinition,
        trigger_shot_index: i32,
        world: &CollisionWorld,
    ) -> Result<ViewRecoil, GameplayError> {
        let detection_range = weapon.ai_detection_event_range_metres()?;
        let camera = self.session_camera.last_camera;
        let origin = camera.position;
        let range = f64::from(weapon.presentation.effective_range);
        let materials = self.session_definitions.definitions.materials.clone();
        let tracer = tracer_for_weapon(&self.session_definitions.definitions, weapon);

        self.play_player_fire_sound(weapon, origin);
        self.spawn_player_casing(weapon, &camera)?;

        let recoil = self.sample_weapon_recoil(weapon);
        let spread_degrees = if trigger_shot_index < FIRST_MAX_SPREAD_SHOT_INDEX {
            weapon.ballistics.min_random_spread
        } else {
            weapon.ballistics.max_random_spread
        };
        let spread_radians = f64::from(spread_degrees).abs().to_radians();
        let pellets = usize::try_from(weapon.ballistics.bullets_per_round.max(0)).unwrap_or(0);

        for _ in 0..pellets {
            let direction = self.sample_spread_direction(camera.direction, spread_radians);
            let targets = self.player_hitscan_targets()?;
            let outcome = HitOutcome::builder()
                .origin(origin)
                .direction(direction)
                .range(range)
                .weapon(weapon)
                .targets(&targets)
                .world(world)
                .materials(&materials)
                .penetration_roll(self.session_runtime.combat_random.next_unit())
                .ricochet_roll(self.session_runtime.combat_random.next_unit())
                .build();

            self.apply_player_hit(
                outcome,
                tracer.map(|colours| PendingTracer {
                    origin,
                    colours,
                    range,
                }),
                false,
                weapon.identity.damage_factor,
            )?;
        }

        self.emit_player_gunshot_detection(origin, detection_range)?;

        Ok(recoil)
    }

    /// Fires authored knife stab traces and applies best-hit feedback.
    fn fire_player_melee_rays(
        &mut self,
        weapon: &WeaponDefinition,
        world: &CollisionWorld,
        angles_degrees: &[f64],
    ) -> Result<(), GameplayError> {
        let camera = self.session_camera.last_camera;

        // Recovered single-shot gun script selects the loaded fire sample on
        // every shot before projectile dispatch, including knife misses.
        self.play_player_fire_sound(weapon, camera.position);

        let targets = self.player_hitscan_targets()?;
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

        let Some(outcome) = best else {
            return Ok(());
        };

        self.apply_player_hit(outcome, None, true, weapon.identity.damage_factor)
    }

    /// Samples one circular-cone spread direction using the recovered radial law.
    fn sample_spread_direction(
        &mut self,
        forward: WorldVector,
        spread_radians: f64,
    ) -> WorldVector {
        if spread_radians <= 0.0 {
            return forward.normalized();
        }

        let (radial_scale, azimuth) = {
            let random = &mut self.session_runtime.combat_random;
            let first = random.next_unit();
            let second = random.next_unit();
            let third = random.next_unit();
            let azimuth = random.next_unit() * std::f64::consts::TAU;

            (first * second * third, azimuth)
        };

        cone_direction(forward, radial_scale * spread_radians, azimuth)
    }

    /// Samples loaded fixed and random view recoil around the camera axes.
    fn sample_weapon_recoil(&mut self, weapon: &WeaponDefinition) -> ViewRecoil {
        let disk = {
            let random = &mut self.session_runtime.combat_random;

            sample_unit_disk(random)
        };
        let ballistics = &weapon.ballistics;
        let finite = |value: f32| {
            let value = f64::from(value);

            if value.is_finite() { value } else { 0.0 }
        };
        let pitch_degrees = finite(ballistics.fixed_view_change_x)
            + finite(ballistics.random_view_change_x) * disk.x;
        let yaw_degrees = finite(ballistics.fixed_view_change_z)
            + finite(ballistics.random_view_change_z) * disk.y;

        ViewRecoil {
            pitch_degrees,
            yaw_degrees,
        }
    }

    /// Queues the loaded single-shot or automatic fire sound state.
    fn play_player_fire_sound(&mut self, weapon: &WeaponDefinition, position: WorldVector) {
        if weapon.ballistics.max_rounds_per_burst >= 2 {
            return;
        }

        let first = weapon.presentation.fire_sound.trim();
        let second = weapon.presentation.fire_sound_loop_end.trim();
        let selected = match (first.is_empty(), second.is_empty()) {
            (true, true) => None,
            (false, true) => Some(first),
            (true, false) => Some(second),
            (false, false) => {
                let pick_first = self.session_runtime.combat_random.bounded(2) == 0;

                Some(if pick_first { first } else { second })
            }
        };

        if let Some(sound) = selected.map(str::to_owned) {
            self.queue_effect_sound(&sound, position, false);
        }
    }

    /// Starts, updates or ends the active automatic fire loop sound.
    fn update_player_fire_loop(
        &mut self,
        input: &crate::player::PlayerInput,
        active_weapon_id: Option<i32>,
        shot_fired: bool,
    ) {
        let (runtime_clip, runtime_burst) = self
            .session_runtime
            .player_combat
            .weapon()
            .map_or((0, 0), |runtime| (runtime.clip, runtime.burst));
        let action_locked = self.session_runtime.player_combat.blocks_weapon_actions();

        self.update_fire_loop_state(
            input,
            active_weapon_id,
            runtime_clip,
            runtime_burst,
            action_locked,
            shot_fired,
        );
    }

    /// Updates the automatic fire loop for a mounted stationary-gun weapon.
    pub(super) fn update_mounted_fire_loop(
        &mut self,
        input: &crate::player::PlayerInput,
        weapon_id: i32,
        clip: i32,
        burst: i32,
    ) {
        self.update_fire_loop_state(input, Some(weapon_id), clip, burst, false, true);
    }

    /// Starts, updates or ends the active automatic fire loop sound from explicit ammo state.
    fn update_fire_loop_state(
        &mut self,
        input: &crate::player::PlayerInput,
        active_weapon_id: Option<i32>,
        runtime_clip: i32,
        runtime_burst: i32,
        action_locked: bool,
        shot_fired: bool,
    ) {
        let position = self.session_camera.last_camera.position;
        let active_weapon = active_weapon_id
            .and_then(|weapon_id| self.session_definitions.definitions.weapon_by_id(weapon_id))
            .cloned();
        let can_loop = input.fire
            && active_weapon.as_ref().is_some_and(|weapon| {
                weapon_fire_supported(weapon) && weapon.ballistics.max_rounds_per_burst >= 2
            })
            && runtime_clip != 0
            && runtime_burst > 0
            && !action_locked;
        let active_matches = self
            .state
            .sound_state
            .player_fire_loop
            .as_ref()
            .and_then(|active| {
                (can_loop && Some(active.weapon_id) == active_weapon_id).then_some(())
            });

        if active_matches.is_none() {
            if let Some(active) = self.state.sound_state.player_fire_loop.take() {
                let end_sound = self
                    .session_definitions
                    .definitions
                    .weapon_by_id(active.weapon_id)
                    .map(|weapon| weapon.presentation.fire_sound_loop_end.trim().to_owned())
                    .unwrap_or_default();

                if !end_sound.is_empty() {
                    self.queue_effect_sound(&end_sound, position, false);
                }
            }
        }

        if can_loop
            && shot_fired
            && let Some(weapon) = active_weapon
            && self.state.sound_state.player_fire_loop.is_none()
        {
            let loop_sound = weapon.presentation.fire_sound.trim();

            if !loop_sound.is_empty() {
                let generation = self.state.sound_state.next_fire_loop_generation;

                self.state.sound_state.next_fire_loop_generation =
                    generation.wrapping_add(1).max(1);
                self.state.sound_state.player_fire_loop = Some(PlayerFireLoopSound {
                    weapon_id: weapon.identity.weapon_id,
                    sound_name: loop_sound.to_owned(),
                    position,
                    generation,
                });
            }
        } else if let Some(active) = self.state.sound_state.player_fire_loop.as_mut() {
            active.position = position;
        }
    }

    /// Emits one AI gunshot event to opposing living agents inside the loaded range.
    fn emit_player_gunshot_detection(
        &mut self,
        position: WorldVector,
        range_metres: f64,
    ) -> Result<(), GameplayError> {
        let player_team = self
            .session_mission
            .mission
            .world_state
            .human_players
            .first()
            .map_or(0, |human| human.team);
        let indices: Vec<usize> = self
            .state
            .dynamic_state
            .ai
            .iter()
            .enumerate()
            .filter_map(|(index, agent)| {
                (agent.state != crate::systems::AiAgentState::Dead
                    && agent.core.team != player_team
                    && agent.position.minus(position).length() <= range_metres)
                    .then_some(index)
            })
            .collect();

        for index in indices {
            self.state.dynamic_state.ai[index].apply_event(&AiEvent::Gunshot {
                position,
                radius: range_metres,
            });

            let _ = self.dispatch_ai_event(index, AiScriptEventType::Gunshot, position)?;
        }

        Ok(())
    }

    /// Restores player health from the medipack's authored per-round factor.
    fn fire_player_medipack(&mut self, weapon: &WeaponDefinition) -> Result<(), GameplayError> {
        let factor =
            required_weapon_real_extra(weapon, "Factor of human max damage to add for each round")?;

        self.session_player.player.heal_fraction(factor);

        Ok(())
    }

    /// Builds living AI actor hit spheres from loaded model collision bounds.
    pub(super) fn player_hitscan_targets(&self) -> Result<Vec<ActorTarget>, GameplayError> {
        let mut targets = Vec::new();

        for agent in &self.state.dynamic_state.ai {
            if agent.state == crate::systems::AiAgentState::Dead {
                continue;
            }

            // Guard-generator templates and unresolved soldier models can be
            // living gameplay agents without a world placement or collision
            // mesh. They have no hit sphere and must not abort shots against
            // world surfaces or other rendered actors.
            let Some(raw_task_index) = agent.target.soldier_raw_task_index else {
                continue;
            };
            let Some(bounds) = self
                .session_runtime
                .model_geometry
                .actor_collision_bounds
                .get(&raw_task_index)
                .copied()
            else {
                continue;
            };
            let valid = bounds.radius.is_finite()
                && bounds.radius > 0.0
                && bounds.center_offset.x.is_finite()
                && bounds.center_offset.y.is_finite()
                && bounds.center_offset.z.is_finite();

            if !valid {
                return Err(actor_bounds_error(&format!(
                    "living AI soldier task {raw_task_index} has malformed loaded model bounds"
                )));
            }

            let combatant = Combatant {
                id: agent.core.id,
                team: agent.core.team,
                health: agent.core.health,
                max_health: agent.vitals.max_health,
                dead: false,
            };
            let center = agent.position.offset_by(bounds.center_offset);

            targets.push(ActorTarget {
                combatant,
                center,
                radius: bounds.radius,
            });
        }

        Ok(targets)
    }

    /// Applies one player hit outcome to effects, AI health and soldier task state.
    fn apply_player_hit(
        &mut self,
        outcome: HitOutcome,
        tracer: Option<PendingTracer>,
        melee: bool,
        weapon_damage: f32,
    ) -> Result<(), GameplayError> {
        if let Some(tracer) = tracer {
            let end_fraction = if tracer.range > 0.0 {
                (outcome.distance / tracer.range).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            self.session_effects.effects.spawn_tracer(
                tracer.origin,
                outcome.point,
                tracer.colours.start,
                tracer.colours.end,
                0.0,
                end_fraction,
            );
        }

        let shot_selector = self.session_flow.flow.tick() ^ outcome.distance.to_bits();

        if outcome.ricochets {
            let sound = format!("riccochet_{}", (shot_selector % 4) + 1);

            self.queue_effect_sound(&sound, outcome.point, false);
        }

        if !melee {
            for (surface_index, surface) in outcome.surfaces.iter().enumerate() {
                let material_effect = surface.material_index.and_then(|index| {
                    self.session_definitions
                        .definitions
                        .material_by_index(index as i32)
                        .map(|material| {
                            material.impact_effect(
                                surface.penetrated,
                                shot_selector.wrapping_add(surface_index as u64),
                            )
                        })
                });

                if let Some(effect) = &material_effect {
                    self.queue_effect_sound(
                        effect.impact_sound.as_deref().unwrap_or(""),
                        surface.point,
                        false,
                    );
                }

                if let Some(placement_tag) = surface.object_tag {
                    self.break_world_object(
                        placement_tag,
                        surface.point,
                        outcome.direction,
                        weapon_damage,
                    );

                    continue;
                }

                if let Some(effect) = &material_effect {
                    self.session_effects.effects.spawn_material_impact(
                        surface.point,
                        surface.normal,
                        outcome.direction,
                        effect,
                    );
                }
            }
        }

        let Some(target_id) = outcome.target else {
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

        if melee {
            if !killed {
                let hit_sound = format!(
                    "ai_hit_{}",
                    self.session_runtime.combat_random.bounded(3) + 1
                );

                self.queue_effect_sound(&hit_sound, outcome.point, false);

                if self.target_is_base_human_soldier(target_id) {
                    self.queue_effect_sound("stab_01", outcome.point, false);
                }
            }

            return Ok(());
        }

        let material_effect = self
            .session_definitions
            .definitions
            .material_by_name("Flesh")
            .map(|material| material.surface_impact_effect(false, shot_selector));

        self.session_effects
            .effects
            .spawn_actor_impact(outcome.point, material_effect.as_ref());

        if let Some(effect) = &material_effect {
            self.queue_effect_sound(
                effect.impact_sound.as_deref().unwrap_or(""),
                outcome.point,
                false,
            );
        }

        Ok(())
    }

    /// Reports whether one hit agent uses the base `HumanSoldier` task family.
    fn target_is_base_human_soldier(&self, target_id: i32) -> bool {
        let Some(raw_task_index) = self
            .state
            .dynamic_state
            .ai
            .iter()
            .find(|agent| agent.core.id == target_id)
            .and_then(|agent| agent.target.soldier_raw_task_index)
        else {
            return false;
        };

        self.session_mission
            .mission
            .model_state
            .static_models
            .iter()
            .any(|record| {
                record.header.raw_task_index == raw_task_index
                    && record.kind == igix_mission::StaticModelKind::HumanSoldier
            })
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
                            .then(|| material.map(|material| material.wet_footstep_sound(index)))
                            .flatten(),
                    )
                }
                crate::player::PlayerMotionEventKind::Jump => (None, None),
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

            if matches!(event.kind, crate::player::PlayerMotionEventKind::Jump) {
                self.queue_effect_sound(PLAYER_JUMP_SOUND_NAME, event.position, false);
            }
        }
    }
}

/// Resolves authored ammo tracer start/end colours when rendering is enabled.
fn tracer_for_weapon(
    definitions: &crate::definitions::GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Option<TracerColours> {
    let ammo: &AmmoDefinition = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id)
        .filter(|ammo| ammo.render_tracer)?;

    Some(TracerColours {
        start: color_bytes_to_unit(ammo.start_color),
        end: color_bytes_to_unit(ammo.end_color),
    })
}

/// Converts one authored byte colour into normalized float channels.
fn color_bytes_to_unit(color: crate::definitions::ColorBytes) -> ColorRgb {
    ColorRgb {
        red: f32::from(color.red) / 255.0,
        green: f32::from(color.green) / 255.0,
        blue: f32::from(color.blue) / 255.0,
    }
}

/// Samples one uniform point inside the unit disk using rejection sampling.
fn sample_unit_disk(random: &mut PseudoRandomState) -> UnitDiskPoint {
    loop {
        let first = random.next_unit();
        let second = random.next_unit();
        let x = (first - 0.5) + (first - 0.5);
        let y = (second - 0.5) + (second - 0.5);

        if x * x + y * y <= 1.0 {
            return UnitDiskPoint { x, y };
        }
    }
}

/// Rotates one forward vector by a radial angle and azimuth around a circular cone.
fn cone_direction(forward: WorldVector, radial_angle: f64, azimuth: f64) -> WorldVector {
    let forward = forward.normalized();

    if radial_angle <= 0.0 {
        return forward;
    }

    let reference = if forward.y.abs() > 0.9 {
        WorldVector::horizontal(1.0, 0.0)
    } else {
        WorldVector::vertical(1.0)
    };
    let right = forward.cross(reference).normalized();
    let up = right.cross(forward).normalized();
    let tangent = right
        .scale(azimuth.cos())
        .offset_by(up.scale(azimuth.sin()));

    forward
        .scale(radial_angle.cos())
        .offset_by(tangent.scale(radial_angle.sin()))
        .normalized()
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

/// Reports whether one loaded weapon uses the binocular behavior task.
fn is_binocular_weapon(weapon: &WeaponDefinition) -> bool {
    weapon
        .weapon_task_type
        .name()
        .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_BINOCULAR"))
        || weapon
            .identity
            .script_constant
            .eq_ignore_ascii_case("WEAPON_ID_BINOCULARS")
}

/// Reads one required FOV angle extra and converts its half-angle tangent.
fn fov_tangent_extra(weapon: &WeaponDefinition, name: &str) -> Result<f64, GameplayError> {
    let degrees = f64::from(required_weapon_real_extra(weapon, name)?);

    if !degrees.is_finite() || degrees <= 0.0 || degrees >= 180.0 {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            weapon.identity.script_constant.as_str(),
            format!("{name} must be inside 0..180, found {degrees}"),
        ));
    }

    let tangent = (degrees * 0.5).to_radians().tan();

    if !tangent.is_finite() || tangent <= 0.0 {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            weapon.identity.script_constant.as_str(),
            format!("invalid {name} tangent for {degrees} degrees"),
        ));
    }

    Ok(tangent)
}

/// Resolves the loaded binocular default, minimum and maximum FOV tangents.
fn binocular_profile(weapon: &WeaponDefinition) -> Result<BinocularProfile, GameplayError> {
    let default_tangent = fov_tangent_extra(weapon, "Binocular - Default FOV (degrees)")?;
    let max_tangent = fov_tangent_extra(weapon, "Binocular - Max FOV (degrees)")?;
    let min_tangent = fov_tangent_extra(weapon, "Binocular - Min FOV (degrees)")?;

    if !(min_tangent <= default_tangent && default_tangent <= max_tangent) {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            weapon.identity.script_constant.as_str(),
            "Binocular - Min/Default/Max FOV (degrees) must be ordered".to_owned(),
        ));
    }

    Ok(BinocularProfile {
        default_tangent,
        min_tangent,
        max_tangent,
    })
}

/// Resolves the loaded zoom optic profile for one weapon task type.
fn zoom_profile(weapon: &WeaponDefinition) -> Result<Option<ZoomProfile>, GameplayError> {
    let Some(kind) = ZoomWeaponKind::from_weapon(weapon) else {
        return Ok(None);
    };
    let min_tangent = fov_tangent_extra(weapon, "Zoom - Min FOV (degrees)")?;

    Ok(Some(ZoomProfile {
        kind,
        min_tangent,
        step_factor: kind.step_factor(),
    }))
}

/// Builds one fail-closed missing or malformed actor collision bounds error.
fn actor_bounds_error(detail: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        "actor collision bounds",
        detail.to_owned(),
    )
}
