//! Deterministic player movement, camera, interaction and HUD state.

mod details;
mod ground;
mod slope;

pub use details::PlayerControllerAimState;

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};

use super::collision::{CollisionWorld, GroundProbe, MotionResult};
use super::motion::MotionAxes;
use super::types::{
    CameraLeanOffset, InteractionEvent, InteractionTarget, PlayerFrame, PlayerInput,
    PlayerMotionEvent, PlayerMotionEventKind, PlayerStance, StationaryGunView, WorldVector,
};

/// Reference logic tick duration used by fixed-step callers and tests.
pub(super) const TICK_SECONDS: f64 = 1.0 / 30.0;

/// Retail standing eye height above grounded feet in metres.
pub(super) const STANDING_EYE_HEIGHT: f64 = igix_core::STANDING_EYE_HEIGHT;

/// Retail crouched/action-locked eye height above grounded feet in metres.
pub(super) const CROUCHED_EYE_HEIGHT: f64 = igix_core::CROUCHED_EYE_HEIGHT;

/// Minimum contextual orbit distance in metres.
pub(super) const ORBIT_MIN_DISTANCE: f64 = 0.25;

/// Maximum contextual orbit distance in metres.
pub(super) const ORBIT_MAX_DISTANCE: f64 = 2.5;

/// Camera occlusion standoff in metres.
pub(super) const OCCLUSION_STANDOFF: f64 = 0.05;

/// Recovered Peek eye-sweep gap short of a wall hit in metres (`204.8` raw units).
pub(super) const LEAN_WALL_GAP: f64 = 204.8 / 4096.0;

/// Stationary-gun lateral view offset in metres.
pub(super) const GUN_VIEW_LATERAL: f64 = 0.2;

/// Stationary-gun forward view offset in metres.
pub(super) const GUN_VIEW_FORWARD: f64 = 0.5;

/// Maximum absolute camera pitch in degrees.
///
/// Recovered `HumanCamera` input clamps pitch to `1.5533430576324463` radians
/// (`89` degrees), just short of the vertical pole where horizontal axes flip.
pub(super) const MAX_PITCH_DEGREES: f64 = 89.0;

/// Per-tick decay applied to accumulated weapon view-recoil offsets.
const ENGINE_WEAPON_RECOIL_DECAY: f64 = 0.9;

/// Recovered electric-fence shock lockout duration in 30 Hz ticks.
const FENCE_SHOCK_COOLDOWN_TICKS: i32 = 45;

/// Recovered retail downward acceleration in raw units per tick squared.
const FALL_ACCELERATION_RAW_PER_TICK_SQUARED: f64 = 84.741_691_589_355_47;

/// Converts raw units per tick squared to metres per second squared.
const RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED: f64 = 30.0 * 30.0 / 4096.0;

/// Recovered retail falling gravity in metres per second squared.
const FALL_GRAVITY_METRES_PER_SECOND_SQUARED: f64 =
    FALL_ACCELERATION_RAW_PER_TICK_SQUARED * RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

/// Animation trigger identifier authored on grounded locomotion footstep events.
const FOOTSTEP_EVENT_TRIGGER_ID: i32 = 1010;

/// Recovered landing camera dip amplitude at full strength in metres.
///
/// `UpdateHumanPlayerFall` installs `-clamp(speed * 0.125, 0, 1) * 1024`
/// raw units through `SetHumanCameraOffset`, and 4096 raw units equal one metre.
const FALL_CAMERA_MAX_DIP_METRES: f64 = 1024.0 / 4096.0;

/// Recovered landing dip strength per metre per second of fall speed.
const FALL_CAMERA_SPEED_TO_DIP: f64 = 0.125;

/// Recovered landing dip phase step per 30 Hz tick (`pi / 15` radians).
const FALL_CAMERA_PHASE_STEP_RADIANS: f64 = 0.209_439_516_067_504_88;

/// Recovered landing dip end phase in radians.
const FALL_CAMERA_END_PHASE_RADIANS: f64 = 3.141_592_741_012_573_2;

/// Player pause and electric-fence shock lockout control state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PlayerControlState {
    /// Whether gameplay is paused for free-fly/debug.
    pub(super) paused: bool,

    /// Remaining fence shock lockout ticks at 30 Hz.
    pub(super) fence_shock_cooldown_ticks: i32,
}

/// Active grounded locomotion clip playback for footstep event sampling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlayerLocomotionPlayback {
    /// Active authored clip id, or `-1` when stationary or airborne.
    clip_id: i32,

    /// Clip-local elapsed time in seconds.
    time_seconds: f64,
}

impl Default for PlayerLocomotionPlayback {
    fn default() -> Self {
        Self {
            clip_id: -1,
            time_seconds: 0.0,
        }
    }
}

impl PlayerLocomotionPlayback {
    /// Clears the active clip and elapsed time.
    fn reset(&mut self) {
        self.clip_id = -1;
        self.time_seconds = 0.0;
    }
}

/// Player controller turn, movement, ground contact, health and pause state.
#[derive(Debug, bon::Builder)]
#[builder(start_fn = new)]
pub struct PlayerControllerMotionState {
    /// Horizontal facing yaw in degrees.
    #[builder(start_fn)]
    pub(super) yaw_degrees: f64,

    /// Vertical look pitch in degrees.
    #[builder(skip = 0.0)]
    pub(super) pitch_degrees: f64,

    /// Vertical velocity component in metres per second.
    #[builder(skip = 0.0)]
    vertical_velocity: f64,

    /// Previous tick jump input for edge-triggered jumping.
    #[builder(skip = false)]
    jump_held: bool,

    /// Whether feet touch ground support.
    #[builder(skip = true)]
    on_ground: bool,

    /// Collision material identifier under the grounded feet, or `-1` when unknown.
    #[builder(skip = -1)]
    ground_material: i16,

    /// Monotonic grounded step counter selecting material footstep slots.
    #[builder(skip = 0)]
    step_counter: u64,

    /// Active grounded locomotion clip playback for footstep events.
    #[builder(skip = PlayerLocomotionPlayback::default())]
    locomotion: PlayerLocomotionPlayback,

    /// Pending footstep and landing events for the active frame.
    #[builder(skip = Vec::new())]
    pending_motion_events: Vec<PlayerMotionEvent>,

    /// Current health value in game units clamped to zero through max health.
    #[builder(skip = 1.0)]
    pub(super) health: f32,

    /// Maximum health value used to clamp damage and healing.
    #[builder(skip = 1.0)]
    pub(super) max_health: f32,

    /// Pause and electric-fence shock lockout control state.
    #[builder(skip = PlayerControlState::default())]
    pub(super) control: PlayerControlState,
}

impl Default for PlayerControllerMotionState {
    fn default() -> Self {
        Self::new(0.0).build()
    }
}

/// Deterministic first-person player controller.
#[derive(Debug, bon::Builder)]
#[builder(start_fn = new)]
pub struct PlayerController {
    /// Feet world position in metres.
    #[builder(start_fn)]
    pub(super) position: WorldVector,

    /// Player controller turn, movement, ground contact, health and pause state.
    #[builder(default)]
    pub(super) motion_state: PlayerControllerMotionState,

    /// Persistent horizontal velocity in metres per second while airborne.
    #[builder(skip = WorldVector::ZERO)]
    air_velocity: WorldVector,

    /// Body stance derived from crouch input and ground contact.
    #[builder(skip = PlayerStance::Standing)]
    pub(super) stance: PlayerStance,

    /// Stationary-gun view, target and aim progress state for the player controller.
    #[builder(default)]
    pub(super) aim_state: PlayerControllerAimState,

    /// Grounded surface normal from the latest ground probe.
    #[builder(skip = None)]
    ground_normal: Option<WorldVector>,

    /// Damped horizontal slope-slide displacement in metres per reference tick.
    #[builder(skip = WorldVector::ZERO)]
    slope_slide: WorldVector,

    /// Whether the latest roof probe found a ceiling within 1.8 metres.
    #[builder(skip = false)]
    under_roof: bool,

    /// Other living human feet positions used by the separation pass.
    #[builder(skip = Vec::new())]
    other_humans: Vec<WorldVector>,
}

impl PlayerController {
    /// Applies look input deltas and clamps pitch to the retail limit.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        self.motion_state.yaw_degrees =
            (self.motion_state.yaw_degrees + yaw_delta).rem_euclid(360.0);
        self.motion_state.pitch_degrees = (self.motion_state.pitch_degrees + pitch_delta)
            .clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES);
    }

    /// Applies one tick of weapon recoil accumulation and decay.
    ///
    /// The recovered human weapon update adds the fired recoil offset and
    /// multiplies both accumulated view offsets by `0.9` every tick, including
    /// ticks with no shot. Passing zero offsets therefore performs the decay.
    pub(crate) fn apply_weapon_recoil(&mut self, pitch_delta_degrees: f64, yaw_delta_degrees: f64) {
        let pitch = if pitch_delta_degrees.is_finite() {
            pitch_delta_degrees
        } else {
            0.0
        };
        let yaw = if yaw_delta_degrees.is_finite() {
            yaw_delta_degrees
        } else {
            0.0
        };

        self.aim_state.recoil_pitch_degrees =
            (self.aim_state.recoil_pitch_degrees + pitch) * ENGINE_WEAPON_RECOIL_DECAY;
        self.aim_state.recoil_yaw_degrees =
            (self.aim_state.recoil_yaw_degrees + yaw) * ENGINE_WEAPON_RECOIL_DECAY;

        if !self.motion_state.control.paused {
            self.aim_state.paused_frame = None;
        }
    }

    /// Arms the recovered landing camera dip from the just-finished fall speed.
    ///
    /// `UpdateHumanPlayerFall` calls `SetHumanCameraOffset` on every ground
    /// contact before deciding whether the landing dealt damage, so even a
    /// harmless step off a crate starts a small downward view dip. The
    /// amplitude is clamped to a quarter metre; a following landing restarts
    /// the phase from zero without disturbing the current frame's offset.
    pub(super) fn install_fall_landing_reaction(&mut self, fall_speed_metres_per_second: f64) {
        let speed = if fall_speed_metres_per_second.is_finite() {
            fall_speed_metres_per_second.abs()
        } else {
            0.0
        };
        let strength = (speed * FALL_CAMERA_SPEED_TO_DIP).clamp(0.0, 1.0);

        self.aim_state.fall_landing.amplitude_metres = -strength * FALL_CAMERA_MAX_DIP_METRES;
        self.aim_state.fall_landing.phase_radians = 0.0;
    }

    /// Advances the recovered single half-sine landing camera dip by elapsed time.
    ///
    /// `UpdateHumanTaskAimAndCollision` runs on the 30 Hz logic tick: it samples
    /// `sin(phase)`, applies the amplitude to the view height and `0.075` of it
    /// to the view-model rig, then advances the phase by `pi / 15` and disarms
    /// at `pi`. The fixed-step phase step is converted through `delta_seconds`
    /// so the half-second reaction has the same real duration at any frame rate.
    fn advance_fall_landing_reaction(&mut self, delta_seconds: f64) {
        let amplitude = self.aim_state.fall_landing.amplitude_metres;

        if amplitude == 0.0 {
            self.aim_state.fall_landing.offset_metres = 0.0;

            return;
        }

        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let phase = self.aim_state.fall_landing.phase_radians;

        self.aim_state.fall_landing.offset_metres = amplitude * phase.sin();

        let next_phase = phase + FALL_CAMERA_PHASE_STEP_RADIANS * ticks;

        self.aim_state.fall_landing.phase_radians = next_phase;

        if next_phase + 1.0e-9 >= FALL_CAMERA_END_PHASE_RADIANS {
            self.aim_state.fall_landing.amplitude_metres = 0.0;
        }
    }

    /// Advances recovered HumanView lean offsets while Peek holds body state `0x2c`.
    ///
    /// The sideways offset eases toward the loaded low distance in the held
    /// strafe direction and toward zero when neither strafe input is held.
    /// While crouched, the up offset eases toward the loaded high distance
    /// when forward is held and toward zero otherwise; standing leaves it
    /// untouched. Leaving Peek zeroes both offsets immediately, as the weapon
    /// state exit does. Each 30 Hz tick moves by `distance / tick_count`.
    fn update_lean_offsets(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        delta_seconds: f64,
    ) {
        if !input.peek || !self.motion_state.on_ground {
            self.aim_state.lean_offset = CameraLeanOffset::default();

            return;
        }

        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let low = general.lean_sideways_offset_metres();
        let high = general.lean_up_offset_metres();
        let divisor = f64::from(general.lean_offset_tick_count());
        let lateral_step = low / divisor * ticks;
        let vertical_step = high / divisor * ticks;
        let mut sideways = self.aim_state.lean_offset.sideways_metres;

        if input.left {
            sideways = approach_aim_offset(sideways, lateral_step, -low);
        }

        if input.right {
            sideways = approach_aim_offset(sideways, lateral_step, low);
        }

        if !input.left && !input.right {
            sideways = approach_aim_offset(sideways, lateral_step, 0.0);
        }

        self.aim_state.lean_offset.sideways_metres = sideways;

        if self.stance == PlayerStance::Crouched {
            let target = if input.forward { high } else { 0.0 };

            self.aim_state.lean_offset.up_metres =
                approach_aim_offset(self.aim_state.lean_offset.up_metres, vertical_step, target);
        }
    }

    /// Applies one electric fence shock with the recovered 45-tick lockout.
    ///
    /// Returns `true` only when the shock fired and health or lockout changed;
    /// calls during the lockout are ignored.
    pub(crate) fn apply_fence_shock(&mut self, damage_scale: f32) -> bool {
        if self.motion_state.control.fence_shock_cooldown_ticks > 0 {
            return false;
        }

        self.motion_state.control.fence_shock_cooldown_ticks = FENCE_SHOCK_COOLDOWN_TICKS;
        self.apply_damage(damage_scale);

        true
    }

    /// Returns the effective camera pitch including accumulated recoil.
    pub(super) fn effective_pitch_degrees(&self) -> f64 {
        (self.motion_state.pitch_degrees + self.aim_state.recoil_pitch_degrees)
            .clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES)
    }

    /// Returns the effective camera yaw including accumulated recoil.
    pub(super) fn effective_yaw_degrees(&self) -> f64 {
        self.motion_state.yaw_degrees + self.aim_state.recoil_yaw_degrees
    }

    /// Returns the current feet position.
    #[must_use]
    pub fn position(&self) -> WorldVector {
        self.position
    }

    /// Returns the monotonic grounded footstep slot counter.
    #[must_use]
    pub fn step_counter(&self) -> u64 {
        self.motion_state.step_counter
    }

    /// Returns the collision material identifier under the grounded feet.
    #[must_use]
    pub fn ground_material(&self) -> i16 {
        self.motion_state.ground_material
    }

    /// Returns the current damped slope-slide displacement in metres per tick.
    #[must_use]
    pub fn slope_slide(&self) -> WorldVector {
        self.slope_slide
    }

    /// Reports whether the latest roof probe found a ceiling within 1.8 metres.
    #[must_use]
    pub fn under_roof(&self) -> bool {
        self.under_roof
    }

    /// Replaces the living human feet positions used by the separation pass.
    pub fn set_other_humans(&mut self, other_humans: Vec<WorldVector>) {
        self.other_humans = other_humans;
    }

    /// Returns the stance derived for the latest tick.
    #[must_use]
    pub fn stance(&self) -> PlayerStance {
        self.stance
    }

    /// Returns current/maximum health as a ratio.
    #[must_use]
    pub fn health(&self) -> f32 {
        self.motion_state.health
    }

    /// Sets the authored maximum health and fills it to full.
    pub fn set_max_health(&mut self, max_health: f32) {
        if max_health.is_finite() && max_health > 0.0 {
            self.motion_state.max_health = max_health;
            self.motion_state.health = max_health;
        }
    }

    /// Returns current health as a fraction of the maximum threshold.
    #[must_use]
    pub fn health_ratio(&self) -> f32 {
        let max_health = self.motion_state.max_health;

        if max_health > 0.0 {
            (self.motion_state.health / max_health).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Sets the current health value, clamped to 0..=max.
    pub fn set_health(&mut self, health: f32) {
        self.motion_state.health = health.clamp(0.0, self.motion_state.max_health);
    }

    /// Restores a fraction of maximum health, clamped to full health.
    pub fn heal_fraction(&mut self, fraction: f32) {
        if fraction.is_finite() && fraction > 0.0 {
            self.set_health(self.motion_state.health + self.motion_state.max_health * fraction);
        }
    }

    /// Applies non-negative authored damage to current health.
    pub fn apply_damage(&mut self, damage: f32) {
        if damage.is_finite() && damage > 0.0 {
            self.set_health(self.motion_state.health - damage);
        }
    }

    /// Pauses or resumes gameplay, preserving the last frame while paused.
    pub fn set_paused(&mut self, paused: bool) {
        self.motion_state.control.paused = paused;
        self.aim_state.paused_frame = None;
    }

    /// Reports whether gameplay is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.motion_state.control.paused
    }

    /// Mounts or detaches the stationary-gun view override.
    pub fn set_stationary_gun_view(&mut self, view: Option<StationaryGunView>) {
        self.aim_state.gun_view = view;
    }

    /// Starts a fresh controller above any ground support so the first tick falls.
    ///
    /// The retail HumanPlayer task starts with no ground-contact flag set; its
    /// authored body origin may sit above terrain and gravity resolves contact
    /// during normal updates rather than snapping at spawn.
    pub(crate) fn start_airborne(&mut self) {
        self.motion_state.on_ground = false;
        self.motion_state.ground_material = -1;
        self.ground_normal = None;
        self.stance = PlayerStance::Falling;
    }

    /// Returns a non-advancing frame for scripted cutscene playback.
    ///
    /// The retail `HumanPlayer` task does not update while a scripted
    /// cutscene owns the camera, preserving the authored spawn state until
    /// gameplay resumes.
    pub(crate) fn cutscene_hold_frame(&mut self, world: &CollisionWorld) -> PlayerFrame {
        self.motion_state.pending_motion_events.clear();

        return self.frame(Vec::new(), Vec::new(), world);
    }

    /// Places the player's feet on the highest support below the current position.
    pub fn settle_on_ground(&mut self, world: &CollisionWorld) {
        let probe = GroundProbe::probe(self.position, self.stance == PlayerStance::Crouched, world);

        self.apply_probed_ground(probe, world);
    }

    /// Advances one reference fixed-step gameplay tick.
    pub fn step(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
    ) -> PlayerFrame {
        self.step_delta(input, general, locomotion, targets, world, TICK_SECONDS)
    }

    /// Advances movement, interaction and camera by a real frame delta.
    pub fn step_delta(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
        delta_seconds: f64,
    ) -> PlayerFrame {
        if self.motion_state.control.paused {
            return self
                .aim_state
                .paused_frame
                .clone()
                .unwrap_or_else(|| self.frame(Vec::new(), Vec::new(), world));
        }

        if let Some(gun) = self.aim_state.gun_view {
            let frame = self.gun_frame(gun, world);

            self.aim_state.paused_frame = Some(frame.clone());

            return frame;
        }

        let delta_seconds = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        self.motion_state.pending_motion_events.clear();

        if delta_seconds > 0.0 {
            self.advance_fall_landing_reaction(delta_seconds);
            self.resolve_initial_ground_contact(world);
            self.move_body(input, general, locomotion, world, delta_seconds);
            self.update_stance(input);
            self.advance_locomotion_clip(input, locomotion, delta_seconds);
            self.update_lean_offsets(input, general, delta_seconds);
            self.update_view_model_wall_offset(world, delta_seconds);

            if self.motion_state.control.fence_shock_cooldown_ticks > 0 {
                self.motion_state.control.fence_shock_cooldown_ticks -= 1;
            }
        }

        let events = self.update_interaction(input, targets, world, delta_seconds);
        let motion_events = std::mem::take(&mut self.motion_state.pending_motion_events);
        let frame = self.frame(events, motion_events, world);

        self.aim_state.paused_frame = Some(frame.clone());

        frame
    }

    /// Advances the grounded locomotion clip and emits footstep events.
    ///
    /// A grounded direction selects the authored `000.iff` clip for its input
    /// and stance. Entering a clip holds its clock at the start for the entry
    /// tick, while later ticks advance by elapsed time and wrap at the authored
    /// duration. Trigger `1010` crossings emit material-step events.
    fn advance_locomotion_clip(
        &mut self,
        input: &PlayerInput,
        locomotion: &PlayerLocomotion,
        delta_seconds: f64,
    ) {
        let Some(clip_id) = self.grounded_locomotion_clip(input, locomotion) else {
            self.motion_state.locomotion.reset();

            return;
        };
        let Some(clip) = locomotion.clip(clip_id) else {
            self.motion_state.locomotion.reset();

            return;
        };

        if self.motion_state.locomotion.clip_id != clip_id {
            self.motion_state.locomotion = PlayerLocomotionPlayback {
                clip_id,
                time_seconds: 0.0,
            };

            let mut triggers = Vec::new();

            push_clip_triggers(&mut triggers, &clip.events, 0.0, 0.0, true);
            self.emit_footsteps(triggers.len());

            return;
        }

        let advance = advance_clip_clock(
            clip,
            self.motion_state.locomotion.time_seconds,
            delta_seconds,
        );

        self.motion_state.locomotion.time_seconds = advance.time;
        self.emit_footsteps(advance.triggers.len());
    }

    /// Resolves the active authored ground clip for current grounded input.
    fn grounded_locomotion_clip(
        &self,
        input: &PlayerInput,
        locomotion: &PlayerLocomotion,
    ) -> Option<i32> {
        if !self.motion_state.on_ground {
            return None;
        }

        let forward = i8::from(input.forward) - i8::from(input.backward);
        let side = i8::from(input.right) - i8::from(input.left);

        locomotion
            .ground_clip_id(self.stance == PlayerStance::Crouched, forward, side)
            .filter(|clip_id| locomotion.clip(*clip_id).is_some())
    }

    /// Appends one material footstep event per crossed footstep trigger.
    fn emit_footsteps(&mut self, count: usize) {
        for _ in 0..count {
            self.motion_state.step_counter = self.motion_state.step_counter.wrapping_add(1);
            self.push_motion_event(PlayerMotionEventKind::Footstep {
                crouched: self.stance == PlayerStance::Crouched,
            });
        }
    }

    /// Moves the body using input axes, jump, gravity and collision.
    fn move_body(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        locomotion: &PlayerLocomotion,
        world: &CollisionWorld,
        delta_seconds: f64,
    ) {
        let axes = MotionAxes::from_input(self.motion_state.yaw_degrees, input);
        let jumping = input.jump
            && !self.motion_state.jump_held
            && self.motion_state.on_ground
            && self.stance != PlayerStance::Crouched;
        self.motion_state.jump_held = input.jump;

        if self.motion_state.on_ground && !jumping {
            let crouched = input.crouch || self.stance == PlayerStance::Crouched;
            let velocity = WorldVector::ground_velocity(locomotion, general, crouched, &axes);

            self.air_velocity = WorldVector::ZERO;
            self.motion_state.vertical_velocity -=
                FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

            let delta = velocity.flight_delta(self.motion_state.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world, general, delta_seconds);

            if !self.motion_state.on_ground {
                self.air_velocity = velocity;
            }

            return;
        }

        if jumping {
            self.air_velocity = WorldVector::jump_seed_velocity(general, locomotion, &axes);
            self.motion_state.vertical_velocity = general.jump_speed_metres_per_second();
            self.motion_state.on_ground = false;

            let delta = self
                .air_velocity
                .flight_delta(self.motion_state.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world, general, delta_seconds);
            self.push_motion_event(PlayerMotionEventKind::Jump);

            return;
        }

        self.air_move(general, &axes, delta_seconds, world);
    }

    /// Advances persistent airborne velocity with gravity and input acceleration.
    fn air_move(
        &mut self,
        general: &HumanPlayerGeneral,
        axes: &MotionAxes,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) {
        self.motion_state.vertical_velocity -=
            FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

        let acceleration = general.air_acceleration_metres_per_second_squared();
        let input = axes
            .forward
            .scale(f64::from(axes.forward_axis) * acceleration)
            .offset_by(axes.right.scale(f64::from(axes.side_axis) * acceleration));

        self.air_velocity = self.air_velocity.offset_by(input.scale(delta_seconds));

        let delta = self
            .air_velocity
            .flight_delta(self.motion_state.vertical_velocity, delta_seconds);

        self.integrate_motion(delta, world, general, delta_seconds);
    }

    /// Applies one swept motion delta and resolves ground, separation and roof contact.
    fn integrate_motion(
        &mut self,
        delta: WorldVector,
        world: &CollisionWorld,
        general: &HumanPlayerGeneral,
        delta_seconds: f64,
    ) {
        let start = self.position;
        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let desired = start
            .offset_by(delta)
            .offset_by(self.slope_slide.scale(ticks));
        let motion = MotionResult::resolve(
            start,
            desired,
            self.stance == PlayerStance::Crouched,
            self.motion_state.on_ground,
            world,
        );

        if motion.stopped_by_overhang {
            if motion.cancelled_horizontal_motion {
                self.air_velocity = WorldVector::ZERO;
            }

            self.motion_state.vertical_velocity = 0.0;
        }

        self.apply_ground_probe(motion, world, general);

        let separated = start.resolve_human_separation(self.position, &self.other_humans);

        self.position = separated;
        self.under_roof = world.is_under_roof(self.position);
        self.update_slope_slide(delta_seconds);
    }

    /// Advances the grounded slope-slide accumulator and applies damping.
    fn update_slope_slide(&mut self, delta_seconds: f64) {
        let normal = self
            .motion_state
            .on_ground
            .then_some(self.ground_normal)
            .flatten();
        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let accumulated = self.slope_slide.accumulate_slope_slide(normal, ticks);

        self.slope_slide = accumulated.damp_slope_slide();
    }

    /// Queues one footstep or landing motion event for the current player state.
    fn push_motion_event(&mut self, kind: PlayerMotionEventKind) {
        let position = self.position;
        let material = self.motion_state.ground_material;

        self.motion_state
            .pending_motion_events
            .push(PlayerMotionEvent {
                position,
                material,
                kind,
            });
    }

    /// Updates stance from crouch input and grounded state.
    fn update_stance(&mut self, input: &PlayerInput) {
        self.stance = if !self.motion_state.on_ground {
            PlayerStance::Falling
        } else if input.crouch {
            PlayerStance::Crouched
        } else {
            PlayerStance::Standing
        };
    }

    /// Updates view-cone interaction detection, hold progress and completion.
    fn update_interaction(
        &mut self,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
        delta_seconds: f64,
    ) -> Vec<InteractionEvent> {
        let mut events = Vec::new();
        let eye = self.eye_position(world);
        let direction = self.look_direction();
        let candidate = InteractionTarget::nearest(eye, direction, targets);

        if !input.interact {
            self.aim_state.active_target = candidate;
            self.aim_state.progress_seconds = 0.0;

            return events;
        }

        let Some(target) = candidate else {
            self.aim_state.active_target = None;
            self.aim_state.progress_seconds = 0.0;

            return events;
        };

        let same = self
            .aim_state
            .active_target
            .as_ref()
            .is_some_and(|active| active.task_id == target.task_id);

        if !same {
            self.aim_state.progress_seconds = 0.0;
        }

        self.aim_state.active_target = Some(target.clone());
        self.aim_state.progress_seconds += delta_seconds;

        if self.aim_state.progress_seconds >= target.duration_seconds {
            events.push(InteractionEvent {
                task_id: target.task_id,
                prompt_key: target.prompt_key.clone(),
            });
            self.aim_state.progress_seconds = 0.0;
        }

        events
    }
}

/// Result of advancing one looping clip clock by an elapsed delta.
struct ClipClockAdvance {
    /// New clip-local time in seconds.
    time: f64,

    /// Crossed footstep trigger ids.
    triggers: Vec<i32>,
}

/// Advances one looping clip clock and collects its crossed step triggers.
fn advance_clip_clock(
    clip: &crate::definitions::LocomotionClip,
    start_time: f64,
    delta_seconds: f64,
) -> ClipClockAdvance {
    let duration = clip.duration_seconds;
    let mut time = start_time;
    let mut remaining = delta_seconds.max(0.0);
    let mut triggers = Vec::new();

    if duration <= 0.0 || !duration.is_finite() {
        return ClipClockAdvance {
            time: 0.0,
            triggers,
        };
    }

    while remaining > 0.0 {
        let until_end = duration - time;

        if remaining < until_end {
            push_clip_triggers(&mut triggers, &clip.events, time, time + remaining, false);
            time += remaining;
            remaining = 0.0;
        } else {
            push_clip_triggers(&mut triggers, &clip.events, time, duration, false);
            remaining -= until_end;
            time = 0.0;
            push_clip_triggers(&mut triggers, &clip.events, 0.0, 0.0, true);
        }
    }

    ClipClockAdvance { time, triggers }
}

/// Appends footstep trigger ids inside one forward clip-local interval.
fn push_clip_triggers(
    target: &mut Vec<i32>,
    events: &[crate::definitions::LocomotionClipEvent],
    start: f64,
    end: f64,
    include_start: bool,
) {
    for event in events {
        let in_interval = if start == end {
            event.time_seconds == start
        } else {
            event.time_seconds > start && event.time_seconds <= end
        } || (include_start && event.time_seconds == start);

        if in_interval && event.trigger_id == FOOTSTEP_EVENT_TRIGGER_ID {
            target.push(event.trigger_id);
        }
    }
}

/// Moves one Peek lean offset toward a target without overshooting.
fn approach_aim_offset(value: f64, step: f64, target: f64) -> f64 {
    if value > target {
        (value - step).max(target)
    } else if value < target {
        (value + step).min(target)
    } else {
        value
    }
}
