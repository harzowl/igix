//! Integration tests for the IGIX executable settings and CLI behavior.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

/// Controlled temporary directory removed when the test ends.
struct TempDir {
    /// Directory path owned by this guard.
    path: PathBuf,
}

impl TempDir {
    /// Creates a unique temporary directory for one test.
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("igix-app-{label}-{}-{stamp}", std::process::id()));

        std::fs::create_dir_all(&path).expect("create test directory");

        Self { path }
    }

    /// Writes one file below the temporary directory and returns its path.
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path.join(name);

        std::fs::write(&path, text).expect("write test file");

        path
    }

    /// Returns the directory path as a string.
    fn as_str(&self) -> &str {
        self.path.to_str().expect("utf-8 test path")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if self.path.exists()
            && let Err(error) = std::fs::remove_dir_all(&self.path)
        {
            eprintln!("failed to remove test directory: {error}");
        }
    }
}

/// Runs the IGIX binary with isolated environment variables.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_igix"))
        .args(args)
        .env_remove("IGIX_GAME_DIR")
        .env_remove("IGIX_MISSION")
        .env_remove("IGIX_CONFIG")
        .output()
        .expect("run igix")
}

/// Converts a path to a UTF-8 string for command arguments.
fn path_string(path: &Path) -> String {
    path.to_str().expect("utf-8 path").to_string()
}

/// Runs the binary with a generated config file and asserts a usage error.
fn assert_usage_error(label: &str, config_template: &str, extra_args: &[&str], expected: &str) {
    let directory = TempDir::new(label);
    let config_text = config_template.replace("{game_dir}", directory.as_str());
    let config_path = directory.write("igix.toml", &config_text);
    let config = path_string(&config_path);
    let mut args = vec!["--config".to_string(), config];

    args.extend(extra_args.iter().map(|argument| (*argument).to_string()));

    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = run(&borrowed);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr.contains(expected), "{stderr}");
}

#[test]
fn version_reports_package_version() {
    let output = run(&["--version"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("igix {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn help_lists_launch_options_and_exits_zero() {
    let output = run(&["--help"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout.contains("--game-dir"), "{stdout}");
    assert!(stdout.contains("--mission"), "{stdout}");
    assert!(stdout.contains("--config"), "{stdout}");
    assert!(output.stderr.is_empty());
}

#[test]
fn missing_game_dir_is_a_usage_error() {
    assert_usage_error("missing-game", "", &[], "paths.game_dir");
}

#[test]
fn unknown_setting_is_a_usage_error_with_hint() {
    assert_usage_error(
        "unknown-setting",
        "",
        &["--game-dir", "/game", "--set", "paths.game_dr=/wrong"],
        "did you mean 'paths.game_dir'",
    );
}

#[test]
fn dedicated_flag_and_set_conflict_is_a_usage_error() {
    assert_usage_error(
        "conflict",
        "",
        &[
            "--game-dir",
            "/cli-game",
            "--set",
            "paths.game_dir=/set-game",
        ],
        "duplicates --game-dir",
    );
}

#[test]
fn invalid_mission_path_is_a_usage_error() {
    assert_usage_error(
        "mission-path",
        "[paths]\ngame_dir = \"{game_dir}\"\n",
        &["--mission", "../level1"],
        "invalid mission path",
    );
}

#[test]
fn invalid_control_value_is_a_usage_error() {
    assert_usage_error(
        "controls",
        "[paths]\ngame_dir = \"{game_dir}\"\n\n[controls]\nmove_speed = 0.0\n",
        &[],
        "controls.move_speed",
    );
}

#[test]
fn valid_settings_exit_successfully() {
    let directory = TempDir::new("valid");
    let config_path = directory.write(
        "igix.toml",
        &format!("[paths]\ngame_dir = \"{}\"\n", directory.as_str()),
    );
    let config = path_string(&config_path);
    let output = run(&["--config", &config]);

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}
