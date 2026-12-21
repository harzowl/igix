#![deny(unsafe_code)]

//! Repository checks and generated-reference commands.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use repo_kit_checks::Config;

/// Repository-relative path of the generated configuration reference.
const CONFIG_DOC_PATH: &str = "docs/configuration.md";

/// Entry point for the repository `xtask` runner.
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.as_slice() {
        [] => check(),
        [command] if command == "check" => check(),
        [command] if command == "config-doc" => config_doc(false),
        [command, flag] if command == "config-doc" && flag == "--check" => config_doc(true),
        _ => {
            eprintln!("usage: xtask [check | config-doc [--check]]");

            std::process::ExitCode::FAILURE
        }
    }
}

/// Runs the shared repository checks, project checks and reference freshness.
fn check() -> std::process::ExitCode {
    let mut generated_spellings: Vec<String> = igix_mission::TaskType::NAMES
        .iter()
        .chain(igix_mission::FieldType::NAMES.iter())
        .map(|name| (*name).to_string())
        .collect();
    generated_spellings.extend(
        igix_mission::task_field_names()
            .into_iter()
            .map(str::to_owned),
    );

    let config = Config {
        roots: roots(),
        generated_spellings,
        ..Config::default()
    };
    let failures = repo_kit_checks::check(&config);
    let mut passed = true;

    for failure in failures {
        eprintln!("{failure}");

        passed = false;
    }

    if let Err(error) = verify_config_doc() {
        eprintln!("{error}");

        passed = false;
    }

    if passed {
        println!("xtask check: ok");

        return std::process::ExitCode::SUCCESS;
    }

    std::process::ExitCode::FAILURE
}

/// Writes the generated configuration reference or checks that it is current.
fn config_doc(check_only: bool) -> std::process::ExitCode {
    let result = if check_only {
        verify_config_doc()
    } else {
        write_config_doc()
    };

    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");

            std::process::ExitCode::FAILURE
        }
    }
}

/// Checks that `docs/configuration.md` matches the settings schema output.
fn verify_config_doc() -> Result<(), String> {
    let expected = igix_settings::Settings::markdown();
    let path = Path::new(CONFIG_DOC_PATH);
    let actual = std::fs::read_to_string(path)
        .map_err(|error| format!("{CONFIG_DOC_PATH}: cannot read ({error})"))?;

    if actual != expected {
        return Err(format!(
            "{CONFIG_DOC_PATH} is stale; run `cargo xtask config-doc`"
        ));
    }

    Ok(())
}

/// Writes `docs/configuration.md` from the settings schema output.
fn write_config_doc() -> Result<(), String> {
    let rendered = igix_settings::Settings::markdown();
    let path = Path::new(CONFIG_DOC_PATH);
    let mut file = File::create(path)
        .map_err(|error| format!("{CONFIG_DOC_PATH}: cannot create ({error})"))?;

    file.write_all(rendered.as_bytes())
        .map_err(|error| format!("{CONFIG_DOC_PATH}: cannot write ({error})"))?;
    file.flush()
        .map_err(|error| format!("{CONFIG_DOC_PATH}: cannot flush ({error})"))?;
    println!("wrote {CONFIG_DOC_PATH}");

    Ok(())
}

/// Returns the source roots that exist in this workspace.
fn roots() -> Vec<PathBuf> {
    ["src", "apps", "crates", "xtask"]
        .into_iter()
        .filter(|root| Path::new(root).is_dir())
        .map(PathBuf::from)
        .collect()
}
