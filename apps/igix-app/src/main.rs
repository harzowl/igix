#![deny(unsafe_code)]

//! Thin IGIX executable entry point.

use std::ffi::OsString;
use std::process::ExitCode;

use igix::assets::DataRoot;
use igix::core::{BoundaryDiagnostic, DiagnosticStage, MissionPath};
use igix::gameplay::player::WorldVector;
use igix::gameplay::{ActivePlayerProfile, GameplaySession};
use igix::host::trace::SettingsTraceExt;
use igix::host::{ProfileStartupSettings, ViewerSession};
use igix::render::RenderSceneData;
use igix::settings::{ConfigError, ExplicitSettings, Settings, clap};
use igix::world::WorldScene;
use keel_tools::config::{ConfigAudit, Loaded};
use keel_tools::trace::TraceGuards;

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

    let loaded = match load_settings(args) {
        Ok(loaded) => loaded,
        Err(error) => return report_config_error(error),
    };
    let Loaded {
        values,
        guards,
        audit,
    } = loaded;

    run_viewer(values.settings, guards, &audit)
}

/// Loads settings and initializes shared trace support through the config builder.
fn load_settings(args: Vec<OsString>) -> Result<Loaded<Settings>, ConfigError> {
    Settings::builder()
        .args(args)
        .trace_with(|settings| settings.trace_options())
        .load()
}

/// Returns whether the arguments are exactly a version request.
fn is_version_request(args: &[OsString]) -> bool {
    args.len() == 2 && matches!(args[1].to_str(), Some("--version" | "-V"))
}

/// Prints a configuration or command-line error with the agreed exit code.
fn report_config_error(error: ConfigError) -> ExitCode {
    if let ConfigError::Trace { source } = &error {
        eprintln!("error: trace: {source}");

        return ExitCode::from(RUNTIME_EXIT_CODE);
    }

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
fn run_viewer(settings: Settings, guards: Option<TraceGuards>, audit: &ConfigAudit) -> ExitCode {
    let session = match prepare_viewer(settings, audit) {
        Ok(session) => session,
        Err(error) => {
            drop(guards);

            return report_failure(&error);
        }
    };
    let result = session.launch();
    drop(guards);

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report_failure(error.diagnostic()),
    }
}

/// Applies profile-seeded settings and startup mission selection after opening data.
fn resolve_startup_settings(
    settings: &mut Settings,
    root: &DataRoot,
    audit: &ConfigAudit,
) -> Result<(), BoundaryDiagnostic> {
    let active_profile = ActivePlayerProfile::load(root).map_err(|error| error.diagnostic())?;
    let explicit = ExplicitSettings::from_audit(audit);

    ProfileStartupSettings::from(&active_profile)
        .apply_to(settings, &explicit)
        .map_err(|error| error.diagnostic().clone())?;

    if !explicit.contains("viewer.mission")
        && let Some(path) = active_profile
            .startup_mission_path(root)
            .map_err(|error| error.diagnostic())?
    {
        settings.viewer.mission = path;
    }

    Ok(())
}

/// Prepares a viewer session without creating any window.
fn prepare_viewer(
    mut settings: Settings,
    audit: &ConfigAudit,
) -> Result<ViewerSession, BoundaryDiagnostic> {
    let _span = tracing::info_span!("prepare_viewer").entered();
    let _ = validate_settings(&settings)?;
    let root = DataRoot::open(&settings.paths.game_dir).map_err(|error| error.diagnostic())?;
    resolve_startup_settings(&mut settings, &root, audit)?;
    let mission = validate_settings(&settings)?;
    let world = tracing::info_span!("load_world")
        .in_scope(|| WorldScene::builder().root(&root).mission(&mission).build())
        .map_err(|error| error.diagnostic())?;
    let render_scene =
        tracing::info_span!("build_render_scene").in_scope(|| RenderSceneData::from_world(&world));
    let feet = world.geometry.spawn.feet_position();
    let spawn = WorldVector::new(f64::from(feet.x), f64::from(feet.y), f64::from(feet.z));
    let spawn_yaw = f64::from(world.geometry.spawn.camera_yaw).to_degrees();
    let gameplay = tracing::info_span!("load_gameplay")
        .in_scope(|| {
            GameplaySession::builder()
                .root(&root)
                .mission_path(&mission)
                .spawn_position(spawn)
                .spawn_yaw(spawn_yaw)
                .build()
        })
        .map_err(|error| error.diagnostic())?;

    tracing::info_span!("prepare_host_session")
        .in_scope(|| {
            ViewerSession::builder()
                .settings(settings)
                .world(&world)
                .render_scene(render_scene)
                .gameplay(gameplay)
                .build()
        })
        .map_err(|error| error.diagnostic().clone())
}

/// Validates settings values and the mission path before data access.
fn validate_settings(settings: &Settings) -> Result<MissionPath, BoundaryDiagnostic> {
    settings.validate_viewer_values().map_err(|error| {
        BoundaryDiagnostic::builder()
            .stage(DiagnosticStage::Settings)
            .input(error.field())
            .reason(error.reason())
            .build()
    })?;

    MissionPath::parse(&settings.viewer.mission).map_err(|error| {
        BoundaryDiagnostic::builder()
            .stage(DiagnosticStage::Settings)
            .input("viewer.mission")
            .reason(error.to_string())
            .build()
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
