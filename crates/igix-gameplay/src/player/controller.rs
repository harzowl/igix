//! Deterministic player movement, camera, interaction and HUD state.

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};

use super::collision::{CollisionWorld, ground_snap_distance, probe_ground, resolve_human_motion};
use super::types::{
    InteractionEvent, InteractionTarget, PlayerFrame, PlayerInput, PlayerStance, StationaryGunView,
    WorldVector,
};
use super::view::nearest_target;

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

    /// Places the player's feet on the highest support below the current position.
    pub fn settle_on_ground(&mut self, world: &CollisionWorld) {
        let probe = probe_ground(self.position, self.stance == PlayerStance::Crouched, world);

        if let Some(ground_y) = probe.ground_y {
            self.position = WorldVector::new(self.position.x, ground_y, self.position.z);
            self.vertical_velocity = 0.0;
            self.on_ground = true;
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
                .unwrap_or_else(|| self.frame(Vec::new(), world));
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

        if delta_seconds > 0.0 {
            self.move_body(input, general, locomotion, world, delta_seconds);
            self.update_stance(input);
        }

        let events = self.update_interaction(input, targets, world, delta_seconds);
        let frame = self.frame(events, world);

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
        let forward_axis = axis_sign(input.forward, input.backward);
        let side_axis = axis_sign(input.right, input.left);
        let crouched = input.crouch || self.stance == PlayerStance::Crouched;
        let root = locomotion.ground_velocity(crouched, forward_axis, side_axis);
        let scale = f64::from(general.movement_scale);
        let yaw = self.yaw_degrees.to_radians();
        let forward = WorldVector::new(yaw.sin(), 0.0, yaw.cos());
        let right = WorldVector::new(-yaw.cos(), 0.0, yaw.sin());
        let horizontal = forward
            .scale(root.forward * scale * delta_seconds)
            .offset_by(right.scale(root.right * scale * delta_seconds));
        let jumping = input.jump && self.on_ground && self.stance != PlayerStance::Crouched;

        if jumping {
            self.vertical_velocity = general.jump_speed_metres_per_second();
            self.on_ground = false;
        }

        let gravity =
            FALL_ACCELERATION_RAW_PER_TICK_SQUARED * RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

        self.vertical_velocity -= gravity * delta_seconds;

        let desired = self.position.offset_by(WorldVector::new(
            horizontal.x,
            self.vertical_velocity * delta_seconds,
            horizontal.z,
        ));
        let motion = resolve_human_motion(
            self.position,
            desired,
            self.stance == PlayerStance::Crouched,
            self.on_ground,
            world,
        );

        self.apply_ground_probe(motion, jumping, world);
    }

    /// Resolves ground contact and landing damage after the swept motion.
    fn apply_ground_probe(
        &mut self,
        motion: super::collision::MotionResult,
        jumping: bool,
        world: &CollisionWorld,
    ) {
        let snapped_from_ground = self.on_ground && !jumping;
        let probe_base = WorldVector::new(
            motion.position.x,
            self.position.y.max(motion.position.y),
            motion.position.z,
        );
        let probe = probe_ground(probe_base, self.stance == PlayerStance::Crouched, world);
        let snap_limit = if snapped_from_ground {
            ground_snap_distance()
        } else {
            0.0
        };
        let landed = probe
            .ground_y
            .filter(|ground_y| motion.position.y - *ground_y <= snap_limit);

        if let Some(ground_y) = landed {
            if !self.on_ground && self.vertical_velocity < -14.0 {
                let damage = ((-self.vertical_velocity - 14.0) / 40.0) as f32;

                self.set_health(self.health - damage);
            }

            self.position = WorldVector::new(motion.position.x, ground_y, motion.position.z);
            self.vertical_velocity = 0.0;
            self.on_ground = true;

            return;
        }

        self.position = motion.position;
        self.on_ground = false;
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
        _world: &CollisionWorld,
        delta_seconds: f64,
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

/// Converts two opposing input flags into a signed discrete axis.
fn axis_sign(positive: bool, negative: bool) -> i8 {
    i8::from(positive) - i8::from(negative)
}
