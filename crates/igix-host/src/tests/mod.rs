//! Unit tests for host camera, input, HUD, window defaults and session prep.

mod audio;
mod camera;
mod character_animation;
mod collision_layers;
mod cursor;
mod cutscene_filter;
mod effects;
mod effects_terrain;
mod fixture;
mod gameplay_hud;
mod hud;
mod input;
mod object_presentation;
mod pause;
mod profile;
mod profile_input;
mod session;
mod startup;
mod status_screen;
mod view_model;

/// Returns whether two floating-point values agree within a small tolerance.
pub(crate) fn approx(left: f32, right: f32) -> bool {
    (left - right).abs() < 1.0e-3
}
