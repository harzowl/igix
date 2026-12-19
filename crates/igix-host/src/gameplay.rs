//! Gameplay mode, camera perspective and player camera controls.

use bevy::math::Vec3;
use igix_core::RenderPosition;

use crate::camera::{
    CameraInput, apply_look_angles, combined_planar, forward_from_yaw_pitch, normalize_yaw,
    offset_position, right_from_yaw,
};

/// Active viewer mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewerMode {
    /// Default mission gameplay mode with a grounded player camera.
    Gameplay,

    /// Developer free-fly camera mode toggled with F2.
    FreeFly,
}

impl ViewerMode {
    /// Returns the HUD label for this mode.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Gameplay => "Gameplay",
            Self::FreeFly => "FreeFly",
        }
    }
}

/// Active gameplay camera perspective.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CameraPerspective {
    /// First-person camera at player eye height.
    FirstPerson,

    /// Third-person camera orbiting behind and above the player.
    ThirdPerson,
}

impl CameraPerspective {
    /// Returns the HUD label for this camera perspective.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "First Person",
            Self::ThirdPerson => "Third Person",
        }
    }
}

/// Standing eye height above the player feet anchor in metres.
pub(crate) const PLAYER_EYE_HEIGHT: f32 = 0.69;

/// Distance behind the player eye anchor for third-person view.
pub(crate) const THIRD_PERSON_DISTANCE: f32 = 3.4;

/// Horizontal shoulder offset for third-person view.
pub(crate) const THIRD_PERSON_SHOULDER: f32 = 0.35;

/// Vertical lift above the eye anchor for third-person view.
pub(crate) const THIRD_PERSON_HEIGHT: f32 = 0.35;

/// Default walking speed in metres per second for gameplay movement.
pub(crate) const PLAYER_WALK_SPEED: f32 = 5.0;

/// Running speed in metres per second while boost is held in gameplay.
pub(crate) const PLAYER_RUN_SPEED: f32 = 8.0;

/// Gameplay player pose and look state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GameplayCamera {
    /// Player feet position in render-local metres.
    feet: RenderPosition,

    /// Look yaw in radians around world up.
    yaw: f32,

    /// Look pitch in radians above the horizon.
    pitch: f32,

    /// Walking speed in metres per second.
    walk_speed: f32,

    /// Running speed in metres per second.
    run_speed: f32,

    /// Last active movement speed in metres per second.
    current_speed: f32,
}

impl GameplayCamera {
    /// Builds a gameplay player at the spawn eye pose with feet under the eye anchor.
    pub(crate) fn new(spawn_eye: RenderPosition, yaw: f32, pitch: f32) -> Self {
        Self {
            feet: RenderPosition {
                x: spawn_eye.x,
                y: spawn_eye.y - PLAYER_EYE_HEIGHT,
                z: spawn_eye.z,
            },
            yaw: normalize_yaw(yaw),
            pitch: pitch.clamp(
                -(std::f32::consts::FRAC_PI_2 - 0.01),
                std::f32::consts::FRAC_PI_2 - 0.01,
            ),
            walk_speed: PLAYER_WALK_SPEED,
            run_speed: PLAYER_RUN_SPEED,
            current_speed: 0.0,
        }
    }

    /// Applies mouse look to the player view.
    pub(crate) fn apply_look(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        apply_look_angles(
            &mut self.yaw,
            &mut self.pitch,
            delta_x,
            delta_y,
            sensitivity,
        );
    }

    /// Advances gameplay look and horizontal movement for one frame delta.
    pub(crate) fn advance(&mut self, input: CameraInput, delta_seconds: f32, sensitivity: f32) {
        self.apply_look(input.look_x, input.look_y, sensitivity);

        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            self.current_speed = 0.0;

            return;
        }

        let forward = forward_from_yaw_pitch(self.yaw, 0.0);
        let right = right_from_yaw(self.yaw);
        let planar = combined_planar(forward, right, input.forward, input.right);
        let moving = planar.length_squared() > 0.0;
        let speed = if input.boost {
            self.run_speed
        } else {
            self.walk_speed
        };
        let move_offset = planar * speed * delta_seconds;

        self.feet = offset_position(self.feet, move_offset);
        self.current_speed = if moving { speed } else { 0.0 };
    }

    /// Returns the player feet position.
    #[cfg(test)]
    pub(crate) fn feet(&self) -> RenderPosition {
        self.feet
    }

    /// Returns current look yaw.
    #[cfg(test)]
    pub(crate) fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Returns current look pitch.
    #[cfg(test)]
    pub(crate) fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Returns the last active movement speed.
    #[cfg(test)]
    pub(crate) fn current_speed(&self) -> f32 {
        self.current_speed
    }

    /// Returns the eye anchor position at the player feet.
    pub(crate) fn eye_position(&self) -> RenderPosition {
        RenderPosition {
            x: self.feet.x,
            y: self.feet.y + PLAYER_EYE_HEIGHT,
            z: self.feet.z,
        }
    }

    /// Computes the active camera pose for the requested perspective.
    pub(crate) fn camera_pose(&self, perspective: CameraPerspective) -> CameraPose {
        let eye = self.eye_position();

        let position = match perspective {
            CameraPerspective::FirstPerson => eye,
            CameraPerspective::ThirdPerson => {
                let forward = self.view_forward_3d();
                let right = right_from_yaw(self.yaw);
                let offset = forward * -THIRD_PERSON_DISTANCE
                    + right * THIRD_PERSON_SHOULDER
                    + Vec3::Y * THIRD_PERSON_HEIGHT;

                offset_position(eye, offset)
            }
        };

        CameraPose {
            position,
            yaw: self.yaw,
            pitch: self.pitch,
            speed: self.current_speed,
        }
    }

    /// Computes the pitched unit view direction.
    fn view_forward_3d(&self) -> Vec3 {
        forward_from_yaw_pitch(self.yaw, self.pitch)
    }
}

/// Resolved active camera pose used for transform and HUD updates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CameraPose {
    /// Render-local camera position.
    pub(crate) position: RenderPosition,

    /// Camera yaw in radians.
    pub(crate) yaw: f32,

    /// Camera pitch in radians.
    pub(crate) pitch: f32,

    /// Effective movement speed in metres per second.
    pub(crate) speed: f32,
}
