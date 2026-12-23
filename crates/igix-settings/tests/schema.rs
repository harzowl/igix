//! Generated settings schema tests.

use std::path::PathBuf;

use igix_settings::{ConfigError, Settings, UiValue, clap};
use serial_test::serial;

const CONFIG: &str = r#"
[paths]
game_dir = "/file-game"

[viewer]
mission = "file/location"

[controls]
move_speed = 5.0
"#;

fn config(text: &str) -> (tempfile::TempDir, String) {
    let directory = tempfile::tempdir().expect("config home");
    let path = directory.path().join("igix.toml");

    std::fs::write(&path, text).expect("write config");

    (directory, path.to_str().expect("config path").to_string())
}

fn load(args: &[&str]) -> Result<Settings, ConfigError> {
    Settings::try_load_from(args.iter().map(std::ffi::OsString::from))
}

fn without_env<T>(body: impl FnOnce() -> T) -> T {
    temp_env::with_vars(
        [
            ("IGIX_GAME_DIR", None::<&str>),
            ("IGIX_MISSION", None::<&str>),
            ("IGIX_CONFIG", None::<&str>),
            ("IGIX_TRACE", None::<&str>),
            ("IGIX_TRACE_OUT", None::<&str>),
        ],
        body,
    )
}

#[test]
#[serial]
fn schema_contains_required_launch_fields_and_defaults() {
    let markdown = Settings::markdown();

    assert!(markdown.contains("--game-dir"), "{markdown}");
    assert!(markdown.contains("IGIX_GAME_DIR"), "{markdown}");
    assert!(markdown.contains("--mission"), "{markdown}");
    assert!(markdown.contains("IGIX_MISSION"), "{markdown}");
    assert!(markdown.contains("location0/level1"), "{markdown}");
    assert!(markdown.contains("controls.move_speed"), "{markdown}");
    assert!(markdown.contains("inputs.move_forward"), "{markdown}");
    assert!(
        markdown.contains("inputs.weapon_categories.slot_1"),
        "{markdown}"
    );
    assert!(markdown.contains("display.width"), "{markdown}");
    assert!(!markdown.contains('|'), "{markdown}");

    let paths = Settings::SECTIONS
        .iter()
        .find(|section| section.key == "paths")
        .expect("paths section");
    let game_dir = paths
        .fields
        .iter()
        .find(|field| field.binding.key == "game_dir")
        .expect("game_dir field");

    assert!(game_dir.behavior.required);
    assert_eq!(game_dir.binding.env, Some("GAME_DIR"));
    assert_eq!(game_dir.binding.long, Some("game-dir"));
    assert_eq!(game_dir.documentation.default, None);

    let controls = Settings::SECTIONS
        .iter()
        .find(|section| section.key == "controls")
        .expect("controls section");
    let move_speed = controls
        .fields
        .iter()
        .find(|field| field.binding.key == "move_speed")
        .expect("move_speed field");

    assert_eq!(move_speed.documentation.default, Some("10"));
}

#[test]
#[serial]
fn schema_exposes_input_defaults() {
    let inputs = Settings::SECTIONS
        .iter()
        .find(|section| section.key == "inputs")
        .expect("inputs section");
    let move_forward = inputs
        .fields
        .iter()
        .find(|field| field.binding.key == "move_forward")
        .expect("move_forward field");

    assert_eq!(move_forward.documentation.default, Some("W"));

    let categories = inputs
        .children
        .iter()
        .find(|section| section.key == "weapon_categories")
        .expect("weapon_categories section");
    let slot_1 = categories
        .fields
        .iter()
        .find(|field| field.binding.key == "slot_1")
        .expect("slot_1 field");

    assert_eq!(slot_1.documentation.default, Some("1"));
}

#[test]
#[serial]
fn metadata_accessors_update_read_and_reset_fields() {
    let mut settings = Settings::default();

    assert_eq!(
        settings.in_ui_value("hud", "visible"),
        Some(UiValue::Bool { value: false })
    );
    assert!(settings.set_in_ui_value("hud", "visible", UiValue::Bool { value: true }));
    assert_eq!(
        settings.in_ui_value("hud", "visible"),
        Some(UiValue::Bool { value: true })
    );
    assert!(settings.reset_in_ui_value("hud", "visible"));
    assert_eq!(
        settings.in_ui_value("hud", "visible"),
        Some(UiValue::Bool { value: false })
    );

    assert!(settings.set_in_ui_value("controls", "move_speed", UiValue::Number { value: 42.0 }));
    assert_eq!(
        settings.in_ui_value("controls", "move_speed"),
        Some(UiValue::Number { value: 42.0 })
    );
    assert!(settings.reset_in_ui_value("controls", "move_speed"));
    assert_eq!(settings.controls.move_speed, 10.0);
}

/// Asserts CLI flag defaults apply over an empty config file.
fn assert_default_settings() {
    let (_defaults_dir, defaults_path) = config("");
    let defaults = load(&[
        "igix",
        "--config",
        &defaults_path,
        "--game-dir",
        "/default-game",
    ])
    .expect("default values");

    assert_eq!(defaults.paths.game_dir, PathBuf::from("/default-game"));
    assert_eq!(defaults.viewer.mission, "location0/level1");
    assert_eq!(defaults.controls.move_speed, 10.0);
    assert_eq!(defaults.inputs.move_forward.to_string(), "W");
    assert_eq!(defaults.inputs.crouch.to_string(), "LeftCtrl, C");
    assert_eq!(defaults.actions.alternate_fire.to_string(), "MouseRight");
    assert_eq!(defaults.actions.peek.to_string(), "LeftAlt");
    assert_eq!(defaults.actions.binoculars.to_string(), "B");
    assert_eq!(defaults.actions.zoom_in.to_string(), "WheelUp");
    assert_eq!(defaults.actions.zoom_out.to_string(), "WheelDown");
    assert_eq!(defaults.inputs.weapon_categories.slot_1.to_string(), "1");
    assert_eq!(defaults.inputs.weapon_categories.slot_9.to_string(), "9");
}

/// Asserts config-file values override built-in defaults.
fn assert_file_settings(path: &str) {
    let file = load(&["igix", "--config", path]).expect("file settings");

    assert_eq!(file.paths.game_dir, PathBuf::from("/file-game"));
    assert_eq!(file.viewer.mission, "file/location");
    assert_eq!(file.controls.move_speed, 5.0);
}

/// Asserts environment variables and CLI flags override config-file values.
fn assert_env_and_flag_settings(path: &str) {
    let env = load(&["igix", "--config", path]).expect("environment settings");

    assert_eq!(env.paths.game_dir, PathBuf::from("/env-game"));
    assert_eq!(env.viewer.mission, "env/location");

    let set = load(&[
        "igix",
        "--config",
        path,
        "--game-dir",
        "/cli-game",
        "--set",
        "viewer.mission=set/location",
    ])
    .expect("flag and set settings");

    assert_eq!(set.paths.game_dir, PathBuf::from("/cli-game"));
    assert_eq!(set.viewer.mission, "set/location");
    assert_eq!(set.controls.move_speed, 5.0);
}

#[test]
#[serial]
fn precedence_follows_flag_set_env_file_default() {
    without_env(|| {
        assert_default_settings();

        let (_dir, path) = config(CONFIG);

        assert_file_settings(&path);

        temp_env::with_vars(
            [
                ("IGIX_GAME_DIR", Some("/env-game")),
                ("IGIX_MISSION", Some("env/location")),
            ],
            || {
                assert_env_and_flag_settings(&path);
            },
        );
    });
}

#[test]
#[serial]
fn input_bindings_read_file_and_set_values() {
    without_env(|| {
        let (_dir, path) = config(
            r#"
[paths]
game_dir = "/game"

[inputs]
move_forward = "Up"
crouch = ["LeftCtrl", "C"]
fire = "MouseRight"

[inputs.weapon_categories]
slot_1 = ["q"]
slot_5 = "none"
"#,
        );
        let file = load(&["igix", "--config", &path]).expect("input file settings");

        assert_eq!(file.inputs.move_forward.to_string(), "Up");
        assert_eq!(file.inputs.move_backward.to_string(), "S");
        assert_eq!(file.inputs.crouch.tokens(), ["LeftCtrl", "C"]);
        assert_eq!(file.inputs.fire.to_string(), "MouseRight");
        assert_eq!(file.inputs.weapon_categories.slot_1.to_string(), "q");
        assert_eq!(file.inputs.weapon_categories.slot_2.to_string(), "2");
        assert_eq!(file.inputs.weapon_categories.slot_5.to_string(), "none");

        let set = load(&[
            "igix",
            "--config",
            &path,
            "--set",
            "inputs.jump=Enter",
            "--set",
            "inputs.crouch=LeftCtrl,C",
            "--set",
            "inputs.weapon_categories.slot_3=Q",
        ])
        .expect("input set setting");

        assert_eq!(set.inputs.jump.to_string(), "Enter");
        assert_eq!(set.inputs.move_forward.to_string(), "Up");
        assert_eq!(set.inputs.crouch.tokens(), ["LeftCtrl", "C"]);
        assert_eq!(set.inputs.weapon_categories.slot_3.to_string(), "Q");
    });
}

#[test]
#[serial]
fn input_binding_lists_reject_non_string_entries() {
    without_env(|| {
        let (_dir, path) = config(
            r#"
[paths]
game_dir = "/game"

[inputs]
crouch = ["LeftCtrl", 2]
"#,
        );
        let error = load(&["igix", "--config", &path]).expect_err("non-string binding");

        assert!(error.to_string().contains("cannot parse"), "{error}");
    });
}

#[test]
#[serial]
fn dedicated_option_and_set_conflict() {
    without_env(|| {
        let (_dir, path) = config("");
        let error = load(&[
            "igix",
            "--config",
            &path,
            "--game-dir",
            "/cli-game",
            "--set",
            "paths.game_dir=/set-game",
        ])
        .expect_err("duplicate sources");

        assert!(
            error.to_string().contains("duplicates --game-dir"),
            "{error}"
        );
    });
}

#[test]
#[serial]
fn missing_required_setting_names_dotted_path() {
    without_env(|| {
        let (_dir, path) = config("");
        let error = load(&["igix", "--config", &path]).expect_err("missing required setting");

        assert!(error.to_string().contains("paths.game_dir"), "{error}");
    });
}

#[test]
#[serial]
fn unknown_setting_suggests_closest_path() {
    without_env(|| {
        let (_dir, path) = config("");
        let error = load(&[
            "igix",
            "--config",
            &path,
            "--game-dir",
            "/game",
            "--set",
            "paths.game_dr=/wrong",
        ])
        .expect_err("unknown setting");

        assert!(
            error.to_string().contains("did you mean 'paths.game_dir'"),
            "{error}"
        );
    });
}

#[test]
#[serial]
fn unknown_file_key_is_rejected() {
    without_env(|| {
        let (_dir, path) = config(
            r#"
[paths]
game_dir = "/game"
nope = 1
"#,
        );
        let error = load(&["igix", "--config", &path]).expect_err("unknown key");

        assert!(error.to_string().contains("nope"), "{error}");
    });
}

#[test]
#[serial]
fn validation_rejects_invalid_viewer_values() {
    without_env(|| {
        let (_dir, path) = config(
            r#"
[paths]
game_dir = "/game"

[controls]
move_speed = 0.0
"#,
        );
        let settings = load(&["igix", "--config", &path]).expect("schema defaults");
        let error = settings
            .validate_viewer_values()
            .expect_err("invalid speed");

        assert_eq!(error.field(), "controls.move_speed");

        let (_display_dir, display_path) = config(
            r#"
[paths]
game_dir = "/game"

[display]
width = 0
"#,
        );
        let display = load(&["igix", "--config", &display_path]).expect("schema defaults");
        let error = display.validate_viewer_values().expect_err("invalid width");

        assert_eq!(error.field(), "display.width");
    });
}

#[test]
#[serial]
fn invalid_toml_is_rejected() {
    without_env(|| {
        let (_dir, path) = config("[paths\ngame_dir = \"/game\"\n");
        let error = load(&["igix", "--config", &path]).expect_err("invalid TOML");

        assert!(error.to_string().contains("cannot parse"), "{error}");
    });
}

#[test]
#[serial]
fn missing_default_config_file_is_ignored() {
    without_env(|| {
        let directory = tempfile::tempdir().expect("config home");
        let home = directory.path().to_str().expect("utf-8 home").to_string();
        let empty = directory.path().join("empty");

        std::fs::create_dir_all(&empty).expect("create empty config home");

        let empty = empty.to_str().expect("utf-8 empty config");

        temp_env::with_vars(
            [
                ("XDG_CONFIG_HOME", Some(empty)),
                ("APPDATA", Some(home.as_str())),
                ("HOME", Some(home.as_str())),
            ],
            || {
                let settings = load(&["igix", "--game-dir", "/game"])
                    .expect("missing default config is ignored");

                assert_eq!(settings.paths.game_dir, PathBuf::from("/game"));
                assert_eq!(settings.viewer.mission, "location0/level1");
            },
        );
    });
}

#[test]
#[serial]
fn help_mentions_generated_options() {
    let help = Settings::command()
        .color(clap::ColorChoice::Never)
        .render_help()
        .to_string();

    assert!(help.contains("--game-dir"), "{help}");
    assert!(help.contains("--mission"), "{help}");
    assert!(help.contains("--config"), "{help}");
    assert!(help.contains("--set"), "{help}");
}

#[test]
#[serial]
fn mute_audio_cli_flag_is_parsed_by_generated_settings() {
    let defaults = load(&["igix", "--game-dir", "/game"]).expect("default settings");

    assert!(!defaults.audio.mute_audio);

    let muted = load(&["igix", "--game-dir", "/game", "--mute-audio"]).expect("muted settings");

    assert!(muted.audio.mute_audio);
}

#[test]
#[serial]
fn trace_options_parse_bare_flag_and_output_path() {
    let defaults = load(&["igix", "--game-dir", "/game"]).expect("default settings");

    assert_eq!(defaults.diagnostics.trace, igix_settings::TraceTargets::Off);

    let traced = load(&["igix", "--game-dir", "/game", "--trace"]).expect("bare trace flag");

    assert_eq!(traced.diagnostics.trace, igix_settings::TraceTargets::All);

    let trace_path = "trace-output.json";
    let cpu = load(&[
        "igix",
        "--game-dir",
        "/game",
        "--trace",
        "cpu",
        "--trace-out",
        trace_path,
    ])
    .expect("cpu trace options");

    assert_eq!(cpu.diagnostics.trace, igix_settings::TraceTargets::Cpu);
    assert_eq!(
        cpu.diagnostics.trace_out.as_deref(),
        Some(std::path::Path::new(trace_path))
    );
}

#[test]
fn trace_target_groups_filter_spans_and_frames() {
    use igix_settings::TraceTargets;

    assert!(!TraceTargets::Off.enabled());
    assert!(!TraceTargets::Off.records_frame());
    assert!(TraceTargets::All.records_span("igix_render::dynamic"));
    assert!(TraceTargets::All.records_span("igix_gameplay::host"));
    assert!(TraceTargets::Cpu.records_span("igix_gameplay::host"));
    assert!(!TraceTargets::Cpu.records_span("igix_render::dynamic"));
    assert!(TraceTargets::Gpu.records_span("igix_render::dynamic"));
    assert!(!TraceTargets::Gpu.records_span("igix_gameplay::host"));
    assert!(!TraceTargets::Frame.records_span("igix_gameplay::host"));
    assert!(TraceTargets::Frame.records_frame());
}
