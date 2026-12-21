//! Grounded contact and landing resolution for the player controller.

use super::super::collision::{CollisionWorld, GroundProbe, MotionResult, ground_snap_distance};
use super::super::types::{PlayerMotionEvent, PlayerMotionEventKind, PlayerStance, WorldVector};
use super::PlayerController;

impl PlayerController {
    /// Stores one resolved grounded contact position, velocity and surface material.
    pub(super) fn apply_ground_contact(
        &mut self,
        x: f64,
        z: f64,
        ground_y: f64,
        material: Option<i16>,
    ) {
        self.position = WorldVector::new(x, ground_y, z);
        self.vertical_velocity = 0.0;
        self.air_velocity = WorldVector::ZERO;
        self.on_ground = true;
        self.ground_material = material.unwrap_or(-1);
    }

    /// Resolves ground contact and landing damage after the swept motion.
    pub(super) fn apply_ground_probe(&mut self, motion: MotionResult, world: &CollisionWorld) {
        let snapped_from_ground = self.on_ground;
        let probe_base = WorldVector::new(
            motion.position.x,
            self.position.y.max(motion.position.y),
            motion.position.z,
        );
        let probe = GroundProbe::probe(probe_base, self.stance == PlayerStance::Crouched, world);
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

            self.apply_ground_contact(
                motion.position.x,
                motion.position.z,
                ground_y,
                probe.material,
            );

            if !snapped_from_ground {
                self.pending_motion_events.push(PlayerMotionEvent {
                    position: self.position,
                    material: self.ground_material,
                    kind: PlayerMotionEventKind::Landing,
                });
            }

            return;
        }

        self.position = motion.position;
        self.on_ground = false;
    }
}
