//! Loaded `StationaryGun` player mounts, weapon binding and fire state.

use igix_mission::{
    MissionData, StaticModelKind, StaticModelMotion, StaticModelRecord, TurretMotion,
};

use crate::coords::{MissionOriginExt, ObjectPositionExt};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::{CollisionWorld, PlayerInput, StationaryGunView, WorldVector};
use crate::systems::{StationaryGunLimits, StationaryGunMount, WeaponRuntime};

use super::GameplaySession;
use super::pickups::pickup_in_range;
use super::player_fire::ViewRecoil;

/// Projectile task type required by a player-mountable stationary gun.
const HITSCAN_TASK_TYPE: &str = "TASKTYPE_GUNSHOT";

/// Authored stationary gun mount data and mutable firing state.
#[derive(Debug)]
pub(super) struct StationaryGunSite {
    /// Mission task id of the stationary gun.
    task_id: i32,

    /// Render-local gun position in gameplay metres.
    position: WorldVector,

    /// Authored initial gun heading in degrees.
    initial_yaw_degrees: f64,

    /// Loaded pitch and yaw travel limits.
    limits: StationaryGunLimits,

    /// Resolved loaded weapon id.
    weapon_id: i32,

    /// Initial authored or weapon-default round count.
    initial_ammo: i32,

    /// Initial loaded weapon burst count.
    initial_burst: i32,

    /// Loaded weapon cadence and remaining round state.
    runtime: WeaponRuntime,

    /// Zero-based shot counter within the current trigger sequence.
    trigger_shots: i32,
}

impl StationaryGunSite {
    /// Resolves all mission stationary guns against loaded weapon and limit data.
    pub(super) fn build_all(
        mission: &MissionData,
        definitions: &crate::definitions::GameplayDefinitions,
    ) -> Result<Vec<Self>, GameplayError> {
        let origin = mission.mission_origin_engine();
        let mut sites = Vec::new();

        for record in &mission.model_state.static_models {
            if record.kind != StaticModelKind::StationaryGun {
                continue;
            }

            let StaticModelMotion::Turret { motion } = &record.motion else {
                return Err(invalid_stationary_gun(
                    record,
                    "is missing authored turret motion",
                ));
            };

            sites.push(build_site(record, motion, definitions, origin)?);
        }

        Ok(sites)
    }
}

/// Builds one validated stationary gun site from its mission record.
fn build_site(
    record: &StaticModelRecord,
    motion: &TurretMotion,
    definitions: &crate::definitions::GameplayDefinitions,
    origin: igix_core::EnginePosition,
) -> Result<StationaryGunSite, GameplayError> {
    let weapon = resolve_weapon(record, motion, definitions)?;
    let limits = resolve_limits(record, motion)?;
    let ammo = resolve_ammo(record, motion, weapon)?;
    let yaw = resolve_initial_yaw(record)?;
    let mut runtime = WeaponRuntime::for_weapon(weapon);

    runtime.clip = ammo;

    Ok(StationaryGunSite {
        task_id: record.header.task_id,
        position: record.position.object_to_local(origin),
        initial_yaw_degrees: yaw,
        limits,
        weapon_id: weapon.identity.weapon_id,
        initial_ammo: ammo,
        initial_burst: runtime.burst,
        runtime,
        trigger_shots: 0,
    })
}

/// Resolves the authored `Weapon ID` script constant against loaded definitions.
fn resolve_weapon<'a>(
    record: &StaticModelRecord,
    motion: &TurretMotion,
    definitions: &'a crate::definitions::GameplayDefinitions,
) -> Result<&'a crate::definitions::WeaponDefinition, GameplayError> {
    let constant = motion.weapon_model.trim();

    if constant.is_empty() {
        return Err(invalid_stationary_gun(record, "has an empty Weapon ID"));
    }

    let weapon = definitions
        .weapon_by_script_constant(constant)
        .ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                &record.header.script_name,
                format!(
                    "StationaryGun task {} references unknown Weapon ID '{}'",
                    record.header.task_id, constant
                ),
            )
        })?;

    if !weapon
        .projectile_task_type
        .name()
        .is_some_and(|name| name.eq_ignore_ascii_case(HITSCAN_TASK_TYPE))
    {
        return Err(invalid_stationary_gun(
            record,
            format!("weapon '{}' is not a {HITSCAN_TASK_TYPE} weapon", constant).as_str(),
        ));
    }

    Ok(weapon)
}

/// Validates the authored `Max up`, `Max down` and `Max sideways` angle fields.
fn resolve_limits(
    record: &StaticModelRecord,
    motion: &TurretMotion,
) -> Result<StationaryGunLimits, GameplayError> {
    let max_up = motion
        .max_up_degrees
        .ok_or_else(|| invalid_stationary_gun(record, "is missing Max up angle"))?;
    let max_down = motion
        .max_down_degrees
        .ok_or_else(|| invalid_stationary_gun(record, "is missing Max down angle"))?;
    let limits = StationaryGunLimits::from_authored(
        f64::from(max_up),
        f64::from(max_down),
        f64::from(motion.max_sideways_degrees),
    )
    .ok_or_else(|| invalid_stationary_gun(record, "has invalid aim limits"))?;

    Ok(limits)
}

/// Resolves the authored `Ammo` override or falls back to the loaded weapon capacity.
fn resolve_ammo(
    record: &StaticModelRecord,
    motion: &TurretMotion,
    weapon: &crate::definitions::WeaponDefinition,
) -> Result<i32, GameplayError> {
    let ammo = if motion.ammo >= 0 {
        motion.ammo
    } else if motion.ammo == -1 {
        weapon.ballistics.rounds_per_clip
    } else {
        return Err(invalid_stationary_gun(record, "has invalid Ammo"));
    };

    if ammo < 0 {
        return Err(invalid_stationary_gun(record, "resolved negative Ammo"));
    }

    Ok(ammo)
}

/// Derives the render-local camera heading from the authored gun orientation.
fn resolve_initial_yaw(record: &StaticModelRecord) -> Result<f64, GameplayError> {
    let orientation = record.orientation;

    if !orientation.first.is_finite()
        || !orientation.second.is_finite()
        || !orientation.third.is_finite()
    {
        return Err(invalid_stationary_gun(record, "has non-finite Orientation"));
    }

    Ok((f64::from(orientation.third) + std::f64::consts::FRAC_PI_2)
        .to_degrees()
        .rem_euclid(360.0))
}

/// Builds one invalid stationary-gun diagnostic.
fn invalid_stationary_gun(record: &StaticModelRecord, detail: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        &record.header.script_name,
        format!("StationaryGun task {} {detail}", record.header.task_id),
    )
}

impl GameplaySession {
    /// Returns the current player stationary-gun mount state.
    #[must_use]
    pub fn stationary_gun_mount(&self) -> &StationaryGunMount {
        &self.session_mount.mount
    }

    /// Attaches the player to one loaded stationary gun task when available.
    pub(crate) fn mount_stationary_gun(&mut self, task_id: i32) -> Result<bool, GameplayError> {
        if self.session_mount.mount.mounted() {
            return Ok(false);
        }

        let Some(index) = site_index(&self.session_mount.sites, task_id) else {
            return Ok(false);
        };

        if self
            .state
            .dynamic_state
            .ai
            .iter()
            .any(|agent| agent.core.gunner_task_id == Some(task_id))
        {
            return Ok(false);
        }

        let site = &self.session_mount.sites[index];

        self.session_mount.mount.attach(
            task_id,
            site.runtime.clip,
            site.initial_yaw_degrees,
            site.limits,
        );
        self.refresh_stationary_gun_view();

        Ok(true)
    }

    /// Detaches the player from an occupied stationary gun.
    pub(crate) fn dismount_stationary_gun(&mut self) {
        if let Some(task_id) = self.session_mount.mount.task_id
            && let Some(index) = site_index(&self.session_mount.sites, task_id)
        {
            self.session_mount.sites[index].runtime.clip = self.session_mount.mount.ammo.max(0);
            self.session_mount.sites[index].trigger_shots = 0;
        }

        self.session_mount.mount.detach();
        self.session_player.player.set_stationary_gun_view(None);
    }

    /// Resets loaded stationary guns and clears any active player mount.
    pub(super) fn reset_stationary_guns(&mut self) {
        self.session_mount.mount.detach();
        self.session_mount.interact_held = false;
        self.session_player.player.set_stationary_gun_view(None);

        for site in &mut self.session_mount.sites {
            site.runtime.clip = site.initial_ammo;
            site.runtime.burst = site.initial_burst;
            site.runtime.cooldown_ticks = 0;
            site.runtime.shots_fired = 0;
            site.runtime.reloading = false;
            site.trigger_shots = 0;
        }
    }

    /// Publishes the mounted gun camera override to the player controller.
    pub(super) fn refresh_stationary_gun_view(&mut self) {
        let view = self.session_mount.mount.task_id.and_then(|task_id| {
            let index = site_index(&self.session_mount.sites, task_id)?;
            let site = &self.session_mount.sites[index];

            Some(StationaryGunView {
                position: site.position,
                yaw_degrees: self.session_mount.mount.yaw_degrees,
                pitch_degrees: self.session_mount.mount.pitch_degrees,
            })
        });

        self.session_player.player.set_stationary_gun_view(view);
    }

    /// Handles mount and dismount interaction edges for the player.
    pub(super) fn handle_stationary_gun_interaction(
        &mut self,
        input: &PlayerInput,
        accepting_input: bool,
    ) -> Result<(), GameplayError> {
        let interact_pressed = input.interact && !self.session_mount.interact_held;

        self.session_mount.interact_held = input.interact;

        if !accepting_input || self.session_player.player.health() <= 0.0 {
            return Ok(());
        }

        if self.session_mount.mount.mounted() {
            if interact_pressed || input.jump {
                self.dismount_stationary_gun();
            }

            return Ok(());
        }

        if !interact_pressed {
            return Ok(());
        }

        if let Some(task_id) = self.nearest_stationary_gun_task() {
            let _ = self.mount_stationary_gun(task_id)?;
        }

        Ok(())
    }

    /// Finds the nearest loaded stationary gun in pickup interaction range.
    fn nearest_stationary_gun_task(&self) -> Option<i32> {
        let position = self.session_player.player.position();
        let mut best: Option<(i32, f64)> = None;

        for site in &self.session_mount.sites {
            let occupied = self
                .state
                .dynamic_state
                .ai
                .iter()
                .any(|agent| agent.core.gunner_task_id == Some(site.task_id));

            if occupied || !pickup_in_range(position, site.position) {
                continue;
            }

            let distance = position.minus(site.position).length();

            if best.is_none_or(|(_, current)| distance < current) {
                best = Some((site.task_id, distance));
            }
        }

        best.map(|(task_id, _)| task_id)
    }

    /// Advances loaded stationary-gun firing, cadence, recoil and audio while mounted.
    pub(super) fn advance_stationary_gun_weapon(
        &mut self,
        input: &PlayerInput,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        if !self.session_mount.mount.mounted() {
            return Ok(());
        }

        let Some(task_id) = self.session_mount.mount.task_id else {
            return Ok(());
        };
        let Some(index) = site_index(&self.session_mount.sites, task_id) else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                "StationaryGun",
                format!("mounted stationary gun task {task_id} has no loaded site"),
            ));
        };

        let tick = tick_mounted_weapon(&mut self.session_mount.sites[index], input.fire);

        self.session_mount.mount.ammo = tick.clip;

        let mut recoil = ViewRecoil::default();

        if tick.fired {
            let weapon = self
                .session_definitions
                .definitions
                .weapon_by_id(tick.weapon_id)
                .cloned()
                .ok_or_else(|| {
                    GameplayError::without_offset(
                        GameplayErrorKind::UnknownDefinition,
                        "StationaryGun",
                        format!("stationary gun weapon id {} is not loaded", tick.weapon_id),
                    )
                })?;

            recoil = self.fire_player_hitscan(&weapon, tick.trigger_shot, world)?;
        }

        self.session_player
            .player
            .apply_weapon_recoil(recoil.pitch_degrees, recoil.yaw_degrees);
        self.refresh_stationary_gun_view();
        self.session_camera.last_camera = self.session_player.player.camera_pose(world);
        self.update_mounted_fire_loop(input, tick.weapon_id, tick.clip, tick.burst);

        Ok(())
    }
}

/// One mounted gun runtime tick result used to drive firing and sound state.
struct MountedWeaponTick {
    /// Whether a round fired on this tick.
    fired: bool,

    /// Remaining loaded round count.
    clip: i32,

    /// Remaining burst round count.
    burst: i32,

    /// Loaded weapon id being fired.
    weapon_id: i32,

    /// Zero-based trigger shot index for this firing sequence.
    trigger_shot: i32,
}

/// Advances one mounted gun runtime tick and returns fire state and shot counters.
fn tick_mounted_weapon(site: &mut StationaryGunSite, trigger: bool) -> MountedWeaponTick {
    if !trigger {
        site.trigger_shots = 0;
        site.runtime.burst = site.initial_burst;
    }

    let fired = site.runtime.tick(trigger, false);
    let trigger_shot = site.trigger_shots;

    if fired {
        site.trigger_shots = site.trigger_shots.saturating_add(1);
    }

    MountedWeaponTick {
        fired,
        clip: site.runtime.clip,
        burst: site.runtime.burst,
        weapon_id: site.weapon_id,
        trigger_shot,
    }
}

/// Finds one loaded stationary gun by task id.
fn site_index(sites: &[StationaryGunSite], task_id: i32) -> Option<usize> {
    sites.iter().position(|site| site.task_id == task_id)
}
