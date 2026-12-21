//! Active player-profile selection, locale loading and session option tests.

use crate::GameplaySession;
use crate::player_profile::{ActivePlayerProfile, GameplayAudioSettings};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, build_script, float, int, symbol, text, write_root,
};
use crate::tests::loader::{root_files, session_from_fixture_root};
use crate::tests::script_helpers::call;

/// Builds one synthetic configuration script with authored profile options.
fn config_calls(
    name: &str,
    language: &str,
    active_mission: i32,
    mouse_invert: i32,
    blood: &str,
    password: &str,
) -> Vec<ScriptCall> {
    vec![
        call("GOStart", vec![int(0)]),
        call("GOContentControlPW", vec![text(password)]),
        call("GOPlayer", vec![text(name)]),
        call("GOActiveMission", vec![int(active_mission)]),
        call("GOInMouInv", vec![int(mouse_invert)]),
        call("GOInMouSens", vec![float(0.5)]),
        call("GOGfxDisp", vec![int(1024), int(768), int(32)]),
        call("GOGfxGamma", vec![float(1.25)]),
        call("GOGameLang", vec![symbol(language)]),
        call("GOGameDiff", vec![symbol("GD_3")]),
        call("GOIsBlood", vec![symbol(blood)]),
        call("GOSoundSpeech", vec![int(0), float(0.25)]),
        call("GOSoundMusic", vec![int(0), float(0.5)]),
        call("GOSoundFX", vec![int(1), float(0.75)]),
        call(
            "GOInRemap",
            vec![
                symbol("MoveLeft"),
                symbol("INPUTPORT_DEVICE_KEYBOARD"),
                symbol("KEY_Q"),
            ],
        ),
    ]
}

/// Builds one mission manifest callback with a custom id and level path.
fn mission_manifest(id: i32, location: &str, level: &str) -> ScriptCall {
    let level_path = format!("missions/{location}/{level}");
    let args: Vec<FixtureArg> = vec![
        int(id),
        text("Mission"),
        text("Description"),
        text(""),
        int(-1),
        text(&level_path),
        text("missions/location0/common"),
        text(&level_path),
        text(location),
        text(level),
        text("mission.spr"),
    ];

    call("DefineMission", args)
}

#[test]
fn locale_profile_overrides_root_while_root_password_remains() {
    let files = vec![
        (
            "config.qvm",
            build_script(&config_calls("Root", "FRENCH", 7, 1, "FALSE", "secret")),
        ),
        (
            "language/french/config.qvm",
            build_script(&config_calls("Locale", "FRENCH", 3, 0, "TRUE", "local")),
        ),
    ];
    let (_temp, root) = write_root(&files);
    let active = ActivePlayerProfile::load(&root).expect("active profile");

    assert_eq!(
        active.source_path.as_deref(),
        Some("language/french/config.qvm")
    );
    assert_eq!(active.name(), "Locale");
    assert_eq!(active.profile.player_core.active_mission, 3);
    assert_eq!(active.profile.player_mouse.mouse_invert, 0);
    assert!((active.profile.player_mouse.mouse_sensitivity - 0.5).abs() < 1.0e-6);
    assert_eq!(active.profile.player_display.display_width, 1024);
    assert_eq!(active.profile.player_display.display_height, 768);
    assert!((active.profile.player_core.gamma - 1.25).abs() < 1.0e-6);
    assert_eq!(active.content_control_password, "secret");
    assert!(active.content_control_locked());
    assert!(active.profile.player_core.blood_enabled);
    assert!(!active.country_usa());
    assert_eq!(active.profile.player_core.remaps[0].action, "MoveLeft");
    assert_eq!(active.profile.player_core.remaps[0].key, "KEY_Q");

    let audio = active.audio_settings();

    assert!(!audio.speech_enabled);
    assert!((audio.speech_volume - 0.25).abs() < 1.0e-6);
    assert!(!audio.music_enabled);
    assert!((audio.music_volume - 0.5).abs() < 1.0e-6);
    assert!(audio.fx_enabled);
    assert!((audio.fx_volume - 0.75).abs() < 1.0e-6);
}

#[test]
fn missing_locale_script_falls_back_to_root_profile() {
    let files = vec![(
        "config.qvm",
        build_script(&config_calls("Root", "GERMAN", 1, 1, "TRUE", "")),
    )];
    let (_temp, root) = write_root(&files);
    let active = ActivePlayerProfile::load(&root).expect("root profile");

    assert_eq!(active.source_path.as_deref(), Some("config.qvm"));
    assert_eq!(active.name(), "Root");
    assert!(!active.country_usa());
    assert!(!active.content_control_locked());

    let (_empty_temp, empty_root) = write_root(&[]);
    let defaults = ActivePlayerProfile::load(&empty_root).expect("default profile");

    assert_eq!(defaults.source_path, None);
    assert!(defaults.country_usa());
    assert_eq!(defaults.name(), "");
}

#[test]
fn active_mission_resolves_configured_mission_path() {
    let files = vec![
        (
            "config.qvm",
            build_script(&config_calls("Joe", "ENGLISH", 7, 0, "TRUE", "")),
        ),
        (
            "missions/location0/level7/mission.qvm",
            build_script(&[mission_manifest(7, "location0", "level7")]),
        ),
    ];
    let (_temp, root) = write_root(&files);
    let active = ActivePlayerProfile::load(&root).expect("profile");

    assert_eq!(
        active.startup_mission_path(&root).expect("mission lookup"),
        Some("location0/level7".to_owned())
    );
}

/// Asserts the initial profile name, locale, audio and content-control state.
fn assert_initial_session_profile(session: &mut GameplaySession) {
    assert_eq!(session.profile_name(), "Joe");
    assert!(session.country_usa());
    assert!(!session.music_enabled());
    assert_eq!(session.music_volume(), 0.5);
    assert_eq!(session.sfx_volume(), 0.75);
    assert!(!session.speech_enabled());
    assert_eq!(session.speech_volume(), 0.25);
    assert!(!session.blood_enabled());
    assert!(session.content_control_locked());
    assert!(!session.unlock_content_control("wrong"));
    assert!(!session.blood_enabled());
    assert!(session.unlock_content_control("secret"));
    assert!(!session.content_control_locked());
    assert!(session.blood_enabled());
}

/// Asserts audio options reapplied to the current flow state.
fn assert_updated_session_audio(session: &GameplaySession) {
    assert!(session.music_enabled());
    assert!((session.music_volume() - 0.2).abs() < 1.0e-6);
    assert_eq!(session.sfx_volume(), 0.0);
    assert!(session.speech_enabled());
    assert_eq!(session.speech_volume(), 0.5);
    assert!(!session.fx_enabled());
    assert_eq!(session.fx_volume(), 0.8);
}

#[test]
fn gameplay_session_applies_profile_options_and_reapplies_them_on_retry() {
    let mut files = root_files();

    files.push((
        "config.qvm",
        build_script(&config_calls("Joe", "ENGLISH", 1, 0, "TRUE", "secret")),
    ));

    let (_temp, root) = write_root(&files);
    let mut session = session_from_fixture_root(&root);

    assert_initial_session_profile(&mut session);

    session
        .set_audio_settings(GameplayAudioSettings {
            speech_enabled: true,
            speech_volume: 0.5,
            music_enabled: true,
            music_volume: 0.2,
            fx_enabled: false,
            fx_volume: 0.8,
        })
        .expect("audio settings");

    assert_updated_session_audio(&session);
    session.retry();

    assert!(session.country_usa());
    assert_updated_session_audio(&session);
}
