//! Profile and configured input bindings mapped onto Bevy keyboard and mouse inputs.

use std::collections::BTreeMap;

use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MouseButton};
use igix_gameplay::ActivePlayerProfile;
use igix_gameplay::player::{PlayerInput, PlayerWeaponInput};
use igix_settings::{ActionInputs, Inputs};

use crate::error::HostError;
use crate::input_tokens::{WheelDirection, parse_key_token, parse_mouse_token};

/// Number of weapon category actions authored by configuration scripts.
const WEAPON_CATEGORY_COUNT: u8 = 9;

/// Free-fly movement axes sampled from profile input bindings.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct CameraAxes {
    /// Forward axis in `-1..=1`.
    pub(crate) forward: f32,

    /// Right strafe axis in `-1..=1`.
    pub(crate) right: f32,

    /// Vertical axis in `-1..=1`.
    pub(crate) up: f32,
}

/// Logical gameplay or free-fly action bound by a configuration script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum InputAction {
    /// Forward movement.
    MoveForward,

    /// Backward movement.
    MoveBackward,

    /// Strafe-left movement.
    MoveLeft,

    /// Strafe-right movement.
    MoveRight,

    /// Primary fire button.
    Fire,

    /// Reload request.
    Reload,

    /// Interaction or use action.
    Activate,

    /// Crouch or free-fly descent.
    Crouch,

    /// Jump or free-fly ascent.
    Jump,

    /// Next weapon cycle entry.
    NextWeapon,

    /// Previous weapon cycle entry.
    PrevWeapon,

    /// Alternate-fire action.
    AlternateFire,

    /// Peek action.
    Peek,

    /// Binocular toggle.
    Binoculars,

    /// Map-computer toggle.
    MapComputer,

    /// Toggles between retail walk and run movement modes.
    ToggleWalkRun,

    /// Increases the active optics zoom level.
    ZoomIn,

    /// Decreases the active optics zoom level.
    ZoomOut,

    /// Zero-based weapon category selection.
    WeaponCategory {
        /// Zero-based weapon category slot selected by the action.
        slot: u8,
    },
}

impl InputAction {
    /// Parses one authored `GOInRemap` action token.
    pub(crate) fn from_script_token(token: &str) -> Option<Self> {
        let action = match token {
            "MoveUp" => Self::MoveForward,
            "MoveDown" => Self::MoveBackward,
            "MoveLeft" => Self::MoveLeft,
            "MoveRight" => Self::MoveRight,
            "Fire" => Self::Fire,
            "Reload" => Self::Reload,
            "Activate" => Self::Activate,
            "Crouch" => Self::Crouch,
            "Jump" => Self::Jump,
            "NextWeapon" => Self::NextWeapon,
            "PrevWeapon" => Self::PrevWeapon,
            "AlternateFire" => Self::AlternateFire,
            "Peek" => Self::Peek,
            "Binoculars" => Self::Binoculars,
            "MapComputer" => Self::MapComputer,
            "ToggleWalkRun" => Self::ToggleWalkRun,
            "ZoomIn" => Self::ZoomIn,
            "ZoomOut" => Self::ZoomOut,
            _ => return weapon_category(token).map(|slot| Self::WeaponCategory { slot }),
        };

        Some(action)
    }
}

/// One keyboard or mouse binding for an authored action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputBinding {
    /// Keyboard key binding.
    Key {
        /// Keyboard key code bound to the action.
        code: KeyCode,
    },

    /// Mouse button binding.
    Mouse {
        /// Mouse button bound to the action.
        button: MouseButton,
    },

    /// Mouse-wheel scroll direction binding.
    Wheel {
        /// Wheel direction bound to the action.
        direction: WheelDirection,
    },
}

/// Per-frame mouse-wheel scroll state passed to gameplay input sampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct MouseWheelInput {
    /// Whether the wheel scrolled up this frame.
    pub(crate) up: bool,

    /// Whether the wheel scrolled down this frame.
    pub(crate) down: bool,
}

impl MouseWheelInput {
    /// Builds wheel state from one frame's wheel notch delta.
    #[must_use]
    pub(crate) fn from_notches(notches: f32) -> Self {
        Self {
            up: notches > 0.0,
            down: notches < 0.0,
        }
    }
}

impl InputBinding {
    /// Parses one authored device and key token pair.
    pub(crate) fn from_script(
        device: &str,
        key: &str,
        input_path: &str,
    ) -> Result<Self, HostError> {
        match device {
            "INPUTPORT_DEVICE_KEYBOARD" => parse_key_token(key)
                .map(|code| Self::Key { code })
                .ok_or_else(|| HostError::unsupported_input(input_path, "key", key)),
            "INPUTPORT_DEVICE_MOUSE" => {
                if let Some(button) = parse_mouse_token(key) {
                    return Ok(Self::Mouse { button });
                }

                WheelDirection::from_token(key)
                    .map(|direction| Self::Wheel { direction })
                    .ok_or_else(|| HostError::unsupported_input(input_path, "mouse button", key))
            }
            _ => Err(HostError::unsupported_input(
                input_path,
                "input device",
                device,
            )),
        }
    }

    /// Parses one viewer setting binding token.
    pub(crate) fn from_config(token: &str) -> Option<Self> {
        if let Some(button) = parse_mouse_token(token) {
            return Some(Self::Mouse { button });
        }

        if let Some(direction) = WheelDirection::from_token(token) {
            return Some(Self::Wheel { direction });
        }

        parse_key_token(token).map(|code| Self::Key { code })
    }

    /// Reports whether this binding is active for a held or edge-triggered query.
    fn is_active(
        self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
        wheel: MouseWheelInput,
        edge: bool,
    ) -> bool {
        match self {
            Self::Key { code } => {
                if edge {
                    keys.just_pressed(code)
                } else {
                    keys.pressed(code)
                }
            }
            Self::Mouse { button } => mouse.is_some_and(|buttons| {
                if edge {
                    buttons.just_pressed(button)
                } else {
                    buttons.pressed(button)
                }
            }),
            Self::Wheel { direction } => match direction {
                WheelDirection::Up => wheel.up,
                WheelDirection::Down => wheel.down,
            },
        }
    }
}

/// Complete action-to-input mapping for one viewer session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PlayerInputBindings {
    /// Inputs bound to each action in script order.
    actions: BTreeMap<InputAction, Vec<InputBinding>>,
}

impl PlayerInputBindings {
    /// Builds bindings from resolved action mappings.
    pub(crate) fn from_actions(actions: BTreeMap<InputAction, Vec<InputBinding>>) -> Self {
        Self { actions }
    }

    /// Builds bindings from viewer settings with optional profile inheritance.
    pub(crate) fn from_config_and_profile(
        inputs: &Inputs,
        actions: &ActionInputs,
        profile: Option<&ActivePlayerProfile>,
    ) -> Result<Self, HostError> {
        Self::resolve_bindings(inputs, actions, profile)
    }

    /// Reports whether any binding for an action matches one input query.
    fn action_active(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
        wheel: MouseWheelInput,
        action: InputAction,
        edge: bool,
    ) -> bool {
        self.bindings(action)
            .iter()
            .any(|binding| binding.is_active(keys, mouse, wheel, edge))
    }

    /// Returns the just-pressed zero-based weapon category slot.
    pub(crate) fn weapon_category(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
        wheel: MouseWheelInput,
    ) -> Option<u8> {
        (0..WEAPON_CATEGORY_COUNT).find(|slot| {
            self.action_active(
                keys,
                mouse,
                wheel,
                InputAction::WeaponCategory { slot: *slot },
                true,
            )
        })
    }

    /// Samples one gameplay input snapshot from the bound actions.
    pub(crate) fn player_input(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
        wheel: MouseWheelInput,
        captured: bool,
    ) -> PlayerInput {
        PlayerInput {
            forward: self.action_active(keys, mouse, wheel, InputAction::MoveForward, false),
            backward: self.action_active(keys, mouse, wheel, InputAction::MoveBackward, false),
            left: self.action_active(keys, mouse, wheel, InputAction::MoveLeft, false),
            right: self.action_active(keys, mouse, wheel, InputAction::MoveRight, false),
            jump: self.action_active(keys, mouse, wheel, InputAction::Jump, true),
            crouch: self.action_active(keys, mouse, wheel, InputAction::Crouch, false),
            interact: self.action_active(keys, mouse, wheel, InputAction::Activate, false),
            peek: self.action_active(keys, mouse, wheel, InputAction::Peek, false),
            fire: captured
                && (self.action_active(keys, mouse, wheel, InputAction::Fire, false)
                    || self.action_active(keys, mouse, wheel, InputAction::Fire, true)),
            reload: captured && self.action_active(keys, mouse, wheel, InputAction::Reload, true),
            weapon: PlayerWeaponInput {
                alternate_fire: captured
                    && (self.action_active(keys, mouse, wheel, InputAction::AlternateFire, false)
                        || self.action_active(
                            keys,
                            mouse,
                            wheel,
                            InputAction::AlternateFire,
                            true,
                        )),
                binoculars: captured
                    && self.action_active(keys, mouse, wheel, InputAction::Binoculars, true),
                zoom_in: captured
                    && self.action_active(keys, mouse, wheel, InputAction::ZoomIn, false),
                zoom_out: captured
                    && self.action_active(keys, mouse, wheel, InputAction::ZoomOut, false),
                next_weapon: captured
                    && self.action_active(keys, mouse, wheel, InputAction::NextWeapon, true),
                previous_weapon: captured
                    && self.action_active(keys, mouse, wheel, InputAction::PrevWeapon, true),
                weapon_category: captured
                    .then(|| self.weapon_category(keys, mouse, wheel))
                    .flatten(),
            },
        }
    }

    /// Samples free-fly forward, right and vertical movement axes.
    pub(crate) fn camera_axes(&self, keys: &ButtonInput<KeyCode>) -> CameraAxes {
        let wheel = MouseWheelInput::default();
        let forward = pressed_axis(
            self.action_active(keys, None, wheel, InputAction::MoveForward, false),
            self.action_active(keys, None, wheel, InputAction::MoveBackward, false),
        );
        let right = pressed_axis(
            self.action_active(keys, None, wheel, InputAction::MoveRight, false),
            self.action_active(keys, None, wheel, InputAction::MoveLeft, false),
        );
        let up = pressed_axis(
            self.action_active(keys, None, wheel, InputAction::Jump, false),
            self.action_active(keys, None, wheel, InputAction::Crouch, false),
        );

        CameraAxes { forward, right, up }
    }

    /// Returns the bindings registered for one action.
    fn bindings(&self, action: InputAction) -> &[InputBinding] {
        self.actions.get(&action).map_or(&[], Vec::as_slice)
    }
}

/// Converts a positive and negative binding pair into a signed movement axis.
fn pressed_axis(positive: bool, negative: bool) -> f32 {
    let value = i8::from(positive) - i8::from(negative);

    f32::from(value)
}

/// Parses a trailing `WeaponCategoryN` token into a zero-based category slot.
fn weapon_category(token: &str) -> Option<u8> {
    let slot = token.strip_prefix("WeaponCategory")?.parse::<u8>().ok()?;

    (1..=WEAPON_CATEGORY_COUNT)
        .contains(&slot)
        .then_some(slot - 1)
}
