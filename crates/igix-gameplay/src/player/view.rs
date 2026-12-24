//! Player camera pose, contextual modes, view-cone interactions and HUD.

use super::collision::CollisionWorld;
use super::controller::{
    CROUCHED_EYE_HEIGHT, GUN_VIEW_FORWARD, GUN_VIEW_LATERAL, LEAN_WALL_GAP, MAX_PITCH_DEGREES,
    OCCLUSION_STANDOFF, ORBIT_MAX_DISTANCE, ORBIT_MIN_DISTANCE, PlayerController,
    STANDING_EYE_HEIGHT,
};
use super::types::{
    CameraLeanOffset, CameraMode, CameraPose, InteractionEvent, InteractionTarget, PlayerFrame,
    PlayerHud, PlayerMotionEvent, PlayerStance, StationaryGunView, WorldVector,
};

impl PlayerController {
    /// Returns the un-leaned stance-dependent eye position in metres.
    pub(super) fn base_eye_position(&self) -> WorldVector {
        let eye_height = if self.stance == PlayerStance::Crouched {
            CROUCHED_EYE_HEIGHT
        } else {
            STANDING_EYE_HEIGHT
        };

        WorldVector::new(
            self.position.x,
            self.position.y + eye_height,
            self.position.z,
        )
    }

    /// Returns the current recovered HumanView lean offsets in metres.
    pub(super) fn lean_offset(&self) -> CameraLeanOffset {
        self.aim_state.lean_offset
    }

    /// Returns the camera eye after applying Peek lean and sweeping against world geometry.
    pub(super) fn eye_position(&self, world: &CollisionWorld) -> WorldVector {
        let eye = self.base_eye_position();
        let lean = self.lean_offset();

        if lean.sideways_metres == 0.0 && lean.up_metres == 0.0 {
            return eye;
        }

        let yaw = self.effective_yaw_degrees().to_radians();
        let right = WorldVector::horizontal(-yaw.cos(), yaw.sin());
        let end = eye
            .offset_by(right.scale(lean.sideways_metres))
            .offset_by(WorldVector::vertical(lean.up_metres));
        let Some(hit) = world.segment_camera_hit(eye, end) else {
            return end;
        };
        let line = end.minus(eye);
        let length = line.length();

        if length <= f64::EPSILON {
            return eye;
        }

        let reach = (hit.distance - LEAN_WALL_GAP).max(0.0);
        let share = reach / length;

        eye.offset_by(line.scale(share))
    }

    /// Advances interaction detection and returns the resolved gameplay frame.
    pub(super) fn frame(
        &self,
        events: Vec<InteractionEvent>,
        motion_events: Vec<PlayerMotionEvent>,
        world: &CollisionWorld,
    ) -> PlayerFrame {
        let fall_offset = self.fall_camera_offset_metres();
        let eye = self
            .eye_position(world)
            .offset_by(WorldVector::vertical(fall_offset));
        let direction = self.look_direction();
        let mode = self.camera_mode();
        let camera_position = match mode {
            CameraMode::FirstPerson { .. } => eye,
            CameraMode::ContextOrbit { distance } => {
                let hit_distance = eye.orbit_distance(direction, world, distance);

                eye.minus(direction.scale(hit_distance))
            }
            CameraMode::StationaryGun { .. } => eye,
        };

        PlayerFrame {
            camera: CameraPose {
                position: camera_position,
                direction,
                mode,
                pitch_degrees: self.effective_pitch_degrees(),
                lean_offset: self.lean_offset(),
                view_model_offset_metres: self.fall_view_model_offset_metres(),
                view_model_forward_offset_metres: self.view_model_forward_offset_metres(),
                fov_scale: self.aim_state.fov_scale,
            },
            hud: self.hud_snapshot(self.aim_state.active_target.is_some()),
            events,
            motion_events,
        }
    }

    /// Returns the current camera pose without advancing the 30 Hz logic tick.
    #[must_use]
    pub fn camera_pose(&self, world: &CollisionWorld) -> CameraPose {
        if let Some(frame) = &self.aim_state.paused_frame {
            return frame.camera;
        }

        if let Some(gun) = self.aim_state.gun_view {
            return self.gun_frame(gun, world).camera;
        }

        self.frame(Vec::new(), Vec::new(), world).camera
    }

    /// Builds the current contextual camera mode.
    fn camera_mode(&self) -> CameraMode {
        if self.aim_state.gun_view.is_some() {
            return CameraMode::StationaryGun {
                lateral: GUN_VIEW_LATERAL,
                forward: GUN_VIEW_FORWARD,
            };
        }

        let interacting =
            self.aim_state.active_target.is_some() && self.aim_state.progress_seconds > 0.0;

        if interacting
            && self
                .aim_state
                .active_target
                .as_ref()
                .is_some_and(|target| target.contextual_orbit)
        {
            CameraMode::ContextOrbit { distance: 2.0 }
        } else {
            let eye_height = if self.stance == PlayerStance::Crouched {
                CROUCHED_EYE_HEIGHT
            } else {
                STANDING_EYE_HEIGHT
            };

            CameraMode::FirstPerson { eye_height }
        }
    }

    /// Builds the stationary-gun override camera frame.
    pub(super) fn gun_frame(&self, gun: StationaryGunView, _world: &CollisionWorld) -> PlayerFrame {
        let yaw_degrees = gun.yaw_degrees + self.aim_state.recoil_yaw_degrees;
        let yaw = yaw_degrees.to_radians();
        let yaw_sin = yaw.sin();
        let yaw_cos = yaw.cos();
        let forward = WorldVector::horizontal(yaw_sin, yaw_cos);
        let right = WorldVector::horizontal(yaw_cos, -yaw_sin);
        let view_pitch = (gun.pitch_degrees + self.aim_state.recoil_pitch_degrees)
            .clamp(-MAX_PITCH_DEGREES, MAX_PITCH_DEGREES);
        let pitch = view_pitch.to_radians();
        let elevation = WorldVector::new(
            forward.x * pitch.cos(),
            pitch.sin(),
            forward.z * pitch.cos(),
        );
        let position = gun
            .position
            .offset_by(right.scale(GUN_VIEW_LATERAL))
            .offset_by(forward.scale(GUN_VIEW_FORWARD));

        PlayerFrame {
            camera: CameraPose {
                position,
                direction: elevation.normalized(),
                mode: CameraMode::StationaryGun {
                    lateral: GUN_VIEW_LATERAL,
                    forward: GUN_VIEW_FORWARD,
                },
                pitch_degrees: view_pitch,
                lean_offset: CameraLeanOffset::default(),
                view_model_offset_metres: 0.0,
                view_model_forward_offset_metres: 0.0,
                fov_scale: self.aim_state.fov_scale,
            },
            hud: self.hud_snapshot(false),
            events: Vec::new(),
            motion_events: Vec::new(),
        }
    }

    /// Returns normalized view direction from current yaw and pitch plus recoil.
    pub(super) fn look_direction(&self) -> WorldVector {
        let yaw = self.effective_yaw_degrees().to_radians();
        let pitch = self.effective_pitch_degrees().to_radians();

        WorldVector::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        )
        .normalized()
    }

    /// Builds the current HUD snapshot from player state.
    fn hud_snapshot(&self, has_prompt: bool) -> PlayerHud {
        let (prompt, duration) = if let Some(target) = &self.aim_state.active_target
            && has_prompt
        {
            (Some(target.prompt_key.clone()), target.duration_seconds)
        } else {
            (None, 0.0)
        };
        let progress = if duration > 0.0 {
            (self.aim_state.progress_seconds / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };

        PlayerHud {
            health: self.motion_state.health,
            max_health: self.motion_state.max_health,
            interaction_prompt: prompt,
            interaction_progress: progress,
            interaction_duration: duration,
            paused: self.motion_state.control.paused,
            stance: self.stance,
        }
    }

    /// Returns a HUD snapshot using current active interaction state.
    #[must_use]
    pub fn hud(&self) -> PlayerHud {
        self.hud_snapshot(self.aim_state.active_target.is_some())
    }
}

impl InteractionTarget {
    /// Finds the nearest target inside radius and view cone from eye position.
    pub(super) fn nearest(
        eye: WorldVector,
        direction: WorldVector,
        targets: &[InteractionTarget],
    ) -> Option<Self> {
        let mut best: Option<(f64, InteractionTarget)> = None;

        for target in targets {
            let offset = target.position.minus(eye);
            let distance = offset.length();

            if distance > target.radius {
                continue;
            }

            let alignment = if distance <= f64::EPSILON {
                1.0
            } else {
                let unit = offset.normalized();
                let dot = unit.x * direction.x + unit.y * direction.y + unit.z * direction.z;

                dot.clamp(-1.0, 1.0)
            };
            let cone = target.view_angle_degrees.to_radians().cos();

            if alignment < cone {
                continue;
            }

            if best
                .as_ref()
                .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                best = Some((distance, target.clone()));
            }
        }

        best.map(|(_, target)| target)
    }
}

impl WorldVector {
    /// Clamps orbit distance and pulls the camera back before occluding geometry.
    pub(crate) fn orbit_distance(
        self,
        direction: WorldVector,
        world: &CollisionWorld,
        requested: f64,
    ) -> f64 {
        let desired = requested.clamp(ORBIT_MIN_DISTANCE, ORBIT_MAX_DISTANCE);
        let target = self.minus(direction.scale(desired));

        if let Some(hit) = world.segment_camera_hit(self, target) {
            return (hit.distance - OCCLUSION_STANDOFF).clamp(ORBIT_MIN_DISTANCE, desired);
        }

        desired
    }
}
