//! Typed mission gameplay task projections.

mod family;
mod fields;
mod project;
pub(crate) mod task_state;
mod types;

pub use project::project_mission_gameplay;
pub use types::{
    GameplayField, GameplayFieldValue, GameplayTaskFamily, GameplayTaskRecord, MissionGameplayData,
};
