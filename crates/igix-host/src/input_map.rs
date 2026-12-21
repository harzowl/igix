//! Retail `GOInRemap` bindings mapped onto Bevy keyboard and mouse inputs.

use std::collections::BTreeMap;

use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MouseButton};
use igix_gameplay::ActivePlayerProfile;
use igix_gameplay::player::PlayerInput;

use crate::error::HostError;
use crate::input_tokens::{digit_key, parse_key_token, parse_mouse_token};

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
    MoveUp,

    /// Backward movement.
    MoveDown,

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
    fn from_script_token(token: &str) -> Option<Self> {
        let action = match token {
            "MoveUp" => Self::MoveUp,
            "MoveDown" => Self::MoveDown,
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
}

impl InputBinding {
    /// Parses one authored device and key token pair.
    fn from_script(device: &str, key: &str, input_path: &str) -> Result<Self, HostError> {
        match device {
            "INPUTPORT_DEVICE_KEYBOARD" => parse_key_token(key)
                .map(|code| Self::Key { code })
                .ok_or_else(|| unsupported_input(input_path, "key", key)),
            "INPUTPORT_DEVICE_MOUSE" => parse_mouse_token(key)
                .map(|button| Self::Mouse { button })
                .ok_or_else(|| unsupported_input(input_path, "mouse button", key)),
            _ => Err(unsupported_input(input_path, "input device", device)),
        }
    }

    /// Reports whether this binding is active for a held or edge-triggered query.
    fn is_active(
        self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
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
    /// Builds bindings from the active profile or documented no-profile defaults.
    pub(crate) fn from_profile(profile: Option<&ActivePlayerProfile>) -> Result<Self, HostError> {
        let Some(profile) = profile.filter(|profile| profile.source_path.is_some()) else {
            return Ok(Self::defaults());
        };
        let input_path = profile.source_path.as_deref().unwrap_or("config.qvm");
        let mut actions: BTreeMap<InputAction, Vec<InputBinding>> = BTreeMap::new();

        for remap in &profile.profile.player_core.remaps {
            let action = InputAction::from_script_token(&remap.action)
                .ok_or_else(|| unsupported_input(input_path, "input action", &remap.action))?;
            let binding = InputBinding::from_script(&remap.device, &remap.key, input_path)?;

            actions.entry(action).or_default().push(binding);
        }

        Ok(Self { actions })
    }

    /// Builds the documented fallback bindings used when no profile script exists.
    fn defaults() -> Self {
        let mut bindings = Self::default();

        bindings.bind(
            InputAction::MoveUp,
            InputBinding::Key {
                code: KeyCode::KeyW,
            },
        );
        bindings.bind(
            InputAction::MoveDown,
            InputBinding::Key {
                code: KeyCode::KeyS,
            },
        );
        bindings.bind(
            InputAction::MoveLeft,
            InputBinding::Key {
                code: KeyCode::KeyA,
            },
        );
        bindings.bind(
            InputAction::MoveRight,
            InputBinding::Key {
                code: KeyCode::KeyD,
            },
        );
        bindings.bind(
            InputAction::Jump,
            InputBinding::Key {
                code: KeyCode::Space,
            },
        );
        bindings.bind(
            InputAction::Crouch,
            InputBinding::Key {
                code: KeyCode::ControlLeft,
            },
        );
        bindings.bind(
            InputAction::Crouch,
            InputBinding::Key {
                code: KeyCode::KeyC,
            },
        );
        bindings.bind(
            InputAction::Activate,
            InputBinding::Key {
                code: KeyCode::KeyE,
            },
        );
        bindings.bind(
            InputAction::Fire,
            InputBinding::Mouse {
                button: MouseButton::Left,
            },
        );
        bindings.bind(
            InputAction::Reload,
            InputBinding::Key {
                code: KeyCode::KeyR,
            },
        );
        bindings.bind(
            InputAction::NextWeapon,
            InputBinding::Key { code: KeyCode::Tab },
        );
        bindings.bind(
            InputAction::PrevWeapon,
            InputBinding::Key {
                code: KeyCode::KeyO,
            },
        );

        for slot in 0..WEAPON_CATEGORY_COUNT {
            if let Some(key) = digit_key(slot + 1) {
                bindings.bind(
                    InputAction::WeaponCategory { slot },
                    InputBinding::Key { code: key },
                );
            }
        }

        bindings
    }

    /// Adds one binding to an action.
    fn bind(&mut self, action: InputAction, binding: InputBinding) {
        self.actions.entry(action).or_default().push(binding);
    }

    /// Reports whether any binding for an action matches one input query.
    fn action_active(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
        action: InputAction,
        edge: bool,
    ) -> bool {
        self.bindings(action)
            .iter()
            .any(|binding| binding.is_active(keys, mouse, edge))
    }

    /// Returns the just-pressed zero-based weapon category slot.
    pub(crate) fn weapon_category(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: Option<&ButtonInput<MouseButton>>,
    ) -> Option<u8> {
        (0..WEAPON_CATEGORY_COUNT).find(|slot| {
            self.action_active(
                keys,
                mouse,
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
        captured: bool,
    ) -> PlayerInput {
        PlayerInput {
            forward: self.action_active(keys, mouse, InputAction::MoveUp, false),
            backward: self.action_active(keys, mouse, InputAction::MoveDown, false),
            left: self.action_active(keys, mouse, InputAction::MoveLeft, false),
            right: self.action_active(keys, mouse, InputAction::MoveRight, false),
            jump: self.action_active(keys, mouse, InputAction::Jump, true),
            crouch: self.action_active(keys, mouse, InputAction::Crouch, false),
            interact: self.action_active(keys, mouse, InputAction::Activate, false),
            fire: captured && self.action_active(keys, mouse, InputAction::Fire, false),
            reload: captured && self.action_active(keys, mouse, InputAction::Reload, true),
            next_weapon: captured && self.action_active(keys, mouse, InputAction::NextWeapon, true),
            previous_weapon: captured
                && self.action_active(keys, mouse, InputAction::PrevWeapon, true),
            weapon_category: captured
                .then(|| self.weapon_category(keys, mouse))
                .flatten(),
        }
    }

    /// Samples free-fly forward, right and vertical movement axes.
    pub(crate) fn camera_axes(&self, keys: &ButtonInput<KeyCode>) -> CameraAxes {
        let forward = pressed_axis(
            self.action_active(keys, None, InputAction::MoveUp, false),
            self.action_active(keys, None, InputAction::MoveDown, false),
        );
        let right = pressed_axis(
            self.action_active(keys, None, InputAction::MoveRight, false),
            self.action_active(keys, None, InputAction::MoveLeft, false),
        );
        let up = pressed_axis(
            self.action_active(keys, None, InputAction::Jump, false),
            self.action_active(keys, None, InputAction::Crouch, false),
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

/// Builds one unsupported script input diagnostic.
fn unsupported_input(input_path: &str, label: &str, token: &str) -> HostError {
    HostError::settings(input_path, format!("unsupported {label} token `{token}`"))
}

/// Parses a trailing `WeaponCategoryN` token into a zero-based category slot.
fn weapon_category(token: &str) -> Option<u8> {
    let slot = token.strip_prefix("WeaponCategory")?.parse::<u8>().ok()?;

    (1..=WEAPON_CATEGORY_COUNT)
        .contains(&slot)
        .then_some(slot - 1)
}
