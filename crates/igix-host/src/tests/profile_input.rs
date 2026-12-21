//! Configured input binding and profile inheritance tests.

use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MouseButton};
use igix_gameplay::ActivePlayerProfile;
use igix_gameplay::definitions::ProfileInputRemap;
use igix_gameplay::player::PlayerInput;
use igix_settings::{ExplicitSettings, Settings};

use crate::input_map::PlayerInputBindings;
use crate::tests::profile::{assert_profile_settings_seeded, loaded_profile, resolved_settings};

/// Builds a direct profile with authored remaps for parser tests.
fn profile_with_remap(remap: ProfileInputRemap) -> ActivePlayerProfile {
    let mut active = ActivePlayerProfile {
        source_path: Some("config.qvm".to_owned()),
        ..ActivePlayerProfile::default()
    };

    active.profile.player_core.remaps.push(remap);

    active
}

/// Returns one configured binding set with optional profile data.
fn configured_bindings(
    settings: &Settings,
    profile: Option<&ActivePlayerProfile>,
) -> PlayerInputBindings {
    PlayerInputBindings::from_config_and_profile(
        &settings.input,
        &settings.weapon_categories,
        profile,
    )
    .expect("bindings")
}

/// Builds a pressed keyboard state from the supplied codes.
fn pressed_keys(codes: Vec<KeyCode>) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::<KeyCode>::default();

    for code in codes {
        keys.press(code);
    }

    keys
}

/// Builds a pressed mouse state from the supplied buttons.
fn pressed_mouse(buttons: Vec<MouseButton>) -> ButtonInput<MouseButton> {
    let mut mouse = ButtonInput::<MouseButton>::default();

    for button in buttons {
        mouse.press(button);
    }

    mouse
}

/// Samples a captured gameplay input snapshot from the supplied state.
fn gameplay_snapshot(
    bindings: &PlayerInputBindings,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
) -> PlayerInput {
    bindings.player_input(keys, Some(mouse), true)
}

/// Asserts the shared movement, reload and fire actions matched.
fn assert_movement_fire(snapshot: PlayerInput) {
    assert!(snapshot.forward);
    assert!(snapshot.jump);
    assert!(snapshot.reload);
    assert!(snapshot.fire);
}

/// Asserts configured defaults drive gameplay and camera input over profile remaps.
fn assert_default_input_overrides_profile(active: &ActivePlayerProfile) {
    let settings = Settings::default();
    let bindings = configured_bindings(&settings, Some(active));
    let keys = pressed_keys(vec![
        KeyCode::KeyW,
        KeyCode::Space,
        KeyCode::KeyR,
        KeyCode::Digit1,
    ]);
    let mouse = pressed_mouse(vec![MouseButton::Left]);
    let snapshot = gameplay_snapshot(&bindings, &keys, &mouse);

    assert_movement_fire(snapshot);
    assert_eq!(snapshot.weapon_category, Some(0));
    assert_eq!(bindings.camera_axes(&keys).forward, 1.0);
    assert_eq!(bindings.camera_axes(&keys).up, 1.0);

    let profile_keys = pressed_keys(vec![KeyCode::ArrowUp, KeyCode::Numpad0]);
    let profile_snapshot = bindings.player_input(&profile_keys, Some(&mouse), true);

    assert!(!profile_snapshot.forward);
    assert!(!profile_snapshot.jump);
    assert_eq!(bindings.camera_axes(&profile_keys).forward, 0.0);
    assert_eq!(bindings.camera_axes(&profile_keys).up, 0.0);

    let profile_mouse = pressed_mouse(vec![MouseButton::Right]);
    let mouse_snapshot = bindings.player_input(&profile_keys, Some(&profile_mouse), true);

    assert!(!mouse_snapshot.next_weapon);
}

/// Asserts profile inheritance uses loaded remaps per configured action.
fn assert_profile_inheritance(active: &ActivePlayerProfile) {
    let mut settings = Settings::default();

    settings.input.move_up = "profile".to_owned();
    settings.input.jump = "profile".to_owned();
    settings.input.reload = "profile".to_owned();
    settings.input.next_weapon = "profile".to_owned();
    settings.weapon_categories.slot_1 = "profile".to_owned();
    settings.input.fire = "profile".to_owned();
    settings.input.interact = "profile".to_owned();

    let bindings = configured_bindings(&settings, Some(active));
    let keys = pressed_keys(vec![
        KeyCode::ArrowUp,
        KeyCode::Numpad0,
        KeyCode::Enter,
        KeyCode::KeyQ,
        KeyCode::Digit1,
        KeyCode::KeyE,
    ]);
    let mouse = pressed_mouse(vec![MouseButton::Left, MouseButton::Right]);
    let snapshot = gameplay_snapshot(&bindings, &keys, &mouse);

    assert_movement_fire(snapshot);
    assert!(snapshot.next_weapon);
    assert!(!snapshot.interact);
    assert_eq!(snapshot.weapon_category, Some(0));

    let default_keys = pressed_keys(vec![KeyCode::KeyW, KeyCode::Digit1]);

    assert!(!bindings.player_input(&default_keys, None, true).forward);
}

#[test]
fn qvm_profile_remap_and_options_are_overridden_by_configured_input() {
    let active = loaded_profile();
    let settings = resolved_settings(&active, &ExplicitSettings::default());

    assert_profile_settings_seeded(&settings);
    assert_default_input_overrides_profile(&active);
}

#[test]
fn profile_sentinel_inherits_loaded_remaps_per_action() {
    let active = loaded_profile();

    assert_profile_inheritance(&active);
}

#[test]
fn configured_binding_lists_replace_or_unbind_actions() {
    let mut settings = Settings::default();

    settings.input.move_up = "Up, KeyW".to_owned();
    settings.input.crouch = "left_ctrl, c".to_owned();
    settings.input.interact = "none".to_owned();
    settings.input.fire = String::new();
    settings.weapon_categories.slot_1 = "q".to_owned();
    settings.weapon_categories.slot_5 = "none".to_owned();

    let bindings = configured_bindings(&settings, None);
    let keys = pressed_keys(vec![
        KeyCode::ArrowUp,
        KeyCode::KeyC,
        KeyCode::KeyE,
        KeyCode::KeyQ,
    ]);
    let mouse = pressed_mouse(vec![MouseButton::Left]);
    let snapshot = gameplay_snapshot(&bindings, &keys, &mouse);

    assert!(snapshot.forward);
    assert!(snapshot.crouch);
    assert!(!snapshot.interact);
    assert!(!snapshot.fire);
    assert_eq!(snapshot.weapon_category, Some(0));

    let alternate_keys = pressed_keys(vec![KeyCode::KeyW, KeyCode::ControlLeft, KeyCode::Digit5]);
    let alternate = bindings.player_input(&alternate_keys, None, true);

    assert!(alternate.forward);
    assert!(alternate.crouch);
    assert_eq!(alternate.weapon_category, None);
}

#[test]
fn invalid_configured_tokens_fail_with_settings_key() {
    let mut settings = Settings::default();

    settings.input.move_up = "W,Unknown".to_owned();
    assert_configured_error(&settings, "input.move_up", "Unknown");

    settings.input.move_up = "W,,E".to_owned();
    assert_configured_error(&settings, "input.move_up", "empty token");

    settings.input.move_up = "W".to_owned();
    settings.weapon_categories.slot_1 = "Unknown".to_owned();
    assert_configured_error(&settings, "weapon_categories.slot_1", "Unknown");
}

/// Asserts one invalid configured binding reports its settings key and reason.
fn assert_configured_error(settings: &Settings, key: &str, reason: &str) {
    let error = PlayerInputBindings::from_config_and_profile(
        &settings.input,
        &settings.weapon_categories,
        None,
    )
    .expect_err("invalid configured binding");

    assert_eq!(error.input(), key);
    assert!(error.reason().contains(reason), "{}", error.reason());
}

#[test]
fn unsupported_profile_action_or_key_fails_closed() {
    let settings = Settings::default();
    let unknown_action = profile_with_remap(ProfileInputRemap {
        action: "Fly".to_owned(),
        device: "INPUTPORT_DEVICE_KEYBOARD".to_owned(),
        key: "KEY_W".to_owned(),
    });
    let action_error = PlayerInputBindings::from_config_and_profile(
        &settings.input,
        &settings.weapon_categories,
        Some(&unknown_action),
    )
    .expect_err("unknown action");

    assert_eq!(action_error.input(), "config.qvm");
    assert!(action_error.reason().contains("input action"));

    let unknown_key = profile_with_remap(ProfileInputRemap {
        action: "MoveUp".to_owned(),
        device: "INPUTPORT_DEVICE_KEYBOARD".to_owned(),
        key: "KEY_UNKNOWN".to_owned(),
    });
    let key_error = PlayerInputBindings::from_config_and_profile(
        &settings.input,
        &settings.weapon_categories,
        Some(&unknown_key),
    )
    .expect_err("unknown key");

    assert_eq!(key_error.input(), "config.qvm");
    assert!(key_error.reason().contains("key"));
}
