//! Player primary weapon runtime and hitscan damage application.

use std::collections::BTreeMap;

use igix_mission::MissionData;

use crate::definitions::{
    GameplayDefinitions, PlayerActionAnimation, WeaponDefinition, WeaponFireClipDurations,
};
use crate::error::GameplayError;
use crate::player::{PlayerInput, ViewModelRotation, WeaponHud};
use crate::systems::{Inventory, WeaponRuntime};

use super::GameplaySession;
use super::player_fire::weapon_fire_supported;
use super::player_loadout::{PlayerLoadout, ReloadContext};
use super::player_m203::PlayerM203Projectile;

mod cursors;

use cursors::CategoryCursors;

/// Recovered gun-flame visibility window in 30 Hz screen ticks.
///
/// `GunFlameScriptEvent` keeps the flash active while the parent gun's last
/// shot tick is at most one tick behind the current screen tick.
const MUZZLE_FLASH_TICKS: i32 = 2;

/// Recovered view-model lowering X rotation target in radians.
const VIEW_MODEL_HOLSTER_X_RADIANS: f32 = -0.610_865_24;

/// Recovered view-model lowering Z rotation target in radians.
const VIEW_MODEL_HOLSTER_Z_RADIANS: f32 = -0.349_065_87;

/// Recovered per-update view-model lowering X rotation step in radians.
const VIEW_MODEL_HOLSTER_STEP_X: f32 = 0.058_177_643;

/// Recovered per-update view-model lowering Z rotation step in radians.
const VIEW_MODEL_HOLSTER_STEP_Z: f32 = 0.033_244_367;

/// Recovered holster/equip phase duration: eleven 30 Hz updates.
const VIEW_MODEL_SWITCH_PHASE_SECONDS: f32 = 11.0 / 30.0;

/// Reports whether one loaded weapon uses the recovered knife-stab action family.
fn is_knife_weapon(weapon: &WeaponDefinition) -> bool {
    weapon
        .projectile_task_type
        .name()
        .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_KNIFESTAB"))
}

/// Current player action animation state, restart counter and muzzle flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FireAnimationState {
    /// Current recovered player action animation state.
    state: PlayerActionAnimation,

    /// Counter incremented for each fired shot that restarts its fire animation.
    serial: u64,

    /// Remaining 30 Hz combat ticks showing the recovered muzzle flash.
    muzzle_flash_ticks: i32,
}

impl Default for FireAnimationState {
    fn default() -> Self {
        Self {
            state: PlayerActionAnimation::Stand,
            serial: 0,
            muzzle_flash_ticks: 0,
        }
    }
}

/// Non-skippable weapon holster/equip animation phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WeaponSwitchPhase {
    /// Weapon is held ready.
    #[default]
    Ready,

    /// Old weapon lowers before installing the pending weapon.
    Lowering {
        /// Owned weapon id installed when lowering completes.
        target_weapon_id: i32,
    },

    /// New weapon finishes raising back to the ready pose.
    Equipping,
}

/// Recovered view-model holster/equip rotation state.
#[derive(Debug, Clone, Copy, Default)]
struct WeaponSwitchState {
    /// Current holster/equip animation phase.
    phase: WeaponSwitchPhase,

    /// Current view-model X rotation offset in radians.
    aim_x_radians: f32,

    /// Current view-model Z rotation offset in radians.
    aim_z_radians: f32,

    /// Elapsed seconds inside the current holster or equip phase.
    phase_elapsed_seconds: f32,
}

impl WeaponSwitchState {
    /// Reports whether a holster or equip animation is still running.
    fn active(self) -> bool {
        self.phase != WeaponSwitchPhase::Ready
    }
}

/// Steps one aim angle toward a target without overshoot.
fn step_aim_value(current: f32, target: f32, step: f32) -> f32 {
    if target < current {
        (current - step).max(target)
    } else if target > current {
        (current + step).min(target)
    } else {
        current
    }
}

/// Converts one loaded clip duration in seconds to ceiling 30 Hz ticks.
fn clip_ticks(seconds: f32) -> i32 {
    if seconds.is_finite() && seconds > 0.0 {
        (f64::from(seconds) * 30.0).ceil().max(1.0) as i32
    } else {
        0
    }
}

/// Active reload timers, queued switch and authored clip durations.
#[derive(Debug, Clone, Default)]
struct ReloadState {
    /// Remaining reload ticks before the active magazine refills.
    remaining_ticks: i32,

    /// Remaining ticks until the active reload animation finishes.
    animation_remaining_ticks: i32,

    /// Owned weapon id queued by a switch input during an active reload.
    pending_weapon_switch: Option<i32>,

    /// Loaded reload-animation durations in 30 Hz ticks keyed by weapon id.
    clip_duration_ticks: BTreeMap<i32, i32>,
}

impl ReloadState {
    /// Reports whether reload or its animation still locks weapon actions.
    fn locks_actions(&self, runtime_reloading: bool) -> bool {
        self.remaining_ticks > 0 || self.animation_remaining_ticks > 0 || runtime_reloading
    }

    /// Reports whether either reload timer is counting down.
    fn timers_active(&self) -> bool {
        self.remaining_ticks > 0 || self.animation_remaining_ticks > 0
    }
}

/// Toggleable optic aim state tied to the active weapon id.
#[derive(Debug, Clone, Copy, Default)]
struct PlayerAimState {
    /// Whether zoom/aim mode is currently active.
    active: bool,

    /// Weapon whose aim state is tracked.
    weapon_id: Option<i32>,
}

/// Loaded knife `FireAnim1..3` clip durations converted to 30 Hz ticks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct KnifeClipTicks {
    /// `FireAnim1` duration in 30 Hz ticks.
    primary: i32,

    /// `FireAnim2` duration in 30 Hz ticks.
    secondary: i32,

    /// `FireAnim3` duration in 30 Hz ticks.
    tertiary: i32,
}

impl KnifeClipTicks {
    /// Resolves one variant's duration in 30 Hz ticks.
    fn for_variant(self, variant: u8) -> i32 {
        match variant {
            0 => self.primary,
            1 => self.secondary,
            _ => self.tertiary,
        }
    }
}

/// Knife burst action-variant cycle and loaded `FireAnim1..3` clip clocks.
#[derive(Debug, Clone, Default)]
struct KnifeActionState {
    /// Next zero-based action variant to use in the active burst cycle.
    next_variant: u8,

    /// Currently playing action variant, or `None` when no swing is active.
    active_variant: Option<u8>,

    /// Remaining 30 Hz ticks in the currently playing action clip.
    animation_remaining_ticks: i32,

    /// Loaded `FireAnim1..3` durations in 30 Hz ticks keyed by weapon id.
    clip_duration_ticks: BTreeMap<i32, KnifeClipTicks>,

    /// Active weapon id owning the accumulated burst counters.
    weapon_id: Option<i32>,
}

impl KnifeActionState {
    /// Synchronizes the active weapon and advances the current swing completion clock.
    fn advance(&mut self, active_weapon_id: Option<i32>) {
        if self.weapon_id != active_weapon_id {
            self.weapon_id = active_weapon_id;
            self.reset_cycle();
        }

        let Some(_) = self.active_variant else {
            return;
        };

        if self.animation_remaining_ticks > 0 {
            self.animation_remaining_ticks -= 1;

            if self.animation_remaining_ticks > 0 {
                return;
            }
        }

        self.reset_cycle();
    }

    /// Clears the active swing and resets the burst cycle to variant zero.
    fn reset_cycle(&mut self) {
        self.next_variant = 0;
        self.active_variant = None;
        self.animation_remaining_ticks = 0;
    }

    /// Reports whether the recovered burst state may request another stab.
    fn can_request(&self) -> bool {
        self.active_variant.is_none() || self.next_variant < 3
    }

    /// Selects the current variant for one fired stab and starts its clip clock.
    fn record_shot(&mut self, weapon_id: i32) -> u8 {
        let variant = self.next_variant.min(2);

        self.next_variant = variant.saturating_add(1).min(3);
        self.active_variant = Some(variant);
        self.animation_remaining_ticks = self
            .clip_duration_ticks
            .get(&weapon_id)
            .map_or(0, |durations| durations.for_variant(variant));

        variant
    }
}

/// Player firing and knife burst action animation state.
#[derive(Debug, Clone, Default)]
struct ActionAnimationState {
    /// Current recovered player action animation state and restart counter.
    fire: FireAnimationState,

    /// Knife action-variant burst cycle and clip clocks.
    knife: KnifeActionState,
}

/// One resolved player trigger shot for the firing metadata layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PlayerShot {
    /// Loaded weapon id that fired this round.
    pub(super) weapon_id: i32,

    /// Zero-based shot index since the current trigger sequence began.
    pub(super) trigger_shot_index: i32,

    /// Selected zero-based knife action variant when this shot is a knife stab.
    pub(super) knife_variant: Option<u8>,
}

/// Player weapon runtimes, owned loadout, reserve inventory and selection cursors.
#[derive(Debug, Clone)]
pub(super) struct PlayerCombat {
    /// Per-weapon runtime states for all owned weapons in loadout order.
    weapons: Vec<WeaponRuntime>,

    /// Index of the active weapon in `weapons`.
    active_index: Option<usize>,

    /// Active reload timers, queued switch and loaded clip durations.
    reload: ReloadState,

    /// Non-skippable holster/equip view-model animation state.
    weapon_switch: WeaponSwitchState,

    /// Category slot whose cursor was last advanced.
    active_category: Option<usize>,

    /// Shared reserve ammunition inventory keyed by ammo id.
    inventory: Inventory,

    /// Per-category selection cursors from zero through eight.
    category_cursors: CategoryCursors,

    /// Rounds fired since the active trigger sequence began.
    trigger_shots: i32,

    /// Whether alternate fire was held on the previous tick.
    alternate_fire_held: bool,

    /// Toggleable weapon aim/scope state.
    aim: PlayerAimState,

    /// In-flight M16A2 M203 projectiles launched by secondary fire.
    m203_projectiles: Vec<PlayerM203Projectile>,

    /// Current recovered player action animation state, serial and knife burst cycle.
    action_animation: ActionAnimationState,
}

impl PlayerCombat {
    /// Initializes owned weapon runtimes, mission ammo reserves and limits from data.
    pub(super) fn from_definitions(
        definitions: &GameplayDefinitions,
        mission: &MissionData,
    ) -> Result<Self, GameplayError> {
        let loadout = PlayerLoadout::load(definitions, mission)?;

        Ok(Self {
            weapons: loadout.weapons,
            active_index: loadout.active_index,
            reload: ReloadState::default(),
            weapon_switch: WeaponSwitchState::default(),
            active_category: None,
            inventory: loadout.inventory,
            category_cursors: CategoryCursors::default(),
            trigger_shots: 0,
            alternate_fire_held: false,
            aim: PlayerAimState::default(),
            m203_projectiles: Vec::new(),
            action_animation: ActionAnimationState::default(),
        })
    }

    /// Adds reserve ammunition to the shared inventory.
    pub(super) fn add_ammo(&mut self, ammo_id: i32, amount: i32) {
        self.inventory.add_ammo(ammo_id, amount);
    }

    /// Installs loaded reload-clip durations in seconds keyed by weapon id.
    pub(super) fn set_reload_clip_durations(&mut self, durations: BTreeMap<i32, f32>) {
        self.reload.clip_duration_ticks = durations
            .into_iter()
            .filter(|(_, seconds)| seconds.is_finite() && *seconds > 0.0)
            .map(|(weapon_id, seconds)| {
                let ticks = (f64::from(seconds) * 30.0).ceil().max(1.0) as i32;

                (weapon_id, ticks)
            })
            .collect();
    }

    /// Copies host-installed reload and action clip durations for retry or mission changes.
    pub(super) fn copy_clip_durations_from(&mut self, source: &Self) {
        self.reload
            .clip_duration_ticks
            .clone_from(&source.reload.clip_duration_ticks);
        self.action_animation
            .knife
            .clip_duration_ticks
            .clone_from(&source.action_animation.knife.clip_duration_ticks);
    }

    /// Installs loaded knife `FireAnim1..3` clip durations in seconds keyed by weapon id.
    pub(super) fn set_action_clip_durations(
        &mut self,
        durations: BTreeMap<i32, WeaponFireClipDurations>,
    ) {
        self.action_animation.knife.clip_duration_ticks = durations
            .into_iter()
            .map(|(weapon_id, durations)| {
                (
                    weapon_id,
                    KnifeClipTicks {
                        primary: clip_ticks(durations.primary),
                        secondary: clip_ticks(durations.secondary),
                        tertiary: clip_ticks(durations.tertiary),
                    },
                )
            })
            .collect();
    }

    /// Reports one alternate-fire press edge for secondary weapon actions.
    pub(super) fn alternate_fire_pressed(&mut self, alternate_fire: bool) -> bool {
        let pressed = alternate_fire && !self.alternate_fire_held;

        self.alternate_fire_held = alternate_fire;

        pressed
    }

    /// Resets toggleable aim state when the active weapon changes.
    pub(super) fn sync_aim_weapon(&mut self, active_weapon_id: Option<i32>) -> bool {
        if self.aim.weapon_id == active_weapon_id {
            return false;
        }

        self.aim.weapon_id = active_weapon_id;
        self.aim.active = false;

        true
    }

    /// Reports whether toggleable weapon aim/scope mode is active.
    pub(super) fn aim_active(&self) -> bool {
        self.aim.active
    }

    /// Sets toggleable weapon aim/scope mode.
    pub(super) fn set_aim_active(&mut self, active: bool) {
        self.aim.active = active;
    }

    /// Consumes one reserve ammunition round when the loaded reserve has it.
    pub(super) fn take_reserve_ammo(&mut self, ammo_id: i32) -> bool {
        self.inventory.take_round(ammo_id)
    }

    /// Moves in-flight M203 projectiles out for device advancement.
    pub(super) fn take_m203_projectiles(&mut self) -> Vec<PlayerM203Projectile> {
        std::mem::take(&mut self.m203_projectiles)
    }

    /// Restores remaining M203 projectiles after device advancement.
    pub(super) fn restore_m203_projectiles(&mut self, projectiles: Vec<PlayerM203Projectile>) {
        self.m203_projectiles = projectiles;
    }

    /// Queues one newly launched M203 projectile.
    pub(super) fn push_m203_projectile(&mut self, projectile: PlayerM203Projectile) {
        self.m203_projectiles.push(projectile);
    }

    /// Returns the active in-flight M203 projectiles.
    pub(super) fn m203_projectiles(&self) -> &[PlayerM203Projectile] {
        &self.m203_projectiles
    }

    /// Grants one picked-up weapon, adding reserve ammo when it is already owned.
    pub(super) fn collect_weapon(
        &mut self,
        definitions: &GameplayDefinitions,
        weapon: &crate::definitions::WeaponDefinition,
    ) {
        if self
            .weapons
            .iter()
            .any(|runtime| runtime.weapon_id == weapon.identity.weapon_id)
        {
            if let Some(ammo) = definitions.ammo_for_weapon(weapon) {
                self.inventory
                    .add_ammo(ammo.ammo_id, weapon.ballistics.rounds_per_clip.max(0));
            }

            return;
        }

        self.weapons.push(WeaponRuntime::for_weapon(weapon));

        if self.active_index.is_none() {
            self.active_index = Some(self.weapons.len() - 1);
        }
    }

    /// Reports whether the player currently owns one loaded weapon id.
    #[cfg(test)]
    pub(super) fn owns_weapon(&self, weapon_id: i32) -> bool {
        self.weapons
            .iter()
            .any(|runtime| runtime.weapon_id == weapon_id)
    }

    /// Returns the current recovered player action animation state.
    pub(super) fn animation_state(&self) -> PlayerActionAnimation {
        self.action_animation.fire.state
    }

    /// Increments the fire animation restart counter and restarts the muzzle flash.
    pub(super) fn restart_fire_animation(&mut self, state: PlayerActionAnimation) {
        self.action_animation.fire.state = state;
        self.action_animation.fire.serial = self.action_animation.fire.serial.wrapping_add(1);
        self.action_animation.fire.muzzle_flash_ticks = MUZZLE_FLASH_TICKS;
    }

    /// Returns the fire animation restart counter.
    pub(super) fn fire_animation_serial(&self) -> u64 {
        self.action_animation.fire.serial
    }

    /// Reports whether the recovered muzzle flash is visible this tick.
    pub(super) fn muzzle_flash_visible(&self) -> bool {
        self.action_animation.fire.muzzle_flash_ticks > 0
    }

    /// Returns the active weapon runtime state.
    pub(super) fn weapon(&self) -> Option<&WeaponRuntime> {
        self.active_index.and_then(|index| self.weapons.get(index))
    }

    /// Reports whether reload or holster/equip currently blocks weapon actions.
    pub(super) fn blocks_weapon_actions(&self) -> bool {
        self.reload.timers_active()
            || self.weapon().is_some_and(|runtime| runtime.reloading)
            || self.weapon_switch.active()
    }

    /// Returns the active weapon id when one exists.
    fn active_weapon_id(&self) -> Option<i32> {
        self.weapon().map(|runtime| runtime.weapon_id)
    }

    /// Advances reload, switching and trigger state for one tick.
    pub(super) fn advance(
        &mut self,
        definitions: &GameplayDefinitions,
        input: &PlayerInput,
    ) -> Option<PlayerShot> {
        self.action_animation.fire.muzzle_flash_ticks = self
            .action_animation
            .fire
            .muzzle_flash_ticks
            .saturating_sub(1);

        let active_weapon_id = self.active_weapon_id();

        self.action_animation.knife.advance(active_weapon_id);

        let shot = self.advance_weapon(definitions, input);

        self.update_animation_state(input, shot);

        shot
    }

    /// Updates the recovered action animation state from the tick result.
    fn update_animation_state(&mut self, input: &PlayerInput, shot: Option<PlayerShot>) {
        if self.weapon_switch.active() {
            self.action_animation.fire.state = PlayerActionAnimation::Stand;

            return;
        }

        if self.reload.timers_active() || self.weapon().is_some_and(|runtime| runtime.reloading) {
            self.action_animation.fire.state = PlayerActionAnimation::Reload;

            return;
        }

        if let Some(shot) = shot {
            let state = match shot.knife_variant {
                Some(index) => PlayerActionAnimation::Variant { index },
                None => PlayerActionAnimation::Fire,
            };

            self.restart_fire_animation(state);

            return;
        }

        if input.fire
            && matches!(
                self.action_animation.fire.state,
                PlayerActionAnimation::Fire | PlayerActionAnimation::Variant { .. }
            )
        {
            return;
        }

        let moving = input.forward || input.backward || input.left || input.right;
        let crouched = input.crouch;

        self.action_animation.fire.state = match (crouched, moving) {
            (true, true) => PlayerActionAnimation::CrouchRun,
            (true, false) => PlayerActionAnimation::Crouch,
            (false, true) => PlayerActionAnimation::Run,
            (false, false) => PlayerActionAnimation::Stand,
        };
    }

    /// Runs the reload, switching and trigger state transition.
    fn advance_weapon(
        &mut self,
        definitions: &GameplayDefinitions,
        input: &PlayerInput,
    ) -> Option<PlayerShot> {
        if !input.fire {
            self.trigger_shots = 0;
            self.reset_active_burst(definitions);
        }

        let reload_ticking = self.reload.remaining_ticks > 0;
        let animation_ticking = self.reload.animation_remaining_ticks > 0;
        let reload_locked = self
            .reload
            .locks_actions(self.weapon().is_some_and(|runtime| runtime.reloading));

        if reload_locked {
            self.queue_reload_switch(definitions, input);
            self.advance_reload_timers(definitions, reload_ticking, animation_ticking);

            return None;
        }

        if self.weapon_switch.active() {
            return None;
        }

        if let Some(target) = self
            .reload
            .pending_weapon_switch
            .take()
            .or_else(|| self.resolve_switch_input(definitions, input))
        {
            self.begin_weapon_switch(target);

            return None;
        }

        let clip = self.weapon().map_or(0, |runtime| runtime.clip);

        if input.reload || (input.fire && clip == 0) {
            self.begin_reload(definitions);
        }

        if self.reload.timers_active() {
            self.advance_reload_timers(definitions, reload_ticking, animation_ticking);

            return None;
        }

        if input.fire
            && self
                .weapon()
                .is_some_and(|runtime| runtime.clip == 0 && !runtime.reloading)
            && let Some(target) = self.cycle_target(definitions, 1)
        {
            self.active_category = None;
            self.begin_weapon_switch(target);

            return None;
        }

        let index = self.active_index?;
        let weapon_id = self.weapons.get(index)?.weapon_id;
        let weapon = definitions.weapon_by_id(weapon_id)?;

        if !weapon_fire_supported(weapon) {
            return None;
        }

        let knife = is_knife_weapon(weapon);
        let knife_ready = !knife || self.action_animation.knife.can_request();

        if knife
            && knife_ready
            && let Some(runtime) = self.weapons.get_mut(index)
        {
            // The recovered knife burst state requests another stab while fire is
            // held and the active variant cycle has not reached variant three.
            runtime.burst = runtime.burst.max(1);
        }

        let runtime = self.weapons.get_mut(index)?;

        if runtime.tick(input.fire && knife_ready, false) {
            let knife_variant = knife.then(|| self.action_animation.knife.record_shot(weapon_id));
            let shot = PlayerShot {
                weapon_id: runtime.weapon_id,
                trigger_shot_index: self.trigger_shots,
                knife_variant,
            };

            self.trigger_shots = self.trigger_shots.saturating_add(1);

            Some(shot)
        } else {
            None
        }
    }

    /// Queues one weapon switch requested while reload still locks actions.
    fn queue_reload_switch(&mut self, definitions: &GameplayDefinitions, input: &PlayerInput) {
        if self.reload.pending_weapon_switch.is_none() {
            self.reload.pending_weapon_switch = self.resolve_switch_input(definitions, input);
        }
    }

    /// Resolves one switch input into a target weapon id without activating it.
    fn resolve_switch_input(
        &mut self,
        definitions: &GameplayDefinitions,
        input: &PlayerInput,
    ) -> Option<i32> {
        if let Some(slot) = input.weapon.weapon_category {
            return self.category_target(definitions, usize::from(slot));
        }

        let direction = if input.weapon.next_weapon {
            1
        } else if input.weapon.previous_weapon {
            -1
        } else {
            return None;
        };
        let target = self.cycle_target(definitions, direction)?;

        self.active_category = None;

        Some(target)
    }

    /// Advances both reload countdown timers when active.
    fn advance_reload_timers(
        &mut self,
        definitions: &GameplayDefinitions,
        reload_ticking: bool,
        animation_ticking: bool,
    ) {
        if reload_ticking {
            self.reload.remaining_ticks -= 1;

            if self.reload.remaining_ticks == 0 {
                self.finish_reload(definitions);
            }
        }

        if animation_ticking {
            self.reload.animation_remaining_ticks -= 1;
        }

        if let Some(index) = self.active_index
            && let Some(runtime) = self.weapons.get_mut(index)
        {
            runtime.tick(false, false);
        }
    }

    /// Starts the non-skippable holster phase for one pending weapon.
    fn begin_weapon_switch(&mut self, target_weapon_id: i32) {
        if target_weapon_id == self.active_weapon_id().unwrap_or(-1) {
            return;
        }

        self.weapon_switch.phase = WeaponSwitchPhase::Lowering { target_weapon_id };
        self.weapon_switch.phase_elapsed_seconds = 0.0;
    }

    /// Advances the recovered holster/equip animation by real frame delta.
    ///
    /// Angles follow the recovered per-update angular steps at the same
    /// 11-update phase duration, interpolated continuously for any frame rate.
    pub(super) fn advance_weapon_switch_frame(&mut self, delta_seconds: f64) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 || !self.weapon_switch.active() {
            return;
        }

        let mut remaining = delta_seconds as f32;

        while remaining > 0.0 {
            let phase_remaining =
                VIEW_MODEL_SWITCH_PHASE_SECONDS - self.weapon_switch.phase_elapsed_seconds;

            if remaining < phase_remaining {
                self.weapon_switch.phase_elapsed_seconds += remaining;
                self.update_weapon_switch_angles();
                break;
            }

            remaining -= phase_remaining.max(0.0);
            self.weapon_switch.phase_elapsed_seconds = VIEW_MODEL_SWITCH_PHASE_SECONDS;
            self.update_weapon_switch_angles();
            self.finish_weapon_switch_phase();

            if !self.weapon_switch.active() {
                break;
            }
        }
    }

    /// Samples lower/equip rotation angles from the current phase elapsed time.
    fn update_weapon_switch_angles(&mut self) {
        let elapsed = self.weapon_switch.phase_elapsed_seconds;

        match self.weapon_switch.phase {
            WeaponSwitchPhase::Ready => {}
            WeaponSwitchPhase::Lowering { .. } => {
                self.weapon_switch.aim_x_radians = step_aim_value(
                    0.0,
                    VIEW_MODEL_HOLSTER_X_RADIANS,
                    VIEW_MODEL_HOLSTER_STEP_X * 30.0 * elapsed,
                );
                self.weapon_switch.aim_z_radians = step_aim_value(
                    0.0,
                    VIEW_MODEL_HOLSTER_Z_RADIANS,
                    VIEW_MODEL_HOLSTER_STEP_Z * 30.0 * elapsed,
                );
            }
            WeaponSwitchPhase::Equipping => {
                self.weapon_switch.aim_x_radians = step_aim_value(
                    VIEW_MODEL_HOLSTER_X_RADIANS,
                    0.0,
                    VIEW_MODEL_HOLSTER_STEP_X * 30.0 * elapsed,
                );
                self.weapon_switch.aim_z_radians = step_aim_value(
                    VIEW_MODEL_HOLSTER_Z_RADIANS,
                    0.0,
                    VIEW_MODEL_HOLSTER_STEP_Z * 30.0 * elapsed,
                );
            }
        }
    }

    /// Completes the current holster or equip phase and starts the next.
    fn finish_weapon_switch_phase(&mut self) {
        match self.weapon_switch.phase {
            WeaponSwitchPhase::Ready => {}
            WeaponSwitchPhase::Lowering { target_weapon_id } => {
                self.weapon_switch.aim_x_radians = VIEW_MODEL_HOLSTER_X_RADIANS;
                self.weapon_switch.aim_z_radians = VIEW_MODEL_HOLSTER_Z_RADIANS;
                self.activate_weapon(target_weapon_id);
                self.weapon_switch.phase = WeaponSwitchPhase::Equipping;
                self.weapon_switch.phase_elapsed_seconds = 0.0;
            }
            WeaponSwitchPhase::Equipping => {
                self.weapon_switch.aim_x_radians = 0.0;
                self.weapon_switch.aim_z_radians = 0.0;
                self.weapon_switch.phase = WeaponSwitchPhase::Ready;
                self.weapon_switch.phase_elapsed_seconds = 0.0;
            }
        }
    }

    /// Restores the active weapon's authored per-burst round allowance.
    fn reset_active_burst(&mut self, definitions: &GameplayDefinitions) {
        let Some(index) = self.active_index else {
            return;
        };
        let Some(runtime) = self.weapons.get_mut(index) else {
            return;
        };
        let Some(weapon) = definitions.weapon_by_id(runtime.weapon_id) else {
            return;
        };

        runtime.burst = weapon.ballistics.max_rounds_per_burst.max(1);
    }

    /// Resolves the active weapon reload context when one exists.
    fn active_reload(
        &self,
        definitions: &GameplayDefinitions,
        weapon_id: i32,
    ) -> Option<ReloadContext> {
        ReloadContext::resolve(definitions, weapon_id, &self.inventory)
    }

    /// Starts an authored-duration reload when reserve ammunition exists.
    fn begin_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(index) = self.active_index else {
            return;
        };
        let runtime = &self.weapons[index];

        if runtime.reloading || self.reload.timers_active() {
            return;
        }

        let Some(reload) = self.active_reload(definitions, runtime.weapon_id) else {
            return;
        };
        let clip = runtime.clip;

        if reload.capacity <= 0 || clip >= reload.capacity || reload.reserve <= 0 {
            return;
        }

        let weapon_id = self.weapons[index].weapon_id;

        if let Some(runtime) = self.weapons.get_mut(index) {
            runtime.reloading = true;
        }

        self.reload.remaining_ticks = reload.duration_ticks;
        self.reload.animation_remaining_ticks = self
            .reload
            .clip_duration_ticks
            .get(&weapon_id)
            .copied()
            .unwrap_or(0);
    }

    /// Refills the magazine from reserve ammunition when reload finishes.
    fn finish_reload(&mut self, definitions: &GameplayDefinitions) {
        let Some(index) = self.active_index else {
            return;
        };
        self.weapons[index].reloading = false;

        let weapon_id = self.weapons[index].weapon_id;
        let Some(reload) = self.active_reload(definitions, weapon_id) else {
            return;
        };
        let runtime = &mut self.weapons[index];
        let loaded = (reload.capacity - runtime.clip)
            .max(0)
            .min(reload.reserve.max(0));

        if loaded > 0 {
            self.inventory
                .ammo
                .insert(reload.ammo_id, reload.reserve - loaded);
            runtime.clip += loaded;
        }
    }

    /// Resolves the next selectable cycle weapon without activating it.
    fn cycle_target(&self, definitions: &GameplayDefinitions, direction: i32) -> Option<i32> {
        let cycle = &definitions.player.weapon_cycle;
        let count = cycle.len();

        if count == 0 || self.weapons.is_empty() {
            return None;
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

            return Some(candidate);
        }

        None
    }

    /// Resolves one category selection target and advances the group cursor.
    fn category_target(&mut self, definitions: &GameplayDefinitions, group: usize) -> Option<i32> {
        let category = definitions.player.categories.get(group)?;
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
            return None;
        }

        if self.active_category != Some(group) {
            self.active_category = Some(group);
            self.category_cursors.set_cursor(group, 0);
        }

        let cursor = self.category_cursors.cursor(group) % candidates.len();
        let target = candidates[cursor];

        self.category_cursors
            .set_cursor(group, (cursor + 1) % candidates.len());

        (Some(target) != self.active_weapon_id()).then_some(target)
    }

    /// Reports whether one weapon can be selected given its ammo state.
    fn weapon_selectable(&self, definitions: &GameplayDefinitions, weapon_id: i32) -> bool {
        let Some(weapon) = definitions.weapon_by_id(weapon_id) else {
            return false;
        };

        if weapon.presentation.selectable_when_empty {
            return true;
        }

        let Some(runtime) = self
            .weapons
            .iter()
            .find(|runtime| runtime.weapon_id == weapon_id)
        else {
            return false;
        };
        let reserve = definitions
            .ammo_for_weapon(weapon)
            .and_then(|ammo| self.inventory.ammo.get(&ammo.ammo_id).copied())
            .unwrap_or(0);

        runtime.clip.max(0).saturating_add(reserve.max(0)) > 0
    }

    /// Activates one owned weapon runtime after any prior reload completed.
    fn activate_weapon(&mut self, weapon_id: i32) {
        let Some(index) = self
            .weapons
            .iter()
            .position(|runtime| runtime.weapon_id == weapon_id)
        else {
            return;
        };

        self.active_index = Some(index);
        self.trigger_shots = 0;
    }
}

impl GameplaySession {
    /// Returns the recovered player action animation state for the active weapon.
    #[must_use]
    pub fn player_action_animation(&self) -> PlayerActionAnimation {
        self.session_runtime.player_combat.animation_state()
    }

    /// Returns the fire animation restart counter for the active weapon.
    #[must_use]
    pub fn player_animation_serial(&self) -> u64 {
        self.session_runtime.player_combat.fire_animation_serial()
    }

    /// Returns the current recovered view-model lowering rotation in radians.
    ///
    /// The pair holds the X and Z angles applied to the first-person hand and
    /// weapon pose during the non-skippable holster/equip animation.
    #[must_use]
    pub fn player_view_model_rotation(&self) -> ViewModelRotation {
        let state = self.session_runtime.player_combat.weapon_switch;

        ViewModelRotation {
            x_radians: state.aim_x_radians,
            z_radians: state.aim_z_radians,
        }
    }

    /// Grants reserve ammunition in unit-test sessions without a mission script.
    #[cfg(test)]
    pub(crate) fn add_player_ammo(&mut self, ammo_id: i32, amount: i32) {
        self.session_runtime.player_combat.add_ammo(ammo_id, amount);
    }

    /// Installs loaded reload-animation durations in seconds keyed by weapon id.
    ///
    /// Hosts supply the authored HumanView reload clip length so reload state
    /// remains locked until the animation finishes even when it exceeds the
    /// authored reload reserve-fill time.
    pub fn set_weapon_reload_clip_durations(&mut self, durations: BTreeMap<i32, f32>) {
        self.session_runtime
            .player_combat
            .set_reload_clip_durations(durations.clone());
        self.session_runtime
            .player_combat_template
            .set_reload_clip_durations(durations);
    }

    /// Installs loaded knife `FireAnim1..3` durations in seconds keyed by weapon id.
    ///
    /// Hosts supply the authored HumanView fire clip lengths so the recovered
    /// knife burst cycle resets only after the active swing clip finishes.
    pub fn set_weapon_action_clip_durations(
        &mut self,
        durations: BTreeMap<i32, WeaponFireClipDurations>,
    ) {
        self.session_runtime
            .player_combat
            .set_action_clip_durations(durations.clone());
        self.session_runtime
            .player_combat_template
            .set_action_clip_durations(durations);
    }

    /// Reports whether the player's muzzle flash is visible this tick.
    #[must_use]
    pub fn player_muzzle_flash_visible(&self) -> bool {
        self.session_runtime.player_combat.muzzle_flash_visible()
    }

    /// Resolves loaded primary and upper-body clips for the current player action.
    #[must_use]
    pub fn player_animation_clips(&self) -> crate::definitions::PlayerAnimationClips {
        let Some(runtime) = self.session_runtime.player_combat.weapon() else {
            return crate::definitions::PlayerAnimationClips::default();
        };
        let Some(weapon) = self
            .session_definitions
            .definitions
            .weapon_by_id(runtime.weapon_id)
        else {
            return crate::definitions::PlayerAnimationClips::default();
        };
        let state = self.session_runtime.player_combat.animation_state();

        weapon.animations.action_clips(state)
    }

    /// Returns the player's current weapon runtime state.
    #[must_use]
    pub fn player_weapon(&self) -> Option<&WeaponRuntime> {
        self.session_runtime.player_combat.weapon()
    }

    /// Returns the player's reserve ammunition inventory.
    #[must_use]
    pub fn player_inventory(&self) -> &Inventory {
        &self.session_runtime.player_combat.inventory
    }

    /// Returns the active weapon HUD snapshot with loaded name and ammunition.
    #[must_use]
    pub fn player_weapon_hud(&self) -> Option<WeaponHud> {
        let runtime = self.session_runtime.player_combat.weapon()?;
        let weapon = self
            .session_definitions
            .definitions
            .weapon_by_id(runtime.weapon_id)?;
        let name = if weapon.identity.name.trim().is_empty() {
            weapon.identity.script_constant.clone()
        } else {
            weapon.identity.name.clone()
        };
        let ammo = self.session_definitions.definitions.ammo_for_weapon(weapon);
        let reserve = ammo.map(|ammo| {
            self.session_runtime
                .player_combat
                .inventory
                .ammo
                .get(&ammo.ammo_id)
                .copied()
                .unwrap_or(0)
        });
        let ammo_display_name = ammo.and_then(|ammo| {
            let display_name = ammo.display_name.trim();

            (!display_name.is_empty()).then(|| display_name.to_owned())
        });

        Some(WeaponHud {
            name,
            clip: runtime.clip.max(0),
            reserve,
            ammo_display_name,
            sight_display: weapon.identity.sight_display_type,
            ammo_display: weapon.identity.ammo_display_type,
        })
    }
}
