#![deny(unsafe_code)]

//! Thin IGIX executable entry point.

use std::ffi::OsString;
use std::process::ExitCode;

use igix::core::MissionPath;
use igix::settings::{ConfigError, Settings, clap};

/// Package version printed by `--version`.
const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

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

    if let Err(error) = validate_settings(&settings) {
        eprintln!("error: {error}");

        return ExitCode::from(2);
    }

    // TODO(#27): hand validated settings to the viewer host once it lands.
    ExitCode::SUCCESS
}

/// Returns whether the arguments are exactly a version request.
fn is_version_request(args: &[OsString]) -> bool {
    args.len() == 2 && matches!(args[1].to_str(), Some("--version" | "-V"))
}

/// Prints a configuration or command-line error with the agreed exit code.
fn report_config_error(error: ConfigError) -> ExitCode {
    if let ConfigError::Cli { source } = &error {
        let is_help = matches!(source.kind(), clap::error::ErrorKind::DisplayHelp);

        if let Err(print_error) = source.print() {
            eprintln!("error: {print_error}");

            return ExitCode::from(2);
        }

        if is_help {
            return ExitCode::SUCCESS;
        }

        return ExitCode::from(2);
    }

    eprintln!("error: {error}");

    ExitCode::from(2)
}

/// Validates parsed settings before any viewer host work begins.
fn validate_settings(settings: &Settings) -> Result<(), String> {
    settings
        .validate_viewer_values()
        .map_err(|error| error.to_string())?;

    MissionPath::parse(&settings.viewer.mission)
        .map(|_| ())
        .map_err(|error| format!("viewer.mission: {error}"))
}
