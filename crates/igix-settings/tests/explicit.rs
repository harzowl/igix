//! Explicit settings source and profile-seeded value validation tests.

use std::ffi::OsString;
use std::path::PathBuf;

use igix_settings::{ExplicitSettings, Settings};
use keel_tools::config::Loaded;
use serial_test::serial;

fn load(args: &[&str]) -> Loaded<Settings> {
    Settings::builder()
        .args(args.iter().map(OsString::from))
        .write_default_config(false)
        .load()
        .expect("load settings")
}

fn temp_config(text: &str) -> (tempfile::TempDir, String) {
    let folder = tempfile::tempdir().expect("settings fixture");
    let file = folder.path().join("igix.toml");

    std::fs::write(&file, text).expect("settings fixture write");

    (folder, file.to_str().expect("fixture path").to_owned())
}

fn empty_config() -> (tempfile::TempDir, String) {
    temp_config("")
}

#[test]
fn compiled_defaults_are_not_explicit_overrides() {
    let (_dir, path) = empty_config();
    let loaded = load(&["igix", "--config", &path, "--game-dir", "/game"]);
    let explicit = ExplicitSettings::from_audit(&loaded.audit);

    assert!(explicit.contains("paths.game_dir"));
    assert!(!explicit.contains("display.width"));
    assert!(!explicit.contains("display.gamma"));
    assert!(!explicit.contains("controls.mouse_invert"));
    assert!(!explicit.contains("audio.music_volume"));
}

#[test]
fn command_line_and_edited_file_values_are_explicit() {
    let (_empty_dir, empty_path) = empty_config();
    let loaded = load(&[
        "igix",
        "--config",
        &empty_path,
        "--game-dir",
        "/game",
        "--set",
        "display.width=1920",
    ]);
    let explicit = ExplicitSettings::from_audit(&loaded.audit);

    assert!(explicit.contains("display.width"));
    assert!(!explicit.contains("display.height"));

    let (_edited_dir, edited_path) = temp_config("[controls]\nmouse_invert = true\n");
    let loaded = load(&["igix", "--config", &edited_path, "--game-dir", "/game"]);
    let explicit = ExplicitSettings::from_audit(&loaded.audit);

    assert!(explicit.contains("controls.mouse_invert"));
    assert!(!explicit.contains("display.width"));
}

/// Runs one test with isolated platform config directories.
fn with_isolated_home(body: impl FnOnce()) {
    let home = tempfile::tempdir().expect("home");
    let home_text = home.path().to_str().expect("home path").to_owned();

    temp_env::with_vars(
        [
            ("XDG_CONFIG_HOME", Some(home_text.as_str())),
            ("APPDATA", Some(home_text.as_str())),
            ("HOME", Some(home_text.as_str())),
        ],
        body,
    );
}

#[test]
#[serial]
fn untouched_generated_default_file_is_not_explicit() {
    with_isolated_home(|| {
        let first = Settings::builder()
            .args(["igix", "--game-dir", "/game"])
            .load()
            .expect("create default file");
        let generated =
            std::fs::read_to_string(keel_tools::config::default_config_path("igix", "igix.toml"))
                .expect("generated config");

        assert!(generated.contains("width = 1280"));
        assert!(generated.contains("move_forward = \"W\""));
        assert!(!generated.contains("game_dir = \"/game\""));
        assert!(generated.contains("crouch = [\"LeftCtrl\", \"C\"]"));
        assert!(generated.contains("[inputs.weapon_categories]"));
        assert!(ExplicitSettings::from_audit(&first.audit).contains("paths.game_dir"));

        let second = Settings::builder()
            .args(["igix", "--game-dir", "/game"])
            .load()
            .expect("read default file");
        let explicit = ExplicitSettings::from_audit(&second.audit);

        assert!(!explicit.contains("display.width"));
        assert!(!explicit.contains("controls.mouse_invert"));
        assert!(explicit.contains("paths.game_dir"));

        let path = keel_tools::config::default_config_path("igix", "igix.toml");

        assert_edited_generated_config_explicitness(&generated, &path);
    });
}

#[test]
#[serial]
fn existing_default_config_keeps_values_and_fills_missing_settings() {
    let existing =
        "# Keep this comment.\n[paths]\ngame_dir = \"/existing\"\n\n[display]\nwidth = 800\n";

    with_isolated_home(|| {
        let path = keel_tools::config::default_config_path("igix", "igix.toml");

        std::fs::create_dir_all(path.parent().expect("config parent")).expect("config directory");
        std::fs::write(&path, existing).expect("existing config");

        let loaded = Settings::builder()
            .args(["igix", "--game-dir", "/cli", "--set", "display.height=900"])
            .load()
            .expect("load partial default config");

        assert_eq!(loaded.values.settings.paths.game_dir, PathBuf::from("/cli"));
        assert_eq!(loaded.values.settings.display.height, 900);

        let text = std::fs::read_to_string(&path).expect("filled config");

        assert!(text.starts_with(existing), "{text}");
        assert!(text.contains("game_dir = \"/existing\""), "{text}");
        assert!(!text.contains("/cli"), "{text}");
        assert!(text.contains("width = 800"), "{text}");
        assert!(text.contains("height = 720"), "{text}");
        assert!(!text.contains("height = 900"), "{text}");
        assert!(text.contains("[inputs]"), "{text}");
        assert!(text.contains("crouch = [\"LeftCtrl\", \"C\"]"), "{text}");

        let reloaded = Settings::builder()
            .args(["igix"])
            .load()
            .expect("reload filled default config");

        assert_eq!(
            reloaded.values.settings.paths.game_dir,
            PathBuf::from("/existing")
        );
        assert_eq!(reloaded.values.settings.display.width, 800);
        assert_eq!(reloaded.values.settings.display.height, 720);
    });
}

/// Asserts editing one generated config value makes only that key explicit.
fn assert_edited_generated_config_explicitness(generated: &str, path: &std::path::Path) {
    let edited = generated.replace("width = 1280", "width = 1920");

    assert_ne!(edited, generated);
    std::fs::write(path, edited).expect("edit generated config");

    let loaded = Settings::builder()
        .args(["igix", "--game-dir", "/game"])
        .load()
        .expect("read edited config");
    let explicit = ExplicitSettings::from_audit(&loaded.audit);

    assert!(explicit.contains("display.width"));
    assert!(!explicit.contains("display.height"));
    assert!(!explicit.contains("controls.mouse_invert"));
}

#[test]
fn validation_rejects_gamma_and_audio_volumes() {
    let gamma = Settings {
        display: igix_settings::Display {
            gamma: 0.0,
            ..Settings::default().display
        },
        ..Settings::default()
    };

    assert_eq!(
        gamma.validate_viewer_values().expect_err("gamma").field(),
        "display.gamma"
    );

    let music = Settings {
        audio: igix_settings::Audio {
            music_volume: 1.5,
            ..Settings::default().audio
        },
        ..Settings::default()
    };

    assert_eq!(
        music
            .validate_viewer_values()
            .expect_err("music volume")
            .field(),
        "audio.music_volume"
    );

    let fx = Settings {
        audio: igix_settings::Audio {
            fx_volume: f32::NAN,
            ..Settings::default().audio
        },
        ..Settings::default()
    };

    assert_eq!(
        fx.validate_viewer_values().expect_err("fx").field(),
        "audio.fx_volume"
    );
}
