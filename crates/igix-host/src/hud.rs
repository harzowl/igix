//! Debug HUD model and bounded load/camera/frame text formatting.

use std::fmt::Write as _;

use igix_render::RenderStats;
use igix_world::WorldStats;

use crate::gameplay::{CameraPerspective, CameraPose, ViewerMode};

/// Longest single-line latest diagnostic retained in the HUD summary.
const MAX_LATEST_CHARS: usize = 96;

/// Structural world and render counts copied once before window startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HudLoadSummary {
    /// Selected mission path relative to the missions directory.
    mission: String,

    /// Extracted mission, placement, terrain and sky counts.
    world: WorldStats,

    /// Planned render asset and draw counts.
    render: RenderStats,
}

impl HudLoadSummary {
    /// Captures the load summary from assembled world and render stats.
    pub(crate) fn new(mission: impl Into<String>, world: WorldStats, render: RenderStats) -> Self {
        Self {
            mission: mission.into(),
            world,
            render,
        }
    }
}

/// Warning and error status shown in the HUD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HudDiagnostics {
    /// Total non-fatal warning count from world and render planning.
    warnings: usize,

    /// Total fatal error count from world and render planning.
    errors: usize,

    /// Bounded latest diagnostic line, or `None` when no diagnostic exists.
    latest: Option<String>,
}

impl HudDiagnostics {
    /// Builds status from world and render planning counters.
    pub(crate) fn from_stats(world: &WorldStats, render: &RenderStats) -> Self {
        let warnings = world.warning_count + render.warning_count;
        let errors = world.error_count + render.error_count;
        let mut diagnostics = Self {
            warnings,
            errors,
            latest: None,
        };

        if warnings > 0 {
            diagnostics.set_latest(&format!("load reported {warnings} warning(s)"));
        }

        diagnostics
    }

    /// Stores the first line of a diagnostic bounded to the HUD limit.
    pub(crate) fn set_latest(&mut self, message: &str) {
        let line = message.lines().next().unwrap_or("").trim();

        if line.is_empty() {
            self.latest = None;

            return;
        }

        self.latest = Some(bound_line(line));
    }
}

/// Runtime camera and frame values combined with the static load summary.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HudFrame {
    /// Active viewer mode.
    pub(crate) mode: ViewerMode,

    /// Active gameplay camera perspective.
    pub(crate) view: CameraPerspective,

    /// Active camera pose and movement speed.
    pub(crate) pose: CameraPose,

    /// Smoothed frame duration in seconds.
    pub(crate) frame_time_seconds: f32,

    /// Smoothed frames per second.
    pub(crate) fps: f32,

    /// Whether pointer capture is active.
    pub(crate) captured: bool,
}

/// Complete HUD content model without any per-frame file or world parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HudModel {
    /// Static mission and scene structural counts.
    load: HudLoadSummary,

    /// Warning, error and latest diagnostic state.
    diagnostics: HudDiagnostics,
}

impl HudModel {
    /// Builds the HUD model from loaded world and renderer statistics.
    pub(crate) fn new(
        mission: impl Into<String>,
        world: &WorldStats,
        render: &RenderStats,
    ) -> Self {
        Self {
            load: HudLoadSummary::new(mission, *world, *render),
            diagnostics: HudDiagnostics::from_stats(world, render),
        }
    }

    /// Replaces the latest diagnostic line shown in the HUD.
    #[cfg(test)]
    pub(crate) fn set_latest_diagnostic(&mut self, message: &str) {
        self.diagnostics.set_latest(message);
    }

    /// Formats the complete debug HUD overlay for one frame.
    pub(crate) fn format(&self, frame: &HudFrame) -> String {
        let mut text = String::new();

        write_load_lines(&mut text, &self.load);
        write_camera_line(&mut text, frame);
        write_status_lines(&mut text, &self.diagnostics, frame.captured);

        text
    }

    /// Formats the compact gameplay HUD overlay for one frame.
    pub(crate) fn format_gameplay(&self, frame: &HudFrame) -> String {
        let mut text = String::new();

        let _ = writeln!(text, "Mission: {}", self.load.mission);
        let _ = writeln!(
            text,
            "Mode: {} | View: {}",
            frame.mode.label(),
            frame.view.label(),
        );
        write_pose_line(&mut text, "Player", &frame.pose);
        write_frame_line(&mut text, frame);
        write_hint_line(&mut text, frame.captured, true);

        text
    }
}

/// Writes mission, placement, asset and terrain load summary lines.
fn write_load_lines(text: &mut String, load: &HudLoadSummary) {
    let world = load.world;
    let render = load.render;

    let _ = writeln!(text, "Mission: {}", load.mission);
    let _ = writeln!(
        text,
        "Load: tasks {} | placements {} (Building {}, EditRigidObj {}, Door {}) | HumanPlayer {}",
        world.raw_task_count,
        world.static_placement_count,
        world.building_count,
        world.rigid_object_count,
        world.door_count,
        world.human_player_count,
    );
    let _ = writeln!(
        text,
        "Assets: models {} | textures {} | mesh sections {} | material assets {}",
        world.loaded_model_count,
        world.loaded_texture_count,
        world.loaded_mesh_section_count,
        render.material_asset_count,
    );
    let _ = writeln!(
        text,
        "Terrain: cells {} | triangles {} | materials {} | tile maps {} | textures {} | sky layers {}",
        world.terrain_cell_count,
        world.terrain_triangle_count,
        world.terrain_material_count,
        world.terrain_tile_map_count,
        world.terrain_texture_count,
        world.sky_layer_count,
    );
}

/// Writes the debug camera pose and frame timing lines.
fn write_camera_line(text: &mut String, frame: &HudFrame) {
    write_pose_line(text, "Camera", &frame.pose);
    write_frame_line(text, frame);
}

/// Writes one labelled camera or player pose line.
fn write_pose_line(text: &mut String, label: &str, pose: &CameraPose) {
    let position = pose.position;
    let yaw_degrees = pose.yaw.to_degrees();
    let pitch_degrees = pose.pitch.to_degrees();

    let _ = writeln!(
        text,
        "{label}: position ({:.2}, {:.2}, {:.2}) m | yaw {:.1} deg | pitch {:.1} deg | speed {:.2} m/s",
        position.x, position.y, position.z, yaw_degrees, pitch_degrees, pose.speed,
    );
}

/// Writes the frame timing line.
fn write_frame_line(text: &mut String, frame: &HudFrame) {
    let _ = writeln!(
        text,
        "Frame: {:.2} ms | {:.1} FPS",
        frame.frame_time_seconds * 1000.0,
        frame.fps,
    );
}

/// Writes the capture hint line for gameplay or debug overlays.
fn write_hint_line(text: &mut String, captured: bool, gameplay: bool) {
    let hint = match (captured, gameplay) {
        (true, true) => "F1 HUD | F2 free-fly | F3 debug | V view | Esc release | Q quit",
        (false, _) => "Click the focused window to capture the mouse - Esc or Q quits",
        (true, false) => "Mouse captured - Esc releases; Esc or Q quits while released",
    };

    let _ = writeln!(text, "Hint: {hint}");
}

/// Writes warning/error status and the capture hint line.
fn write_status_lines(text: &mut String, diagnostics: &HudDiagnostics, captured: bool) {
    let latest = diagnostics.latest.as_deref().unwrap_or("none");

    let _ = writeln!(
        text,
        "Status: warnings {} | errors {} | latest: {}",
        diagnostics.warnings, diagnostics.errors, latest,
    );

    write_hint_line(text, captured, false);
}

/// Returns the first line limited to the HUD diagnostic character budget.
fn bound_line(line: &str) -> String {
    if line.chars().count() <= MAX_LATEST_CHARS {
        return line.to_owned();
    }

    let mut bounded: String = line.chars().take(MAX_LATEST_CHARS - 3).collect();

    bounded.push_str("...");

    bounded
}
