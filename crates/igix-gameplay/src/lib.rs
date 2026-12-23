#![deny(unsafe_code)]

//! Bevy-free retail gameplay definitions and typed mission gameplay projections.
//!
//! The crate executes the retail weapon, ammunition, human-player, material,
//! weapon-config, sound, configuration-profile, physics-object, animation-trigger
//! and subtitle QVM scripts through the generic runtime with native bindings,
//! builds canonical gameplay data models with override and raw-value preservation,
//! and projects mission task records into typed declared fields whose gameplay
//! families come from the `igix-mission` task taxonomy owner.

pub(crate) mod coords;
pub mod definitions;
mod error;
pub mod flow;
mod host;
mod localization;
pub mod mission;
pub mod player;
pub mod player_profile;
pub mod random;
mod script;
pub mod sound;
pub mod systems;
mod value;

pub use error::{GameplayError, GameplayErrorKind};
pub use host::{ExplosionEvent, GameplayFrame, GameplaySession};
pub use igix_mission::ColorRgb;
pub use localization::MessageCatalog;
pub use player_profile::{ActivePlayerProfile, GameplayAudioSettings};
pub use sound::{
    SoundChannel, SoundPlaybackFlags, SoundPlaybackMix, SoundPlaybackParameters,
    SoundPlaybackPlacement, SoundPlaybackRequest, SoundPlaybackSpatial, SoundSourceOrientation,
};
pub use value::DataValue;

#[cfg(test)]
mod tests;
