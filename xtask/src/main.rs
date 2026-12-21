#![deny(unsafe_code)]

//! Repository checks and generated-reference commands.

use std::fs::File;
use std::io::Write;
use std::path::Path;

use repo_kit_checks::Config;
use repo_kit_checks::xtask::{Project, run};

/// Repository-relative path of the generated configuration reference.
const CONFIG_DOC_PATH: &str = "docs/configuration.md";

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
        match (name, args) {
            ("config-doc", []) => Some(write_config_doc()),
            ("config-doc", [flag]) if flag == "--check" => Some(verify_config_doc()),
            ("config-doc", _) => Some(Err("usage: xtask config-doc [--check]".to_string())),
            _ => None,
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
