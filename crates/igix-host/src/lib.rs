#![deny(unsafe_code)]

//! Bevy viewer host for the IGIX map fly-around.
//!
//! The host consumes validated settings, a Bevy-free world scene and a
//! prebuilt render scene before opening a window. It owns the window
//! defaults, free-fly camera inputs, pointer capture and release state,
//! debug HUD overlay and clean quit handling. Fatal load failures stay
//! outside the host window boundary.

mod audio;
mod camera;
mod character_animation;
mod combat_effects;
mod cursor;
mod cutscene_filter;
mod cutscene_filter_line;
mod cutscene_filter_state;
mod cutscene_overlay;
mod cutscene_overlay_elements;
mod cutscene_overlay_metrics;
mod cutscene_overlay_text;
mod effect_hash;
mod effect_mesh;
mod effect_models;
mod effect_policy;
mod error;
mod gameplay;
mod gameplay_hud;
mod hud;
mod input;
mod input_config;
mod input_map;
mod input_tokens;
mod object_presentation;
mod pause;
mod pause_ui;
mod profile_settings;
mod runtime;
mod session;
mod status_hud;
mod status_screen;
mod status_screen_update;
mod timing;
pub mod trace;
mod ui;
mod view_model;
mod weather_effects;
mod window;

#[cfg(test)]
mod tests;

pub use error::HostError;
pub use profile_settings::ProfileStartupSettings;
pub use session::{ViewerSession, world_model_magic_vertices};
