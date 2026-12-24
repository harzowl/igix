//! First-person player movement, collision, interaction, camera and HUD state.

pub mod collision;
pub(crate) mod controller;
pub mod fence;
pub(crate) mod motion;
pub(crate) mod types;
pub(crate) mod view;

pub use collision::{
    CollisionBox, CollisionTriangle, CollisionWorld, SurfaceHit, TerrainCollisionSource,
};
pub use controller::PlayerController;
pub use fence::FenceHazard;
pub use types::{
    CameraLeanOffset, CameraMode, CameraPose, InteractionEvent, InteractionTarget, PlayerFrame,
    PlayerHud, PlayerInput, PlayerMotionEvent, PlayerMotionEventKind, PlayerStance,
    PlayerWeaponInput, StationaryGunView, ViewModelRotation, WeaponHud, WorldVector,
};
