//! Retail keyboard and mouse token parsing for configuration profiles.

use bevy::prelude::{KeyCode, MouseButton};

/// Parses one authored keyboard key token.
pub(crate) fn parse_key_token(token: &str) -> Option<KeyCode> {
    if let Some(key) = named_key(token) {
        return Some(key);
    }

    let suffix = token.strip_prefix("KEY_")?;

    if let Some(letter) = suffix.strip_prefix("NUMPAD") {
        return parse_numpad(letter);
    }

    if let Some(function) = suffix.strip_prefix('F') {
        return parse_function_key(function);
    }

    if let Some(digit) = parse_digit(suffix) {
        return Some(digit);
    }

    if suffix.len() == 1 {
        return letter_key(suffix.as_bytes()[0]);
    }

    None
}

/// Maps named non-letter keyboard script tokens.
fn named_key(token: &str) -> Option<KeyCode> {
    let key = match token {
        "KEY_LEFT" => KeyCode::ArrowLeft,
        "KEY_RIGHT" => KeyCode::ArrowRight,
        "KEY_UP" => KeyCode::ArrowUp,
        "KEY_DOWN" => KeyCode::ArrowDown,
        "KEY_RETURN" | "KEY_ENTER" => KeyCode::Enter,
        "KEY_ESCAPE" => KeyCode::Escape,
        "KEY_SPACE" => KeyCode::Space,
        "KEY_TAB" => KeyCode::Tab,
        "KEY_BACKSPACE" => KeyCode::Backspace,
        "KEY_LEFT_SHIFT" => KeyCode::ShiftLeft,
        "KEY_RIGHT_SHIFT" => KeyCode::ShiftRight,
        "KEY_LEFT_CTRL" => KeyCode::ControlLeft,
        "KEY_RIGHT_CTRL" => KeyCode::ControlRight,
        "KEY_LEFT_ALT" => KeyCode::AltLeft,
        "KEY_RIGHT_ALT" => KeyCode::AltRight,
        "KEY_PAGEUP" => KeyCode::PageUp,
        "KEY_PAGEDOWN" => KeyCode::PageDown,
        "KEY_HOME" => KeyCode::Home,
        "KEY_END" => KeyCode::End,
        "KEY_INSERT" => KeyCode::Insert,
        "KEY_DELETE" => KeyCode::Delete,
        "KEY_MINUS" => KeyCode::Minus,
        "KEY_EQUALS" => KeyCode::Equal,
        "KEY_LEFT_BRACKET" => KeyCode::BracketLeft,
        "KEY_RIGHT_BRACKET" => KeyCode::BracketRight,
        "KEY_BACKSLASH" => KeyCode::Backslash,
        "KEY_SEMICOLON" => KeyCode::Semicolon,
        "KEY_APOSTROPHE" => KeyCode::Quote,
        "KEY_COMMA" => KeyCode::Comma,
        "KEY_PERIOD" => KeyCode::Period,
        "KEY_SLASH" => KeyCode::Slash,
        "KEY_GRAVE" => KeyCode::Backquote,
        _ => return None,
    };

    Some(key)
}

/// Maps one `KEY_A` through `KEY_Z` letter token.
fn letter_key(letter: u8) -> Option<KeyCode> {
    let key = match letter {
        b'A' => KeyCode::KeyA,
        b'B' => KeyCode::KeyB,
        b'C' => KeyCode::KeyC,
        b'D' => KeyCode::KeyD,
        b'E' => KeyCode::KeyE,
        b'F' => KeyCode::KeyF,
        b'G' => KeyCode::KeyG,
        b'H' => KeyCode::KeyH,
        b'I' => KeyCode::KeyI,
        b'J' => KeyCode::KeyJ,
        b'K' => KeyCode::KeyK,
        b'L' => KeyCode::KeyL,
        b'M' => KeyCode::KeyM,
        b'N' => KeyCode::KeyN,
        b'O' => KeyCode::KeyO,
        b'P' => KeyCode::KeyP,
        b'Q' => KeyCode::KeyQ,
        b'R' => KeyCode::KeyR,
        b'S' => KeyCode::KeyS,
        b'T' => KeyCode::KeyT,
        b'U' => KeyCode::KeyU,
        b'V' => KeyCode::KeyV,
        b'W' => KeyCode::KeyW,
        b'X' => KeyCode::KeyX,
        b'Y' => KeyCode::KeyY,
        b'Z' => KeyCode::KeyZ,
        _ => return None,
    };

    Some(key)
}

/// Maps one `KEY_0` through `KEY_9` token onto its top-row digit key.
fn parse_digit(suffix: &str) -> Option<KeyCode> {
    let digit = suffix.parse::<u8>().ok()?;

    digit_key(digit)
}

/// Returns one top-row digit key for a value in zero through nine.
pub(crate) fn digit_key(digit: u8) -> Option<KeyCode> {
    let key = match digit {
        0 => KeyCode::Digit0,
        1 => KeyCode::Digit1,
        2 => KeyCode::Digit2,
        3 => KeyCode::Digit3,
        4 => KeyCode::Digit4,
        5 => KeyCode::Digit5,
        6 => KeyCode::Digit6,
        7 => KeyCode::Digit7,
        8 => KeyCode::Digit8,
        9 => KeyCode::Digit9,
        _ => return None,
    };

    Some(key)
}

/// Maps one `KEY_NUMPAD0` through `KEY_NUMPAD9` suffix.
fn parse_numpad(suffix: &str) -> Option<KeyCode> {
    let digit = suffix.parse::<u8>().ok()?;
    let key = match digit {
        0 => KeyCode::Numpad0,
        1 => KeyCode::Numpad1,
        2 => KeyCode::Numpad2,
        3 => KeyCode::Numpad3,
        4 => KeyCode::Numpad4,
        5 => KeyCode::Numpad5,
        6 => KeyCode::Numpad6,
        7 => KeyCode::Numpad7,
        8 => KeyCode::Numpad8,
        9 => KeyCode::Numpad9,
        _ => return None,
    };

    Some(key)
}

/// Maps one `KEY_F1` through `KEY_F12` suffix.
fn parse_function_key(suffix: &str) -> Option<KeyCode> {
    let number = suffix.parse::<u8>().ok()?;
    let key = match number {
        1 => KeyCode::F1,
        2 => KeyCode::F2,
        3 => KeyCode::F3,
        4 => KeyCode::F4,
        5 => KeyCode::F5,
        6 => KeyCode::F6,
        7 => KeyCode::F7,
        8 => KeyCode::F8,
        9 => KeyCode::F9,
        10 => KeyCode::F10,
        11 => KeyCode::F11,
        12 => KeyCode::F12,
        _ => return None,
    };

    Some(key)
}

/// Parses one authored mouse button token.
pub(crate) fn parse_mouse_token(token: &str) -> Option<MouseButton> {
    let button = match token {
        "MOUSE_BUTTON_1" => MouseButton::Left,
        "MOUSE_BUTTON_2" => MouseButton::Right,
        "MOUSE_BUTTON_3" => MouseButton::Middle,
        "MOUSE_BUTTON_4" => MouseButton::Back,
        "MOUSE_BUTTON_5" => MouseButton::Forward,
        _ => return None,
    };

    Some(button)
}
