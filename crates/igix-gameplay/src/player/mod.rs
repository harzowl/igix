//! First-person player movement, collision, interaction, camera and HUD state.

mod collision;
mod controller;
mod types;
mod view;

pub use collision::{CollisionBox, move_player};
pub use controller::PlayerController;
pub use types::{
    CameraMode, CameraPose, InteractionEvent, InteractionTarget, PlayerFrame, PlayerHud,
    PlayerInput, PlayerStance, StationaryGunView, WorldVector,
};
