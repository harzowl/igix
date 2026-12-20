//! Deterministic 30 Hz player movement, camera, interaction and HUD state.

use crate::definitions::HumanPlayerGeneral;

use super::collision::{CollisionBox, move_player};
use super::types::{
    InteractionEvent, InteractionTarget, PlayerFrame, PlayerInput, PlayerStance, StationaryGunView,
    WorldVector,
};
use super::view::nearest_target;

/// Logic tick duration at 30 Hz.
pub(super) const TICK_SECONDS: f64 = 1.0 / 30.0;

/// Retail standing eye height in metres.
pub(super) const STANDING_EYE_HEIGHT: f64 = 0.69;

/// Retail crouched/action-locked eye height in metres.
pub(super) const CROUCHED_EYE_HEIGHT: f64 = 0.35;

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

/// Base walk speed scale in metres per second.
const BASE_WALK_SPEED: f64 = 3.0;

/// Player body radius for collision and interaction.
const BODY_RADIUS: f64 = 0.35;

/// Player standing collision height in metres.
const BODY_HEIGHT: f64 = 1.8;

/// Step-up height in metres.
const STEP_HEIGHT: f64 = 0.35;

/// Jump impulse in metres per second.
const JUMP_SPEED: f64 = 4.5;

/// Gravity acceleration in metres per second squared.
const GRAVITY: f64 = 9.8;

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

    /// Whether feet touch ground support.
    on_ground: bool,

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
    paused_frame: Option<PlayerFrame>,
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
            on_ground: true,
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

    /// Advances one deterministic 30 Hz gameplay tick.
    pub fn step(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        targets: &[InteractionTarget],
        boxes: &[CollisionBox],
    ) -> PlayerFrame {
        if self.paused {
            return self
                .paused_frame
                .clone()
                .unwrap_or_else(|| self.frame(Vec::new(), boxes));
        }

        if let Some(gun) = self.gun_view {
            let frame = self.gun_frame(gun, boxes);

            self.paused_frame = Some(frame.clone());

            return frame;
        }

        self.move_body(input, general, boxes);
        self.update_stance(input);

        let events = self.update_interaction(input, targets, boxes);
        let frame = self.frame(events, boxes);

        self.paused_frame = Some(frame.clone());

        frame
    }

    /// Moves the body using input axes, jump, gravity and collision.
    fn move_body(
        &mut self,
        input: &PlayerInput,
        general: &HumanPlayerGeneral,
        boxes: &[CollisionBox],
    ) {
        let forward_axis = axis_value(input.forward, input.backward);
        let side_axis = axis_value(input.right, input.left);
        let speed = BASE_WALK_SPEED * f64::from(general.movement_scale);
        let forward_speed = speed * f64::from(general.forward_speed_scale) * forward_axis;
        let side_speed = speed * f64::from(general.side_speed_scale) * side_axis;
        let yaw = self.yaw_degrees.to_radians();
        let forward = WorldVector::new(yaw.sin(), 0.0, yaw.cos());
        let right = WorldVector::new(yaw.cos(), 0.0, -yaw.sin());
        let horizontal = forward
            .scale(forward_speed * TICK_SECONDS)
            .offset_by(right.scale(side_speed * TICK_SECONDS));

        if input.jump && self.on_ground && self.stance != PlayerStance::Crouched {
            self.vertical_velocity = JUMP_SPEED;
            self.on_ground = false;
        }

        self.vertical_velocity -= GRAVITY * TICK_SECONDS;

        let delta = WorldVector::new(
            horizontal.x,
            self.vertical_velocity * TICK_SECONDS,
            horizontal.z,
        );
        let next = move_player(
            self.position,
            BODY_RADIUS,
            BODY_HEIGHT,
            STEP_HEIGHT,
            delta,
            boxes,
        );
        let vertical_blocked =
            (next.y - self.position.y).abs() < f64::EPSILON && self.vertical_velocity < 0.0;

        self.position = WorldVector::new(next.x, next.y.max(0.0), next.z);

        if self.position.y <= 0.0 {
            if !self.on_ground && self.vertical_velocity < -8.0 {
                let damage = ((-self.vertical_velocity - 8.0) / 40.0) as f32;

                self.set_health(self.health - damage);
            }

            self.vertical_velocity = 0.0;
            self.on_ground = true;
        } else if vertical_blocked {
            self.vertical_velocity = 0.0;
            self.on_ground = true;
        } else {
            self.on_ground = self.position.y < 0.2 && self.vertical_velocity <= 0.0;
        }
    }

    /// Updates stance from crouch input and grounded state.
    fn update_stance(&mut self, input: &PlayerInput) {
        self.stance = if input.crouch {
            PlayerStance::Crouched
        } else if !self.on_ground {
            PlayerStance::Falling
        } else {
            PlayerStance::Standing
        };
    }

    /// Updates view-cone interaction detection, hold progress and completion.
    fn update_interaction(
        &mut self,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        _boxes: &[CollisionBox],
    ) -> Vec<InteractionEvent> {
        let mut events = Vec::new();
        let eye = self.eye_position();
        let direction = self.look_direction();
        let candidate = nearest_target(eye, direction, targets);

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
        self.progress_seconds += TICK_SECONDS;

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

/// Converts two opposing input flags into a signed axis.
fn axis_value(positive: bool, negative: bool) -> f64 {
    f64::from(u8::from(positive)) - f64::from(u8::from(negative))
}
