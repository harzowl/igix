#![deny(unsafe_code)]

//! Thin IGIX executable entry point.

use std::ffi::OsString;
use std::process::ExitCode;

use igix::assets::DataRoot;
use igix::core::{BoundaryDiagnostic, DiagnosticStage, MissionPath};
use igix::gameplay::GameplaySession;
use igix::gameplay::player::WorldVector;
use igix::host::ViewerSession;
use igix::render::RenderSceneData;
use igix::settings::{ConfigError, Settings, clap};
use igix::world::load_world;

/// Package version printed by `--version`.
const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Exit code for usage and settings errors.
const SETTINGS_EXIT_CODE: u8 = 2;

/// Exit code for data, load and runtime failures.
const RUNTIME_EXIT_CODE: u8 = 1;

/// Entry point for the IGIX executable.
fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();

    if is_version_request(&args) {
        println!("igix {PACKAGE_VERSION}");

        return ExitCode::SUCCESS;
    }

    let settings = match Settings::try_load_from(args) {
        Ok(settings) => settings,
        Err(error) => return report_config_error(error),
    };

    run_viewer(settings)
}

/// Returns whether the arguments are exactly a version request.
fn is_version_request(args: &[OsString]) -> bool {
    args.len() == 2 && matches!(args[1].to_str(), Some("--version" | "-V"))
}

/// Prints a configuration or command-line error with the agreed exit code.
fn report_config_error(error: ConfigError) -> ExitCode {
    if let ConfigError::Cli { source } = &error {
        if matches!(source.kind(), clap::error::ErrorKind::DisplayHelp) {
            if let Err(print_error) = source.print() {
                eprintln!("error: settings: {print_error}");

                return ExitCode::from(SETTINGS_EXIT_CODE);
            }

            return ExitCode::SUCCESS;
        }

        let rendered = source.render().to_string();
        let detail = rendered
            .trim()
            .strip_prefix("error: ")
            .unwrap_or(rendered.trim());

        eprintln!("error: settings: {detail}");

        return ExitCode::from(SETTINGS_EXIT_CODE);
    }

    eprintln!("error: settings: {error}");

    ExitCode::from(SETTINGS_EXIT_CODE)
}

/// Validates settings and loads everything before launching the host window.
fn run_viewer(settings: Settings) -> ExitCode {
    let session = match prepare_viewer(settings) {
        Ok(session) => session,
        Err(error) => return report_failure(&error),
    };

    match session.launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report_failure(error.diagnostic()),
    }
}

/// Prepares a viewer session without creating any window.
fn prepare_viewer(settings: Settings) -> Result<ViewerSession, BoundaryDiagnostic> {
    let mission = validate_settings(&settings)?;
    let root = DataRoot::open(&settings.paths.game_dir).map_err(|error| error.diagnostic())?;
    let world = load_world(&root, &mission).map_err(|error| error.diagnostic())?;
    let render_scene = RenderSceneData::from_world(&world);
    let spawn = WorldVector::new(
        f64::from(world.spawn.render_position.x),
        f64::from(world.spawn.render_position.y),
        f64::from(world.spawn.render_position.z),
    );
    let spawn_yaw = f64::from(world.spawn.camera_yaw).to_degrees();
    let gameplay = GameplaySession::load(&root, &mission, spawn, spawn_yaw)
        .map_err(|error| error.diagnostic())?;

    ViewerSession::prepare_with_gameplay(settings, &world, render_scene, Some(gameplay))
        .map_err(|error| error.diagnostic().clone())
}

/// Validates settings values and the mission path before data access.
fn validate_settings(settings: &Settings) -> Result<MissionPath, BoundaryDiagnostic> {
    settings.validate_viewer_values().map_err(|error| {
        BoundaryDiagnostic::new(DiagnosticStage::Settings, error.field(), error.reason())
    })?;

    MissionPath::parse(&settings.viewer.mission).map_err(|error| {
        BoundaryDiagnostic::new(
            DiagnosticStage::Settings,
            "viewer.mission",
            error.to_string(),
        )
    })
}

/// Prints one structured diagnostic and maps its stage to the exit contract.
fn report_failure(diagnostic: &BoundaryDiagnostic) -> ExitCode {
    eprintln!("error: {diagnostic}");

    let code = if diagnostic.stage == DiagnosticStage::Settings {
        SETTINGS_EXIT_CODE
    } else {
        RUNTIME_EXIT_CODE
    };

    ExitCode::from(code)
}
