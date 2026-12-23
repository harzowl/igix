//! Grounded contact and landing resolution for the player controller.

use crate::definitions::HumanPlayerGeneral;

use super::super::collision::{
    CollisionWorld, GroundProbe, MotionResult, ground_snap_distance, sliding_ground_snap_distance,
};
use super::super::types::{PlayerMotionEventKind, PlayerStance, WorldVector};
use super::PlayerController;

/// Recovered engine fall-speed threshold in metres per second.
const ENGINE_FALL_DAMAGE_THRESHOLD_METRES_PER_SECOND: f64 = 14.0;

/// Recovered fall-damage speed divisor (`1 / 13`).
const FALL_DAMAGE_DIVISOR: f64 = 13.0;

impl PlayerController {
    /// Stores one resolved grounded contact position, velocity and surface material.
    pub(super) fn apply_ground_contact(
        &mut self,
        x: f64,
        z: f64,
        ground_y: f64,
        material: Option<i16>,
        normal: Option<WorldVector>,
    ) {
        self.position = WorldVector::new(x, ground_y, z);
        self.motion_state.vertical_velocity = 0.0;
        self.air_velocity = WorldVector::ZERO;
        self.motion_state.on_ground = true;
        self.motion_state.ground_material = material.unwrap_or(-1);
        self.ground_normal = normal;
    }

    /// Resolves ground contact and landing damage after the swept motion.
    pub(super) fn apply_ground_probe(
        &mut self,
        motion: MotionResult,
        world: &CollisionWorld,
        general: &HumanPlayerGeneral,
    ) {
        let snapped_from_ground = self.motion_state.on_ground;
        let probe_base = WorldVector::new(
            motion.position.x,
            self.position.y.max(motion.position.y),
            motion.position.z,
        );
        let probe = GroundProbe::probe(probe_base, self.stance == PlayerStance::Crouched, world);
        let sliding = snapped_from_ground && self.slope_slide.length() > 0.0;
        let snap_limit = if sliding {
            sliding_ground_snap_distance()
        } else if snapped_from_ground {
            ground_snap_distance()
        } else {
            0.0
        };
        let landed = probe
            .ground_y
            .filter(|ground_y| motion.position.y - *ground_y <= snap_limit);

        if let Some(ground_y) = landed {
            let fall_speed = -self.motion_state.vertical_velocity;
            let mut fall_sound_tier = None;

            if !self.motion_state.on_ground
                && fall_speed > ENGINE_FALL_DAMAGE_THRESHOLD_METRES_PER_SECOND
            {
                let damage = ((fall_speed - ENGINE_FALL_DAMAGE_THRESHOLD_METRES_PER_SECOND)
                    / FALL_DAMAGE_DIVISOR
                    * general.fall_damage_scale()) as f32;

                if damage > 0.0 {
                    fall_sound_tier = general.fall_sound_tier(damage);
                    self.set_health(self.motion_state.health - damage);
                }
            }

            self.apply_ground_contact(
                motion.position.x,
                motion.position.z,
                ground_y,
                probe.material,
                probe.normal,
            );

            if !snapped_from_ground {
                self.push_motion_event(PlayerMotionEventKind::Landing { fall_sound_tier });
            }

            return;
        }

        self.position = motion.position;
        self.motion_state.on_ground = false;
        self.ground_normal = None;
    }
}
