//! Configured viewer input resolution with optional profile inheritance.

use std::collections::BTreeMap;

use igix_gameplay::ActivePlayerProfile;
use igix_settings::{BindingList, Inputs, WeaponCategories};

use crate::error::HostError;
use crate::input_map::{InputAction, InputBinding, PlayerInputBindings};

/// One configured action binding field before parsing.
struct ConfiguredBinding<'a> {
    /// Dotted settings key used in diagnostics.
    key: &'static str,

    /// Action controlled by the field.
    action: InputAction,

    /// Authored settings binding tokens.
    value: &'a BindingList,
}

impl PlayerInputBindings {
    /// Resolves configured viewer bindings with optional profile remaps.
    pub(crate) fn resolve_bindings(
        inputs: &Inputs,
        profile: Option<&ActivePlayerProfile>,
    ) -> Result<Self, HostError> {
        let profile_actions = profile_bindings(profile)?;
        let mut actions = BTreeMap::new();

        for configured in configured_bindings(inputs) {
            insert_configured_binding(&mut actions, &configured, profile_actions.as_ref())?;
        }

        Ok(Self::from_actions(actions))
    }
}

/// Builds all configured action fields in viewer order.
fn configured_bindings(inputs: &Inputs) -> Vec<ConfiguredBinding<'_>> {
    let mut bindings = action_bindings(inputs);

    bindings.extend(weapon_bindings(&inputs.weapon_categories));

    bindings
}

/// Builds the configured movement, combat and interaction bindings.
fn action_bindings(input: &Inputs) -> Vec<ConfiguredBinding<'_>> {
    vec![
        configured("inputs.move_up", InputAction::MoveUp, &input.move_up),
        configured("inputs.move_down", InputAction::MoveDown, &input.move_down),
        configured("inputs.move_left", InputAction::MoveLeft, &input.move_left),
        configured(
            "inputs.move_right",
            InputAction::MoveRight,
            &input.move_right,
        ),
        configured("inputs.jump", InputAction::Jump, &input.jump),
        configured("inputs.crouch", InputAction::Crouch, &input.crouch),
        configured("inputs.interact", InputAction::Activate, &input.interact),
        configured("inputs.fire", InputAction::Fire, &input.fire),
        configured("inputs.reload", InputAction::Reload, &input.reload),
        configured(
            "inputs.next_weapon",
            InputAction::NextWeapon,
            &input.next_weapon,
        ),
        configured(
            "inputs.prev_weapon",
            InputAction::PrevWeapon,
            &input.prev_weapon,
        ),
    ]
}

/// Builds the configured weapon category bindings.
fn weapon_bindings(categories: &WeaponCategories) -> Vec<ConfiguredBinding<'_>> {
    vec![
        configured_weapon("inputs.weapon_categories.slot_1", 0, &categories.slot_1),
        configured_weapon("inputs.weapon_categories.slot_2", 1, &categories.slot_2),
        configured_weapon("inputs.weapon_categories.slot_3", 2, &categories.slot_3),
        configured_weapon("inputs.weapon_categories.slot_4", 3, &categories.slot_4),
        configured_weapon("inputs.weapon_categories.slot_5", 4, &categories.slot_5),
        configured_weapon("inputs.weapon_categories.slot_6", 5, &categories.slot_6),
        configured_weapon("inputs.weapon_categories.slot_7", 6, &categories.slot_7),
        configured_weapon("inputs.weapon_categories.slot_8", 7, &categories.slot_8),
        configured_weapon("inputs.weapon_categories.slot_9", 8, &categories.slot_9),
    ]
}

/// Builds one configured action descriptor.
fn configured<'a>(
    key: &'static str,
    action: InputAction,
    value: &'a BindingList,
) -> ConfiguredBinding<'a> {
    ConfiguredBinding { key, action, value }
}

/// Builds one weapon category configured action descriptor.
fn configured_weapon<'a>(
    key: &'static str,
    slot: u8,
    value: &'a BindingList,
) -> ConfiguredBinding<'a> {
    configured(key, InputAction::WeaponCategory { slot }, value)
}

/// Inserts one configured action binding when it resolves to inputs.
fn insert_configured_binding(
    actions: &mut BTreeMap<InputAction, Vec<InputBinding>>,
    configured: &ConfiguredBinding<'_>,
    profile: Option<&BTreeMap<InputAction, Vec<InputBinding>>>,
) -> Result<(), HostError> {
    let bindings = configured_bindings_for(configured, profile)?;

    if !bindings.is_empty() {
        actions.insert(configured.action, bindings);
    }

    Ok(())
}

/// Loads all profile remaps into action bindings when a profile script exists.
fn profile_bindings(
    profile: Option<&ActivePlayerProfile>,
) -> Result<Option<BTreeMap<InputAction, Vec<InputBinding>>>, HostError> {
    let Some(profile) = profile.filter(|profile| profile.source_path.is_some()) else {
        return Ok(None);
    };
    let input_path = profile.source_path.as_deref().unwrap_or("config.qvm");
    let mut actions: BTreeMap<InputAction, Vec<InputBinding>> = BTreeMap::new();

    for remap in &profile.profile.player_core.remaps {
        let action = InputAction::from_script_token(&remap.action).ok_or_else(|| {
            HostError::unsupported_input(input_path, "input action", &remap.action)
        })?;
        let binding = InputBinding::from_script(&remap.device, &remap.key, input_path)?;

        actions.entry(action).or_default().push(binding);
    }

    Ok(Some(actions))
}

/// Resolves one configured action to concrete bindings.
fn configured_bindings_for(
    configured: &ConfiguredBinding<'_>,
    profile: Option<&BTreeMap<InputAction, Vec<InputBinding>>>,
) -> Result<Vec<InputBinding>, HostError> {
    let tokens = configured.value.tokens();

    if tokens.is_empty() {
        return Ok(Vec::new());
    }

    if tokens.len() == 1 {
        let value = tokens[0].trim();

        if value.eq_ignore_ascii_case("profile") {
            return Ok(profile
                .and_then(|actions| actions.get(&configured.action))
                .cloned()
                .unwrap_or_default());
        }

        if value.is_empty() || value.eq_ignore_ascii_case("none") {
            return Ok(Vec::new());
        }
    }

    parse_configured_bindings(configured.key, tokens)
}

/// Parses one configured binding token list.
fn parse_configured_bindings(
    key: &'static str,
    tokens: &[String],
) -> Result<Vec<InputBinding>, HostError> {
    let mut bindings = Vec::new();

    for raw in tokens {
        let token = raw.trim();

        if token.is_empty() {
            return Err(HostError::settings(
                key,
                "empty token in input binding list",
            ));
        }

        let binding = InputBinding::from_config(token).ok_or_else(|| {
            HostError::settings(key, format!("unknown key or mouse token `{token}`"))
        })?;

        bindings.push(binding);
    }

    Ok(bindings)
}
