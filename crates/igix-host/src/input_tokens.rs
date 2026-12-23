//! Retail and settings keyboard and mouse token parsing.

use bevy::prelude::{KeyCode, MouseButton};

/// Direction of one mouse-wheel scroll input binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WheelDirection {
    /// Wheel scrolled away from the user.
    Up,

    /// Wheel scrolled toward the user.
    Down,
}

impl WheelDirection {
    /// Parses one mouse-wheel scroll token from a viewer setting or profile script.
    pub(crate) fn from_token(token: &str) -> Option<Self> {
        let normalized = normalize_token(token)?;
        let suffix = normalized
            .strip_prefix("MOUSEWHEEL")
            .or_else(|| normalized.strip_prefix("WHEEL"))
            .or_else(|| normalized.strip_prefix("SCROLL"))?;
        let direction = match suffix {
            "UP" => Self::Up,
            "DOWN" => Self::Down,
            _ => return None,
        };

        Some(direction)
    }
}

/// Parses one keyboard token from a profile script or viewer setting.
pub(crate) fn parse_key_token(token: &str) -> Option<KeyCode> {
    let normalized = normalize_token(token)?;
    let suffix = normalized.strip_prefix("KEY").unwrap_or(&normalized);

    if suffix.len() == 1 {
        return single_key(suffix.as_bytes()[0]);
    }

    if let Some(numpad) = suffix.strip_prefix("NUMPAD") {
        return parse_numpad(numpad);
    }

    if let Some(function) = suffix.strip_prefix('F') {
        return parse_function_key(function);
    }

    if let Some(key) = named_key(suffix) {
        return Some(key);
    }

    parse_digit(suffix)
}

/// Normalizes separators and case shared by profile and settings tokens.
fn normalize_token(token: &str) -> Option<String> {
    let normalized: String = token
        .chars()
        .filter(|character| {
            !character.is_ascii_whitespace() && *character != '_' && *character != '-'
        })
        .map(|character| character.to_ascii_uppercase())
        .collect();

    (!normalized.is_empty()).then_some(normalized)
}

/// Maps one single-character digit or letter keyboard token.
fn single_key(character: u8) -> Option<KeyCode> {
    if character.is_ascii_digit() {
        return digit_key(character - b'0');
    }

    letter_key(character)
}

/// Maps named non-letter keyboard tokens.
fn named_key(token: &str) -> Option<KeyCode> {
    let key = match token {
        "LEFT" | "ARROWLEFT" => KeyCode::ArrowLeft,
        "RIGHT" | "ARROWRIGHT" => KeyCode::ArrowRight,
        "UP" | "ARROWUP" => KeyCode::ArrowUp,
        "DOWN" | "ARROWDOWN" => KeyCode::ArrowDown,
        "RETURN" | "ENTER" => KeyCode::Enter,
        "ESCAPE" | "ESC" => KeyCode::Escape,
        "SPACE" => KeyCode::Space,
        "TAB" => KeyCode::Tab,
        "BACKSPACE" => KeyCode::Backspace,
        "LEFTSHIFT" | "SHIFT" => KeyCode::ShiftLeft,
        "RIGHTSHIFT" => KeyCode::ShiftRight,
        "LEFTCTRL" => KeyCode::ControlLeft,
        "RIGHTCTRL" => KeyCode::ControlRight,
        "LEFTALT" => KeyCode::AltLeft,
        "RIGHTALT" => KeyCode::AltRight,
        "PAGEUP" => KeyCode::PageUp,
        "PAGEDOWN" => KeyCode::PageDown,
        "HOME" => KeyCode::Home,
        "END" => KeyCode::End,
        "INSERT" => KeyCode::Insert,
        "DELETE" => KeyCode::Delete,
        "MINUS" => KeyCode::Minus,
        "EQUALS" => KeyCode::Equal,
        "LEFTBRACKET" | "BRACKETLEFT" => KeyCode::BracketLeft,
        "RIGHTBRACKET" | "BRACKETRIGHT" => KeyCode::BracketRight,
        "BACKSLASH" => KeyCode::Backslash,
        "SEMICOLON" => KeyCode::Semicolon,
        "APOSTROPHE" | "QUOTE" => KeyCode::Quote,
        "COMMA" => KeyCode::Comma,
        "PERIOD" => KeyCode::Period,
        "SLASH" => KeyCode::Slash,
        "GRAVE" | "BACKQUOTE" | "BACKTICK" => KeyCode::Backquote,
        _ => return None,
    };

    Some(key)
}

/// Maps one `A` through `Z` letter token.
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

/// Maps one digit token onto its top-row digit key.
fn parse_digit(digit: &str) -> Option<KeyCode> {
    let digit = digit.parse::<u8>().ok()?;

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

/// Maps one `0` through `9` numpad suffix.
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

/// Maps one `1` through `12` function suffix.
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

/// Parses one mouse button token from a profile script or viewer setting.
pub(crate) fn parse_mouse_token(token: &str) -> Option<MouseButton> {
    let normalized = normalize_token(token)?;
    let suffix = normalized
        .strip_prefix("MOUSEBUTTON")
        .or_else(|| normalized.strip_prefix("MOUSE"))?;
    let button = match suffix {
        "1" | "LEFT" => MouseButton::Left,
        "2" | "RIGHT" => MouseButton::Right,
        "3" | "MIDDLE" => MouseButton::Middle,
        "4" | "BACK" => MouseButton::Back,
        "5" | "FORWARD" => MouseButton::Forward,
        _ => return None,
    };

    Some(button)
}
