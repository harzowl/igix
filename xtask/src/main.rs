#![deny(unsafe_code)]

//! Repository checks and generated-reference commands.

use std::fs::File;
use std::io::Write;
use std::path::Path;

use repo_kit_checks::Config;
use repo_kit_checks::clap::Parser;
use repo_kit_checks::xtask::{Project, run};

/// Repository-relative path of the generated configuration reference.
const CONFIG_DOC_PATH: &str = "docs/configuration.md";

/// Options for the `config-doc` command.
#[derive(Debug, Parser)]
#[command(name = "config-doc", about = "Generate or check docs/configuration.md")]
struct ConfigDocOptions {
    /// Check whether the committed reference is stale instead of rewriting it.
    #[arg(long)]
    check: bool,
}

/// Entry point for the repository `xtask` runner.
fn main() -> std::process::ExitCode {
    run(IgixProject)
}

/// IGIX-specific configuration, checks and generated-reference commands.
struct IgixProject;

impl Project for IgixProject {
    fn configure(&self, config: &mut Config) {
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

        config.generated_spellings = generated_spellings;
    }

    fn check(&self, _root: &Path) -> Vec<String> {
        verify_config_doc().err().into_iter().collect()
    }

    fn command(&mut self, name: &str, args: &[String]) -> Option<Result<(), String>> {
        match name {
            "config-doc" => Some(run_config_doc(args)),
            _ => None,
        }
    }
}

/// Parses `config-doc` options and runs the selected mode.
fn run_config_doc(args: &[String]) -> Result<(), String> {
    let options = ConfigDocOptions::try_parse_from(
        std::iter::once("config-doc".to_owned()).chain(args.iter().cloned()),
    )
    .map_err(|error| error.to_string())?;

    if options.check {
        verify_config_doc()
    } else {
        write_config_doc()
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
