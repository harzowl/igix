//! First-person player movement, collision, interaction, camera and HUD state.

mod collision;
mod controller;
mod motion;
mod types;
mod view;

pub use collision::{
    CollisionBox, CollisionTriangle, CollisionWorld, SurfaceHit, TerrainCollisionSource,
};
pub use controller::PlayerController;
pub use types::{
    CameraMode, CameraPose, InteractionEvent, InteractionTarget, PlayerFrame, PlayerHud,
    PlayerInput, PlayerMotionEvent, PlayerMotionEventKind, PlayerStance, StationaryGunView,
    WeaponHud, WorldVector,
};
