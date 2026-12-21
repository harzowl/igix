//! Deterministic player movement, camera, interaction and HUD state.

mod ground;

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};

use super::collision::{CollisionWorld, GroundProbe, MotionResult};
use super::motion::MotionAxes;
use super::types::{
    InteractionEvent, InteractionTarget, PlayerFrame, PlayerInput, PlayerMotionEvent,
    PlayerMotionEventKind, PlayerStance, StationaryGunView, WorldVector,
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

/// Stationary-gun lateral view offset in metres.
pub(super) const GUN_VIEW_LATERAL: f64 = 0.2;

/// Stationary-gun forward view offset in metres.
pub(super) const GUN_VIEW_FORWARD: f64 = 0.5;

/// Maximum absolute camera pitch in degrees.
pub(super) const MAX_PITCH_DEGREES: f64 = 75.0;

/// Recovered retail downward acceleration in raw units per tick squared.
const FALL_ACCELERATION_RAW_PER_TICK_SQUARED: f64 = 84.741_691_589_355_47;

/// Converts raw units per tick squared to metres per second squared.
const RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED: f64 = 30.0 * 30.0 / 4096.0;

/// Recovered retail falling gravity in metres per second squared.
const FALL_GRAVITY_METRES_PER_SECOND_SQUARED: f64 =
    FALL_ACCELERATION_RAW_PER_TICK_SQUARED * RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

/// Engine fallback stride distance in metres; material footstep names still come from `material.qvm`.
const ENGINE_FOOTSTEP_DISTANCE_METRES: f64 = 1.6;

/// Deterministic first-person player controller.
#[derive(Debug)]
pub struct PlayerController {
    /// Feet world position in metres.
    pub(super) position: WorldVector,

    /// Horizontal facing yaw in degrees.
    pub(super) yaw_degrees: f64,

    /// Vertical look pitch in degrees.
    pub(super) pitch_degrees: f64,

    /// Vertical velocity component in metres per second.
    vertical_velocity: f64,

    /// Persistent horizontal velocity in metres per second while airborne.
    air_velocity: WorldVector,

    /// Previous tick jump input for edge-triggered jumping.
    jump_held: bool,

    /// Whether feet touch ground support.
    on_ground: bool,

    /// Collision material identifier under the grounded feet, or `-1` when unknown.
    ground_material: i16,

    /// Distance accumulated toward the next grounded footstep.
    step_distance: f64,

    /// Monotonic grounded step counter selecting material footstep slots.
    step_counter: u64,

    /// Pending footstep and landing events for the active frame.
    pending_motion_events: Vec<PlayerMotionEvent>,

    /// Body stance derived from crouch input and ground contact.
    pub(super) stance: PlayerStance,

    /// Current health value in game units clamped to zero through max health.
    pub(super) health: f32,

    /// Maximum health value used to clamp damage and healing.
    pub(super) max_health: f32,

    /// Whether gameplay is paused for free-fly/debug.
    pub(super) paused: bool,

    /// Optional mounted stationary-gun view state.
    pub(super) gun_view: Option<StationaryGunView>,

    /// Active interaction target being held.
    pub(super) active_target: Option<InteractionTarget>,

    /// Accumulated interaction hold seconds.
    pub(super) progress_seconds: f64,

    /// Cached frame for paused state returns.
    pub(super) paused_frame: Option<PlayerFrame>,
}

impl PlayerController {
    /// Creates a player at spawn position and yaw with full health.
    #[must_use]
    pub fn new(position: WorldVector, yaw_degrees: f64) -> Self {
        Self {
            position,
            yaw_degrees,
            pitch_degrees: 0.0,
            vertical_velocity: 0.0,
            air_velocity: WorldVector::ZERO,
            jump_held: false,
            on_ground: true,
            ground_material: -1,
            step_distance: 0.0,
            step_counter: 0,
            pending_motion_events: Vec::new(),
            stance: PlayerStance::Standing,
            health: 1.0,
            max_health: 1.0,
            paused: false,
            gun_view: None,
            active_target: None,
            progress_seconds: 0.0,
            paused_frame: None,
        }
    }

    /// Applies look input deltas and clamps pitch to the retail limit.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        self.yaw_degrees = (self.yaw_degrees + yaw_delta).rem_euclid(360.0);
        self.pitch_degrees =
            (self.pitch_degrees + pitch_delta).clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES);
    }

    /// Returns the current feet position.
    #[must_use]
    pub fn position(&self) -> WorldVector {
        self.position
    }

    /// Returns the monotonic grounded footstep slot counter.
    #[must_use]
    pub fn step_counter(&self) -> u64 {
        self.step_counter
    }

    /// Returns the collision material identifier under the grounded feet.
    #[must_use]
    pub fn ground_material(&self) -> i16 {
        self.ground_material
    }

    /// Returns the stance derived for the latest tick.
    #[must_use]
    pub fn stance(&self) -> PlayerStance {
        self.stance
    }

    /// Returns current/maximum health as a ratio.
    #[must_use]
    pub fn health(&self) -> f32 {
        self.health
    }

    /// Sets the current health value, clamped to 0..=max.
    pub fn set_health(&mut self, health: f32) {
        self.health = health.clamp(0.0, self.max_health);
    }

    /// Restores a fraction of maximum health, clamped to full health.
    pub fn heal_fraction(&mut self, fraction: f32) {
        if fraction.is_finite() && fraction > 0.0 {
            self.set_health(self.health + self.max_health * fraction);
        }
    }

    /// Applies non-negative authored damage to current health.
    pub fn apply_damage(&mut self, damage: f32) {
        if damage.is_finite() && damage > 0.0 {
            self.set_health(self.health - damage);
        }
    }

    /// Pauses or resumes gameplay, preserving the last frame while paused.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.paused_frame = None;
    }

    /// Reports whether gameplay is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Mounts or detaches the stationary-gun view override.
    pub fn set_stationary_gun_view(&mut self, view: Option<StationaryGunView>) {
        self.gun_view = view;
    }

    /// Places the player's feet on the highest support below the current position.
    pub fn settle_on_ground(&mut self, world: &CollisionWorld) {
        let probe = GroundProbe::probe(self.position, self.stance == PlayerStance::Crouched, world);

        if let Some(ground_y) = probe.ground_y {
            self.apply_ground_contact(self.position.x, self.position.z, ground_y, probe.material);
        }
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
        if self.paused {
            return self
                .paused_frame
                .clone()
                .unwrap_or_else(|| self.frame(Vec::new(), Vec::new(), world));
        }

        if let Some(gun) = self.gun_view {
            let frame = self.gun_frame(gun, world);

            self.paused_frame = Some(frame.clone());

            return frame;
        }

        let delta_seconds = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        self.pending_motion_events.clear();

        if delta_seconds > 0.0 {
            self.move_body(input, general, locomotion, world, delta_seconds);
            self.update_stance(input);
        }

        let events = self.update_interaction(input, targets, world, delta_seconds);
        let motion_events = std::mem::take(&mut self.pending_motion_events);
        let frame = self.frame(events, motion_events, world);

        self.paused_frame = Some(frame.clone());

        frame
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
        let axes = MotionAxes::from_input(self.yaw_degrees, input);
        let jumping = input.jump
            && !self.jump_held
            && self.on_ground
            && self.stance != PlayerStance::Crouched;
        self.jump_held = input.jump;

        if self.on_ground && !jumping {
            let crouched = input.crouch || self.stance == PlayerStance::Crouched;
            let velocity = WorldVector::ground_velocity(locomotion, general, crouched, &axes);

            self.air_velocity = WorldVector::ZERO;
            self.vertical_velocity -= FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

            let delta = velocity.flight_delta(self.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world);

            if !self.on_ground {
                self.air_velocity = velocity;
            }

            return;
        }

        if jumping {
            self.air_velocity = WorldVector::jump_seed_velocity(general, locomotion, &axes);
            self.vertical_velocity = general.jump_speed_metres_per_second();
            self.on_ground = false;

            let delta = self
                .air_velocity
                .flight_delta(self.vertical_velocity, delta_seconds);

            self.integrate_motion(delta, world);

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
        self.vertical_velocity -= FALL_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

        let acceleration = general.air_acceleration_metres_per_second_squared();
        let input = axes
            .forward
            .scale(f64::from(axes.forward_axis) * acceleration)
            .offset_by(axes.right.scale(f64::from(axes.side_axis) * acceleration));

        self.air_velocity = self.air_velocity.offset_by(input.scale(delta_seconds));

        let delta = self
            .air_velocity
            .flight_delta(self.vertical_velocity, delta_seconds);

        self.integrate_motion(delta, world);
    }

    /// Applies one swept motion delta and resolves ground contact.
    fn integrate_motion(&mut self, delta: WorldVector, world: &CollisionWorld) {
        let was_grounded = self.on_ground;
        let previous = self.position;
        let desired = self.position.offset_by(delta);
        let motion = MotionResult::resolve(
            self.position,
            desired,
            self.stance == PlayerStance::Crouched,
            self.on_ground,
            world,
        );

        self.apply_ground_probe(motion, world);

        let moved = self.position.minus(previous).horizontal_length();

        if was_grounded && self.on_ground && moved.is_finite() {
            self.step_distance += moved;

            while self.step_distance >= ENGINE_FOOTSTEP_DISTANCE_METRES {
                self.step_distance -= ENGINE_FOOTSTEP_DISTANCE_METRES;
                self.step_counter = self.step_counter.wrapping_add(1);
                self.pending_motion_events.push(PlayerMotionEvent {
                    position: self.position,
                    material: self.ground_material,
                    kind: PlayerMotionEventKind::Footstep {
                        crouched: self.stance == PlayerStance::Crouched,
                    },
                });
            }
        }
    }

    /// Updates stance from crouch input and grounded state.
    fn update_stance(&mut self, input: &PlayerInput) {
        self.stance = if !self.on_ground {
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
        _world: &CollisionWorld,
        delta_seconds: f64,
    ) -> Vec<InteractionEvent> {
        let mut events = Vec::new();
        let eye = self.eye_position();
        let direction = self.look_direction();
        let candidate = InteractionTarget::nearest(eye, direction, targets);

        if !input.interact {
            self.active_target = candidate;
            self.progress_seconds = 0.0;

            return events;
        }

        let Some(target) = candidate else {
            self.active_target = None;
            self.progress_seconds = 0.0;

            return events;
        };

        let same = self
            .active_target
            .as_ref()
            .is_some_and(|active| active.task_id == target.task_id);

        if !same {
            self.progress_seconds = 0.0;
        }

        self.active_target = Some(target.clone());
        self.progress_seconds += delta_seconds;

        if self.progress_seconds >= target.duration_seconds {
            events.push(InteractionEvent {
                task_id: target.task_id,
                prompt_key: target.prompt_key.clone(),
            });
            self.progress_seconds = 0.0;
        }

        events
    }
}
