//! Configured input binding and profile inheritance tests.

use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MouseButton};
use igix_gameplay::ActivePlayerProfile;
use igix_gameplay::definitions::ProfileInputRemap;
use igix_gameplay::player::PlayerInput;
use igix_settings::{ExplicitSettings, Settings};

use crate::input_map::{MouseWheelInput, PlayerInputBindings};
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
    PlayerInputBindings::from_config_and_profile(&settings.inputs, &settings.actions, profile)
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
    bindings.player_input(keys, Some(mouse), MouseWheelInput::default(), true)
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
    assert_eq!(snapshot.weapon.weapon_category, Some(0));
    assert_eq!(bindings.camera_axes(&keys).forward, 1.0);
    assert_eq!(bindings.camera_axes(&keys).up, 1.0);

    let profile_keys = pressed_keys(vec![KeyCode::ArrowUp, KeyCode::Numpad0]);
    let profile_snapshot = bindings.player_input(
        &profile_keys,
        Some(&mouse),
        MouseWheelInput::default(),
        true,
    );

    assert!(!profile_snapshot.forward);
    assert!(!profile_snapshot.jump);
    assert_eq!(bindings.camera_axes(&profile_keys).forward, 0.0);
    assert_eq!(bindings.camera_axes(&profile_keys).up, 0.0);

    let profile_mouse = pressed_mouse(vec![MouseButton::Middle]);
    let mouse_snapshot = bindings.player_input(
        &profile_keys,
        Some(&profile_mouse),
        MouseWheelInput::default(),
        true,
    );

    assert!(!mouse_snapshot.weapon.next_weapon);
}

/// Asserts profile inheritance uses loaded remaps per configured action.
fn assert_profile_inheritance(active: &ActivePlayerProfile) {
    let mut settings = Settings::default();

    settings.inputs.move_forward = "profile".into();
    settings.inputs.jump = "profile".into();
    settings.inputs.reload = "profile".into();
    settings.inputs.next_weapon = "profile".into();
    settings.inputs.weapon_categories.slot_1 = "profile".into();
    settings.inputs.fire = "profile".into();
    settings.inputs.interact = "profile".into();

    let bindings = configured_bindings(&settings, Some(active));
    let keys = pressed_keys(vec![
        KeyCode::ArrowUp,
        KeyCode::Numpad0,
        KeyCode::Enter,
        KeyCode::KeyQ,
        KeyCode::Digit1,
        KeyCode::KeyE,
    ]);
    let mouse = pressed_mouse(vec![MouseButton::Left, MouseButton::Middle]);
    let snapshot = gameplay_snapshot(&bindings, &keys, &mouse);

    assert_movement_fire(snapshot);
    assert!(snapshot.weapon.next_weapon);
    assert!(!snapshot.interact);
    assert_eq!(snapshot.weapon.weapon_category, Some(0));

    let default_keys = pressed_keys(vec![KeyCode::KeyW, KeyCode::Digit1]);

    assert!(
        !bindings
            .player_input(&default_keys, None, MouseWheelInput::default(), true)
            .forward
    );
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
fn default_weapon_optics_peek_and_alternate_fire_bind() {
    let settings = Settings::default();
    let bindings = configured_bindings(&settings, None);
    let keys = pressed_keys(vec![KeyCode::AltLeft]);
    let mut mouse = pressed_mouse(vec![MouseButton::Right]);
    let wheel_up = bindings.player_input(
        &keys,
        Some(&mouse),
        MouseWheelInput::from_notches(1.0),
        true,
    );

    assert!(wheel_up.weapon.alternate_fire);
    assert!(wheel_up.peek);
    assert!(wheel_up.weapon.zoom_in);
    assert!(!wheel_up.weapon.zoom_out);

    mouse.clear();

    let held = bindings.player_input(&keys, Some(&mouse), MouseWheelInput::default(), true);

    assert!(held.weapon.alternate_fire);
    assert!(held.peek);

    let wheel_down = bindings.player_input(
        &keys,
        Some(&pressed_mouse(vec![])),
        MouseWheelInput::from_notches(-1.0),
        true,
    );

    assert!(wheel_down.weapon.zoom_out);
    assert!(!wheel_down.weapon.zoom_in);

    let binocular_keys = pressed_keys(vec![KeyCode::KeyB]);
    let binoculars = gameplay_snapshot(&bindings, &binocular_keys, &pressed_mouse(vec![]));

    assert!(binoculars.weapon.binoculars);
}

/// Samples one mouse button pressed and released before a host frame.
fn quick_mouse_tap(bindings: &PlayerInputBindings, button: MouseButton) -> PlayerInput {
    let mut mouse = ButtonInput::<MouseButton>::default();

    mouse.press(button);
    mouse.release(button);

    bindings.player_input(
        &pressed_keys(vec![]),
        Some(&mouse),
        MouseWheelInput::default(),
        true,
    )
}

#[test]
fn quick_mouse_clicks_sample_fire_and_alternate_fire() {
    let settings = Settings::default();
    let bindings = configured_bindings(&settings, None);
    let fire = quick_mouse_tap(&bindings, MouseButton::Left);
    let alternate = quick_mouse_tap(&bindings, MouseButton::Right);

    assert!(fire.fire);
    assert!(alternate.weapon.alternate_fire);
}

#[test]
fn configured_weapon_optics_peek_and_alternate_fire_bind() {
    let mut settings = Settings::default();

    settings.actions.alternate_fire = "F".into();
    settings.actions.peek = "Z".into();
    settings.actions.binoculars = "B".into();
    settings.actions.zoom_in = "PageUp".into();
    settings.actions.zoom_out = "PageDown".into();

    let bindings = configured_bindings(&settings, None);
    let mut keys = pressed_keys(vec![
        KeyCode::KeyF,
        KeyCode::KeyZ,
        KeyCode::KeyB,
        KeyCode::PageUp,
        KeyCode::PageDown,
    ]);
    let snapshot = gameplay_snapshot(&bindings, &keys, &pressed_mouse(vec![]));

    assert!(snapshot.weapon.alternate_fire);
    assert!(snapshot.peek);
    assert!(snapshot.weapon.binoculars);
    assert!(snapshot.weapon.zoom_in);
    assert!(snapshot.weapon.zoom_out);

    keys.clear();

    let held = gameplay_snapshot(&bindings, &keys, &pressed_mouse(vec![]));

    assert!(held.weapon.alternate_fire);
    assert!(held.peek);
    assert!(!held.weapon.binoculars);
    assert!(held.weapon.zoom_in);
    assert!(held.weapon.zoom_out);
}

#[test]
fn configured_binding_lists_replace_or_unbind_actions() {
    let mut settings = Settings::default();

    settings.inputs.move_forward = "Up, KeyW".into();
    settings.inputs.crouch = "left_ctrl, c".into();
    settings.inputs.interact = "none".into();
    settings.inputs.fire = String::new().into();
    settings.inputs.weapon_categories.slot_1 = "q".into();
    settings.inputs.weapon_categories.slot_5 = "none".into();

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
    assert_eq!(snapshot.weapon.weapon_category, Some(0));

    let alternate_keys = pressed_keys(vec![KeyCode::KeyW, KeyCode::ControlLeft, KeyCode::Digit5]);
    let alternate = bindings.player_input(&alternate_keys, None, MouseWheelInput::default(), true);

    assert!(alternate.forward);
    assert!(alternate.crouch);
    assert_eq!(alternate.weapon.weapon_category, None);
}

#[test]
fn invalid_configured_tokens_fail_with_settings_key() {
    let mut settings = Settings::default();

    settings.inputs.move_forward = "W,Unknown".into();
    assert_configured_error(&settings, "inputs.move_forward", "Unknown");

    settings.inputs.move_forward = "W,,E".into();
    assert_configured_error(&settings, "inputs.move_forward", "empty token");

    settings.inputs.move_forward = "W".into();
    settings.inputs.weapon_categories.slot_1 = "Unknown".into();
    assert_configured_error(&settings, "inputs.weapon_categories.slot_1", "Unknown");
}

/// Asserts one invalid configured binding reports its settings key and reason.
fn assert_configured_error(settings: &Settings, key: &str, reason: &str) {
    let error =
        PlayerInputBindings::from_config_and_profile(&settings.inputs, &settings.actions, None)
            .expect_err("invalid configured binding");

    assert_eq!(error.input(), key);
    assert!(error.reason().contains(reason), "{}", error.reason());
}

#[test]
fn conflicting_configured_bindings_fail_closed() {
    let mut settings = Settings::default();

    settings.inputs.jump = "C".into();
    settings.inputs.crouch = "LeftCtrl,C".into();

    let error =
        PlayerInputBindings::from_config_and_profile(&settings.inputs, &settings.actions, None)
            .expect_err("conflicting bindings");

    assert_eq!(error.input(), "inputs.crouch");
    assert!(
        error
            .reason()
            .contains("binding `C` is already assigned to `inputs.jump`"),
        "{}",
        error.reason()
    );

    settings.inputs.jump = "KeyC".into();
    settings.inputs.crouch = "LeftCtrl".into();
    settings.inputs.interact = "c".into();

    let synonym_error =
        PlayerInputBindings::from_config_and_profile(&settings.inputs, &settings.actions, None)
            .expect_err("conflicting token spellings");

    assert_eq!(synonym_error.input(), "inputs.interact");
    assert!(synonym_error.reason().contains("`inputs.jump`"));
}

#[test]
fn conflicting_inherited_profile_bindings_fail_closed() {
    let active = loaded_profile();
    let mut settings = Settings::default();

    settings.inputs.jump = "RightCtrl".into();
    settings.inputs.crouch = "profile".into();

    let error = PlayerInputBindings::from_config_and_profile(
        &settings.inputs,
        &settings.actions,
        Some(&active),
    )
    .expect_err("conflicting profile inheritance");

    assert_eq!(error.input(), "inputs.crouch");
    assert!(
        error.reason().contains("`KEY_RIGHT_CTRL`"),
        "{}",
        error.reason()
    );
    assert!(
        error.reason().contains("`inputs.jump`"),
        "{}",
        error.reason()
    );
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
        &settings.inputs,
        &settings.actions,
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
        &settings.inputs,
        &settings.actions,
        Some(&unknown_key),
    )
    .expect_err("unknown key");

    assert_eq!(key_error.input(), "config.qvm");
    assert!(key_error.reason().contains("key"));
}
