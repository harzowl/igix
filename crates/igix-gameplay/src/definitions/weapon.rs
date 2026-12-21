//! Weapon seed and weapon-config native bindings.

use std::collections::HashMap;

use igix_qvm::BootstrapError;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::DataValue;

use super::script::{DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall, register_constant};
use super::weapon_model::{WeaponDefinition, WeaponExtra};
use igix_mission::TaskType;

/// Fixed field count of a final `WeaponConfig` task.
const WEAPON_CONFIG_FIELDS: usize = 50;

/// One parsed `WeaponConfig` parent task and its named TagItem extras.
#[derive(Debug)]
pub(crate) struct WeaponConfigRecord {
    /// Final weapon fields parsed from the parent task record.
    pub(crate) weapon: WeaponDefinition,

    /// Named extras recovered from direct TagItem children.
    pub(crate) extras: Vec<WeaponExtra>,
}

/// Weapon configuration callback accumulator.
#[derive(Debug, Default)]
pub(crate) struct WeaponConfigAccumulator {
    /// Parsed final weapon configuration records in callback order.
    pub(crate) records: Vec<WeaponConfigRecord>,
}

/// Binds weapon seed and config callbacks onto a definition runtime.
pub(crate) trait WeaponDefinitionBindings {
    /// Registers baseline weapon seed and config task native bindings.
    fn register_weapon_definitions(&mut self) -> Result<(), BootstrapError>;
}

impl WeaponDefinitionBindings for DefinitionRuntime {
    fn register_weapon_definitions(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_call("DefineWeaponType", |runtime, call| {
            let seed = WeaponDefinition::from_seed_call(call)?;

            if !runtime
                .state_mut()
                .core_state
                .weapon_ids
                .insert(seed.identity.weapon_id)
            {
                return Err(GameplayError::duplicate_binding(
                    &call.script,
                    call.pc,
                    format!("duplicate weapon id {}", seed.identity.weapon_id),
                ));
            }

            register_constant(
                runtime,
                call,
                &seed.identity.script_constant,
                seed.identity.weapon_id,
            )?;
            runtime.state_mut().core_state.weapon_seeds.push(seed);

            Ok(())
        })?;
        self.bind_call("Task_DeclareParameters", |_state, _call| Ok(()))?;

        self.bind_frame_call("Task_New", handle_task_new)
    }
}

/// Handles `WeaponConfig` parents and nested `TagItem` child tasks.
fn handle_task_new(
    runtime: &mut DefinitionRuntime,
    frame_id: Option<u64>,
    parent_id: Option<u64>,
    call: &ScriptCall,
) -> Result<(), GameplayError> {
    let Some(kind) = task_type(call.values()) else {
        return Ok(());
    };

    if kind == TaskType::WeaponConfig {
        let mut weapon = parse_weapon_config_parent(call)?;
        let extras = frame_id
            .and_then(|id| {
                runtime
                    .state_mut()
                    .core_state
                    .pending_weapon_extras
                    .remove(&id)
            })
            .unwrap_or_default();

        weapon.presentation.extras = extras.clone();
        runtime
            .state_mut()
            .core_state
            .weapon_config
            .records
            .push(WeaponConfigRecord { weapon, extras });
    } else if let Some(extra) = parse_tag_item(kind, call)?
        && let Some(parent) = parent_id
    {
        runtime
            .state_mut()
            .core_state
            .pending_weapon_extras
            .entry(parent)
            .or_default()
            .push(extra);
    }

    Ok(())
}

/// Extracts the task type name from one `Task_New` call argument list.
fn task_type(values: &[DataValue]) -> Option<TaskType> {
    match values.get(1) {
        Some(DataValue::Text { value }) => TaskType::from_name(value),
        _ => None,
    }
}

/// Parses one 50-field `WeaponConfig` parent task.
fn parse_weapon_config_parent(call: &ScriptCall) -> Result<WeaponDefinition, GameplayError> {
    let values = call.values();
    let minimum = 3 + WEAPON_CONFIG_FIELDS;

    if values.len() < minimum {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            format!(
                "WeaponConfig expects {WEAPON_CONFIG_FIELDS} fields, found {}",
                values.len().saturating_sub(3)
            ),
        ));
    }

    validate_trailing_units(&values[minimum..], call, "WeaponConfig")?;

    let mut reader = call.reader("WeaponConfig", 3);
    let mut weapon = WeaponDefinition::read_core(&mut reader)?;

    weapon.projectile_task_type = reader.task_type("Projectile Task Type")?;
    weapon.weapon_task_type = reader.task_type("Weapon Task Type")?;
    weapon.presentation.selectable_when_empty = reader.bool("Is weapon selectable when empty")?;
    weapon.presentation.seed_script = call.script.clone();
    weapon.scripting.config_script = Some(call.script.clone());
    weapon.scripting.raw_fields = values[3..minimum].to_vec();
    weapon.scripting.trailing = values[minimum..].to_vec();

    Ok(weapon)
}

/// Validates that trailing parent arguments are only unit placeholders.
fn validate_trailing_units(
    trailing: &[DataValue],
    call: &ScriptCall,
    context: &str,
) -> Result<(), GameplayError> {
    if trailing
        .iter()
        .all(|value| matches!(value, DataValue::Unit))
    {
        return Ok(());
    }

    Err(GameplayError::malformed(
        &call.script,
        call.pc,
        format!("{context} has non-unit trailing field values"),
    ))
}

/// Parses one supported TagItem child task or ignores unrelated child types.
fn parse_tag_item(kind: TaskType, call: &ScriptCall) -> Result<Option<WeaponExtra>, GameplayError> {
    if !matches!(
        kind,
        TaskType::TagItemRealSingle
            | TaskType::TagItemStringShort
            | TaskType::TagItemStringLong
            | TaskType::TagItemIntWord
    ) {
        return Ok(None);
    }

    if call.values().len() < 5 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            format!("{kind} expects name and value fields"),
        ));
    }

    let mut reader = call.reader(kind.as_str(), 3);
    let name = reader.text("Name")?;
    let extra = match kind {
        TaskType::TagItemRealSingle => WeaponExtra::Real {
            name,
            value: reader.float("Value")?,
        },
        TaskType::TagItemStringShort | TaskType::TagItemStringLong => WeaponExtra::Text {
            name,
            value: reader.text("Value")?,
        },
        _ => WeaponExtra::Int {
            name,
            value: reader.int("Value")?,
        },
    };

    Ok(Some(extra))
}

impl WeaponDefinition {
    /// Applies parsed final weapon configs over seed definitions by weapon id.
    pub(crate) fn apply_configs(
        seeds: &[WeaponDefinition],
        configs: Vec<WeaponConfigRecord>,
        config_script: &str,
    ) -> Result<Vec<WeaponDefinition>, GameplayError> {
        let mut by_id: HashMap<i32, WeaponDefinition> = seeds
            .iter()
            .cloned()
            .map(|weapon| (weapon.identity.weapon_id, weapon))
            .collect();
        let mut applied = Vec::new();

        for mut record in configs {
            record.weapon.presentation.extras = record.extras;
            record.weapon.scripting.config_script = Some(config_script.to_owned());

            let id = record.weapon.identity.weapon_id;
            let Some(seed) = by_id.remove(&id) else {
                return Err(GameplayError::at(
                    GameplayErrorKind::UnknownDefinition,
                    config_script,
                    0,
                    format!("WeaponConfig references unknown weapon id {id}"),
                ));
            };

            record.weapon.presentation.seed_script = seed.presentation.seed_script;

            applied.push(record.weapon);
        }

        applied.sort_by_key(|weapon| weapon.identity.weapon_id);

        Ok(applied)
    }
}
