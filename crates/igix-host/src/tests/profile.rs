//! Profile remap, input mapping and viewer-setting precedence tests.

use std::fs;

use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MouseButton};
use igix_assets::DataRoot;
use igix_gameplay::ActivePlayerProfile;
use igix_gameplay::definitions::ProfileInputRemap;
use igix_settings::{ExplicitSettings, Settings};
use igix_test_support::build_qvm_file;

use crate::input_map::PlayerInputBindings;
use crate::profile_settings::ProfileStartupSettings;
use crate::tests::approx;

/// One synthetic QVM callback argument literal.
enum Arg {
    /// Signed integer literal.
    Int(i32),

    /// Floating-point literal.
    Float(f32),

    /// Inline text literal.
    Text(&'static str),

    /// Inline symbol literal.
    Symbol(&'static str),
}

/// One synthetic QVM callback invocation.
struct Call {
    /// Callback name.
    name: &'static str,

    /// Ordered arguments.
    args: Vec<Arg>,
}

/// Builds one synthetic callback invocation.
fn call(name: &'static str, args: Vec<Arg>) -> Call {
    Call { name, args }
}

/// Encodes one argument block body and its terminating `BRK`.
fn encode_arg(arg: &Arg, code: &mut Vec<u8>) {
    match arg {
        Arg::Int(value) if (-128..=127).contains(value) => {
            code.extend_from_slice(&[0x03, *value as i8 as u8]);
        }
        Arg::Int(value) => {
            code.push(0x02);
            code.extend_from_slice(&value.to_le_bytes());
        }
        Arg::Float(value) => {
            code.push(0x05);
            code.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        Arg::Text(value) => {
            code.push(0x07);
            code.extend_from_slice(value.as_bytes());
            code.push(0);
        }
        Arg::Symbol(value) => {
            code.push(0x0b);
            code.extend_from_slice(value.as_bytes());
            code.push(0);
        }
    }

    code.push(0);
}

/// Encodes one callback call with its lazy argument address table.
fn encode_call(call: &Call, code: &mut Vec<u8>) {
    code.push(0x0b);
    code.extend_from_slice(call.name.as_bytes());
    code.push(0);

    let call_pc = code.len();

    code.push(0x18);
    code.extend_from_slice(&(call.args.len() as u32).to_le_bytes());
    code.resize(code.len() + call.args.len() * 4, 0);

    let branch_pc = code.len();

    code.extend_from_slice(&[0x14, 0, 0, 0, 0]);

    let mut offsets = Vec::with_capacity(call.args.len());

    for arg in &call.args {
        offsets.push(code.len() as u32);
        encode_arg(arg, code);
    }

    let end = code.len() as i32;
    let delta = end - branch_pc as i32 - 5;

    code[branch_pc + 1..branch_pc + 5].copy_from_slice(&delta.to_le_bytes());

    for (index, address) in offsets.into_iter().enumerate() {
        let slot_start = call_pc + 5 + index * 4;

        code[slot_start..slot_start + 4].copy_from_slice(&address.to_le_bytes());
    }
}

/// Builds a synthetic QVM script executing the supplied callbacks.
fn build_script(calls: &[Call]) -> Vec<u8> {
    let mut code = Vec::new();

    for call in calls {
        encode_call(call, &mut code);
    }

    code.push(0x00);

    build_qvm_file(&code, &[], &[])
}

/// Builds profile identity and option callbacks.
fn option_calls() -> Vec<Call> {
    vec![
        call("GOStart", vec![Arg::Int(0)]),
        call("GOContentControlPW", vec![Arg::Text("")]),
        call("GOPlayer", vec![Arg::Text("Joe")]),
        call("GOActiveMission", vec![Arg::Int(5)]),
        call("GOInMouInv", vec![Arg::Int(1)]),
        call("GOInMouSens", vec![Arg::Float(0.5)]),
        call(
            "GOGfxDisp",
            vec![Arg::Int(1024), Arg::Int(768), Arg::Int(32)],
        ),
        call("GOGfxGamma", vec![Arg::Float(1.25)]),
        call("GOGameLang", vec![Arg::Symbol("ENGLISH")]),
        call("GOGameDiff", vec![Arg::Symbol("GD_3")]),
        call("GOIsBlood", vec![Arg::Symbol("TRUE")]),
    ]
}

/// Builds profile audio option callbacks.
fn audio_calls() -> Vec<Call> {
    vec![
        call("GOSoundSpeech", vec![Arg::Int(0), Arg::Float(0.25)]),
        call("GOSoundMusic", vec![Arg::Int(0), Arg::Float(0.5)]),
        call("GOSoundFX", vec![Arg::Int(1), Arg::Float(0.75)]),
    ]
}

/// Builds one keyboard remap callback.
fn keyboard_remap(action: &'static str, key: &'static str) -> Call {
    call(
        "GOInRemap",
        vec![
            Arg::Symbol(action),
            Arg::Symbol("INPUTPORT_DEVICE_KEYBOARD"),
            Arg::Symbol(key),
        ],
    )
}

/// Builds movement and combat remap callbacks.
fn remap_calls() -> Vec<Call> {
    vec![
        keyboard_remap("MoveUp", "KEY_UP"),
        keyboard_remap("MoveDown", "KEY_DOWN"),
        keyboard_remap("MoveLeft", "KEY_A"),
        keyboard_remap("MoveRight", "KEY_D"),
        keyboard_remap("Jump", "KEY_NUMPAD0"),
        keyboard_remap("Crouch", "KEY_RIGHT_CTRL"),
        call(
            "GOInRemap",
            vec![
                Arg::Symbol("Fire"),
                Arg::Symbol("INPUTPORT_DEVICE_MOUSE"),
                Arg::Symbol("MOUSE_BUTTON_1"),
            ],
        ),
    ]
}

/// Builds weapon and action remap callbacks.
fn action_remap_calls() -> Vec<Call> {
    vec![
        keyboard_remap("Reload", "KEY_RETURN"),
        call(
            "GOInRemap",
            vec![
                Arg::Symbol("NextWeapon"),
                Arg::Symbol("INPUTPORT_DEVICE_MOUSE"),
                Arg::Symbol("MOUSE_BUTTON_2"),
            ],
        ),
        keyboard_remap("WeaponCategory1", "KEY_1"),
        keyboard_remap("WeaponCategory9", "KEY_9"),
    ]
}

/// Builds one synthetic profile script with custom remaps and options.
fn profile_script() -> Vec<u8> {
    let mut calls = option_calls();

    calls.extend(audio_calls());
    calls.extend(remap_calls());
    calls.extend(action_remap_calls());

    build_script(&calls)
}

/// Writes a synthetic config script into a temporary data root.
fn root_with_profile(script: Vec<u8>) -> (tempfile::TempDir, DataRoot) {
    let directory = tempfile::tempdir().expect("profile tempdir");
    let root_path = directory.path().join("root");

    fs::create_dir_all(root_path.join("missions")).expect("missions directory");
    fs::write(root_path.join("config.qvm"), script).expect("config script");

    let root = DataRoot::open(&root_path).expect("valid data root");

    (directory, root)
}

/// Loads the synthetic profile from a temporary data root.
fn loaded_profile() -> ActivePlayerProfile {
    let (temp, root) = root_with_profile(profile_script());
    let active = ActivePlayerProfile::load(&root).expect("profile");

    drop(temp);

    active
}

/// Resolves viewer settings from one active profile and explicit keys.
fn resolved_settings(active: &ActivePlayerProfile, explicit: &ExplicitSettings) -> Settings {
    let mut settings = Settings::default();

    ProfileStartupSettings::from(active)
        .apply_to(&mut settings, explicit)
        .expect("profile settings");

    settings
}

/// Builds a direct profile with authored remaps for parser tests.
fn profile_with_remap(remap: ProfileInputRemap) -> ActivePlayerProfile {
    let mut active = ActivePlayerProfile {
        source_path: Some("config.qvm".to_owned()),
        ..ActivePlayerProfile::default()
    };

    active.profile.player_core.remaps.push(remap);

    active
}

/// Asserts profile values seeded the viewer settings.
fn assert_profile_settings_seeded(settings: &Settings) {
    assert_eq!(settings.display.width, 1024);
    assert_eq!(settings.display.height, 768);
    assert!(approx(settings.display.gamma, 1.25));
    assert!(settings.controls.mouse_invert);
    assert!(approx(settings.controls.mouse_sensitivity, 0.5 * 0.0055));
    assert!(!settings.audio.speech_enabled);
    assert!(approx(settings.audio.speech_volume, 0.25));
    assert!(!settings.audio.music_enabled);
    assert!(approx(settings.audio.music_volume, 0.5));
    assert!(settings.audio.fx_enabled);
    assert!(approx(settings.audio.fx_volume, 0.75));
}

/// Asserts profile remaps drive the sampled gameplay and camera inputs.
fn assert_profile_remap_behavior(active: &ActivePlayerProfile) {
    let bindings = PlayerInputBindings::from_profile(Some(active)).expect("bindings");
    let mut keys = ButtonInput::<KeyCode>::default();

    keys.press(KeyCode::ArrowUp);
    keys.press(KeyCode::Numpad0);
    keys.press(KeyCode::Enter);
    keys.press(KeyCode::Digit1);

    let mut mouse = ButtonInput::<MouseButton>::default();

    mouse.press(MouseButton::Left);
    mouse.press(MouseButton::Right);

    let input = bindings.player_input(&keys, Some(&mouse), true);

    assert!(input.forward);
    assert!(input.jump);
    assert!(input.fire);
    assert!(input.reload);
    assert!(input.next_weapon);
    assert_eq!(input.weapon_category, Some(0));
    assert!(!bindings.player_input(&keys, Some(&mouse), false).fire);
    assert_eq!(bindings.camera_axes(&keys).forward, 1.0);
    assert_eq!(bindings.camera_axes(&keys).up, 1.0);

    let mut default_keys = ButtonInput::<KeyCode>::default();

    default_keys.press(KeyCode::ArrowUp);

    let defaults = PlayerInputBindings::from_profile(None).expect("default bindings");

    assert!(!defaults.player_input(&default_keys, None, true).forward);
    assert_eq!(defaults.camera_axes(&default_keys).forward, 0.0);
    default_keys.press(KeyCode::KeyW);
    assert!(defaults.player_input(&default_keys, None, true).forward);
}

#[test]
fn qvm_profile_remap_and_options_change_host_input_and_settings() {
    let active = loaded_profile();
    let settings = resolved_settings(&active, &ExplicitSettings::default());

    assert_profile_settings_seeded(&settings);
    assert_profile_remap_behavior(&active);
}

#[test]
fn explicit_viewer_settings_override_profile_seeds() {
    let active = loaded_profile();
    let explicit = ExplicitSettings::from_keys(["display.width", "audio.music_enabled"]);
    let settings = resolved_settings(&active, &explicit);

    assert_eq!(settings.display.width, 1280);
    assert_eq!(settings.display.height, 768);
    assert!(settings.audio.music_enabled);
    assert!(approx(settings.audio.music_volume, 0.5));
    assert!(approx(settings.display.gamma, 1.25));
}

#[test]
fn unsupported_profile_action_or_key_fails_closed() {
    let unknown_action = profile_with_remap(ProfileInputRemap {
        action: "Fly".to_owned(),
        device: "INPUTPORT_DEVICE_KEYBOARD".to_owned(),
        key: "KEY_W".to_owned(),
    });
    let action_error =
        PlayerInputBindings::from_profile(Some(&unknown_action)).expect_err("unknown action");

    assert_eq!(action_error.input(), "config.qvm");
    assert!(action_error.reason().contains("input action"));

    let unknown_key = profile_with_remap(ProfileInputRemap {
        action: "MoveUp".to_owned(),
        device: "INPUTPORT_DEVICE_KEYBOARD".to_owned(),
        key: "KEY_UNKNOWN".to_owned(),
    });
    let key_error = PlayerInputBindings::from_profile(Some(&unknown_key)).expect_err("unknown key");

    assert_eq!(key_error.input(), "config.qvm");
    assert!(key_error.reason().contains("key"));
}
