//! Integration tests for the IGIX executable settings and CLI behavior.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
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

    /// Writes bytes below a relative path and creates missing parent folders.
    fn write_relative(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path.join(relative);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent directory");
        }

        std::fs::write(&path, bytes).expect("write test file");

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

/// Counter that keeps per-invocation data directories unique across tests.
static NEXT_DATA_HOME: AtomicU64 = AtomicU64::new(0);

/// Runs the IGIX binary with isolated environment variables and data directory.
fn run(args: &[&str]) -> Output {
    let data_home = std::env::temp_dir().join(format!(
        "igix-app-data-{}-{}",
        std::process::id(),
        NEXT_DATA_HOME.fetch_add(1, Ordering::Relaxed)
    ));

    std::fs::create_dir_all(&data_home).expect("create isolated data directory");

    let output = Command::new(env!("CARGO_BIN_EXE_igix"))
        .args(args)
        .env("HOME", &data_home)
        .env("XDG_DATA_HOME", &data_home)
        .env_remove("IGIX_GAME_DIR")
        .env_remove("IGIX_MISSION")
        .env_remove("IGIX_CONFIG")
        .env_remove("IGIX_TRACE")
        .env_remove("IGIX_TRACE_OUT")
        .output()
        .expect("run igix");

    let _ = std::fs::remove_dir_all(&data_home);

    output
}

/// Converts a path to a UTF-8 string for command arguments.
fn path_string(path: &Path) -> String {
    path.to_str().expect("utf-8 path").to_string()
}

/// Runs the binary with a temporary config pointing at `directory`.
fn run_with_game_dir(directory: &TempDir) -> Output {
    let config_path = directory.write(
        "igix.toml",
        &format!("[paths]\ngame_dir = \"{}\"\n", directory.as_str()),
    );
    let config = path_string(&config_path);

    run(&["--config", &config])
}

/// Asserts a process exit code and diagnostic substring without stdout noise.
fn assert_error_output(output: &Output, code: i32, expected: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(code));
    assert!(output.stdout.is_empty());
    assert!(stderr.contains(expected), "{stderr}");
}

/// Asserts a structured runtime failure exits one without stdout output.
fn assert_runtime_failure(output: &Output, expected: &str) {
    assert_error_output(output, 1, expected);
}

/// Asserts a command-line usage error exits two with a settings diagnostic.
fn assert_cli_usage(args: &[&str], expected: &str) {
    let output = run(args);

    assert_error_output(&output, 2, expected);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("error: settings:"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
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

    assert_error_output(&output, 2, expected);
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
    assert!(stdout.contains("--trace"), "{stdout}");
    assert!(output.stderr.is_empty());
}

#[test]
fn missing_game_dir_is_a_usage_error() {
    assert_usage_error("missing-game", "", &[], "paths.game_dir");
}

#[test]
fn unknown_flag_is_a_usage_error() {
    assert_cli_usage(&["--unknown-flag"], "unexpected argument '--unknown-flag'");
}

#[test]
fn missing_explicit_config_is_a_usage_error() {
    let directory = TempDir::new("missing-config");
    let missing = path_string(&directory.path.join("missing.toml"));

    assert_cli_usage(
        &["--config", &missing, "--game-dir", "/game"],
        "cannot read",
    );
}

#[test]
fn invalid_toml_config_is_a_usage_error() {
    assert_usage_error(
        "bad-toml",
        "[paths\ngame_dir = \"{game_dir}\"\n",
        &[],
        "cannot parse",
    );
}

#[test]
fn unknown_config_key_is_a_usage_error() {
    assert_usage_error(
        "unknown-key",
        "[paths]\ngame_dir = \"{game_dir}\"\nunknown_key = 1\n",
        &[],
        "unknown_key",
    );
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
    let paths = [
        "/location0/level1",
        "../level1",
        "location0/../level1",
        "location0\\level1",
    ];

    for (index, mission) in paths.iter().enumerate() {
        let label = format!("mission-path-{index}");

        assert_usage_error(
            &label,
            "[paths]\ngame_dir = \"{game_dir}\"\n",
            &["--mission", mission],
            "invalid mission path",
        );
    }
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
fn data_root_without_missions_fails_before_window_with_exit_one() {
    let directory = TempDir::new("no-missions");
    let output = run_with_game_dir(&directory);

    assert_runtime_failure(&output, "error: assets: missions:");
}

#[test]
fn missing_game_dir_fails_at_asset_stage_with_exit_one() {
    let directory = TempDir::new("missing-root");
    let missing = path_string(&directory.path.join("missing"));
    let config_path = directory.write("igix.toml", &format!("[paths]\ngame_dir = \"{missing}\"\n"));
    let config = path_string(&config_path);
    let output = run(&["--config", &config]);

    assert_runtime_failure(&output, "error: assets: data-root:");
}

#[test]
fn file_game_dir_fails_at_asset_stage_with_exit_one() {
    let directory = TempDir::new("file-root");
    let file = directory.write("not-a-directory", "x");
    let config_path = directory.write(
        "igix.toml",
        &format!("[paths]\ngame_dir = \"{}\"\n", path_string(&file)),
    );
    let config = path_string(&config_path);
    let output = run(&["--config", &config]);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_runtime_failure(&output, "error: assets: data-root:");
    assert!(stderr.contains("not a directory"), "{stderr}");
}

#[test]
fn missing_mission_script_reports_logical_path_and_exit_one() {
    let directory = TempDir::new("missing-script");

    std::fs::create_dir_all(directory.path.join("missions")).expect("missions directory");

    let output = run_with_game_dir(&directory);

    assert_runtime_failure(
        &output,
        "error: assets: missions/location0/level1/mission.qvm:",
    );
}

#[test]
fn malformed_mission_script_reports_format_stage_and_exit_one() {
    let directory = TempDir::new("bad-script");
    directory.write_relative("missions/location0/level1/mission.qvm", b"not a qvm");

    let output = run_with_game_dir(&directory);

    assert_runtime_failure(
        &output,
        "error: format: missions/location0/level1/mission.qvm:",
    );
}
