//! Configured viewer input resolution with optional profile inheritance.

use std::collections::BTreeMap;

use igix_gameplay::ActivePlayerProfile;
use igix_settings::{ActionInputs, BindingList, Inputs, WeaponCategories};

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

/// One resolved input binding with the token spelling used in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedBinding {
    /// Parsed keyboard or mouse input.
    binding: InputBinding,

    /// Authored token that produced the binding.
    label: String,
}

/// One input binding already assigned to a configured action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AssignedBinding {
    /// Parsed keyboard or mouse input.
    binding: InputBinding,

    /// Dotted settings key that owns the binding.
    owner: &'static str,
}

impl PlayerInputBindings {
    /// Resolves configured viewer bindings with optional profile remaps.
    pub(crate) fn resolve_bindings(
        inputs: &Inputs,
        action_inputs: &ActionInputs,
        profile: Option<&ActivePlayerProfile>,
    ) -> Result<Self, HostError> {
        let profile_actions = profile_bindings(profile)?;
        let mut actions = BTreeMap::new();
        let mut assigned = Vec::new();

        for configured in configured_bindings(inputs, action_inputs) {
            insert_configured_binding(
                &mut actions,
                &mut assigned,
                &configured,
                profile_actions.as_ref(),
            )?;
        }

        Ok(Self::from_actions(actions))
    }
}

/// Builds all configured action fields in viewer order.
fn configured_bindings<'a>(
    inputs: &'a Inputs,
    action_inputs: &'a ActionInputs,
) -> Vec<ConfiguredBinding<'a>> {
    let mut bindings = action_bindings(inputs);

    bindings.extend(weapon_bindings(&inputs.weapon_categories));
    bindings.extend(action_input_bindings(action_inputs));

    bindings
}

/// Builds the configured movement, combat and interaction bindings.
fn action_bindings(input: &Inputs) -> Vec<ConfiguredBinding<'_>> {
    vec![
        configured(
            "inputs.move_forward",
            InputAction::MoveForward,
            &input.move_forward,
        ),
        configured(
            "inputs.move_backward",
            InputAction::MoveBackward,
            &input.move_backward,
        ),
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

/// Builds the configured weapon-fire, optics and Peek action bindings.
fn action_input_bindings(actions: &ActionInputs) -> Vec<ConfiguredBinding<'_>> {
    vec![
        configured(
            "actions.alternate_fire",
            InputAction::AlternateFire,
            &actions.alternate_fire,
        ),
        configured("actions.peek", InputAction::Peek, &actions.peek),
        configured(
            "actions.binoculars",
            InputAction::Binoculars,
            &actions.binoculars,
        ),
        configured("actions.zoom_in", InputAction::ZoomIn, &actions.zoom_in),
        configured("actions.zoom_out", InputAction::ZoomOut, &actions.zoom_out),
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
    assigned: &mut Vec<AssignedBinding>,
    configured: &ConfiguredBinding<'_>,
    profile: Option<&BTreeMap<InputAction, Vec<ResolvedBinding>>>,
) -> Result<(), HostError> {
    let resolved = configured_bindings_for(configured, profile)?;

    for binding in &resolved {
        if let Some(owner) = assigned
            .iter()
            .find(|existing| existing.binding == binding.binding)
            .map(|existing| existing.owner)
        {
            return Err(HostError::settings(
                configured.key,
                format!(
                    "binding `{}` is already assigned to `{owner}`",
                    binding.label
                ),
            ));
        }
    }

    if resolved.is_empty() {
        return Ok(());
    }

    for binding in &resolved {
        assigned.push(AssignedBinding {
            binding: binding.binding,
            owner: configured.key,
        });
    }

    actions.insert(
        configured.action,
        resolved
            .into_iter()
            .map(|binding| binding.binding)
            .collect(),
    );

    Ok(())
}

/// Loads all profile remaps into action bindings when a profile script exists.
fn profile_bindings(
    profile: Option<&ActivePlayerProfile>,
) -> Result<Option<BTreeMap<InputAction, Vec<ResolvedBinding>>>, HostError> {
    let Some(profile) = profile.filter(|profile| profile.source_path.is_some()) else {
        return Ok(None);
    };
    let input_path = profile.source_path.as_deref().unwrap_or("config.qvm");
    let mut actions: BTreeMap<InputAction, Vec<ResolvedBinding>> = BTreeMap::new();

    for remap in &profile.profile.player_core.remaps {
        let action = InputAction::from_script_token(&remap.action).ok_or_else(|| {
            HostError::unsupported_input(input_path, "input action", &remap.action)
        })?;
        let binding = InputBinding::from_script(&remap.device, &remap.key, input_path)?;
        let resolved = ResolvedBinding {
            binding,
            label: remap.key.clone(),
        };

        actions.entry(action).or_default().push(resolved);
    }

    Ok(Some(actions))
}

/// Resolves one configured action to concrete bindings.
fn configured_bindings_for(
    configured: &ConfiguredBinding<'_>,
    profile: Option<&BTreeMap<InputAction, Vec<ResolvedBinding>>>,
) -> Result<Vec<ResolvedBinding>, HostError> {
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
) -> Result<Vec<ResolvedBinding>, HostError> {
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

        bindings.push(ResolvedBinding {
            binding,
            label: token.to_owned(),
        });
    }

    Ok(bindings)
}
