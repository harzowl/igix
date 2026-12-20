//! Weapon seed and weapon-config script extraction.

use std::collections::HashMap;

use igix_qvm::CallbackKind;
use igix_qvm::RecordedCall;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::{DataValue, call_values, malformed};

use super::reader::ArgumentReader;
use super::tree::build_call_tree;
use super::weapon_core::read_weapon_core;
use super::weapon_model::{WeaponDefinition, WeaponExtra};

/// Fixed field count of a final `WeaponConfig` task.
const WEAPON_CONFIG_FIELDS: usize = 50;

/// One parsed `WeaponConfig` parent task and its named TagItem extras.
pub(crate) struct WeaponConfigRecord {
    /// Final weapon fields parsed from the parent task record.
    weapon: WeaponDefinition,

    /// Named extras recovered from direct TagItem children.
    extras: Vec<WeaponExtra>,
}

/// Parses all `WeaponConfig` tasks from one recorded config script run.
pub(crate) fn parse_weapon_config_script(
    calls: &[RecordedCall],
    symbols: &HashMap<String, i32>,
) -> Result<Vec<WeaponConfigRecord>, GameplayError> {
    let tree = build_call_tree(calls);
    let mut records = Vec::new();

    for (index, call) in calls.iter().enumerate() {
        if call.callback != CallbackKind::TaskNew {
            continue;
        }

        let values = call_values(call);

        if task_type_name(&values) != Some("WeaponConfig") {
            continue;
        }

        let mut weapon = parse_weapon_config_parent(call, &values, symbols)?;
        let extras = parse_child_extras(calls, &tree.children[index])?;

        weapon.extras = extras.clone();
        records.push(WeaponConfigRecord { weapon, extras });
    }

    Ok(records)
}

/// Extracts the task type name from one `Task_New` call argument list.
fn task_type_name(values: &[DataValue]) -> Option<&str> {
    match values.get(1) {
        Some(DataValue::Text { value }) => Some(value.as_str()),
        _ => None,
    }
}

/// Parses one 50-field `WeaponConfig` parent task.
fn parse_weapon_config_parent(
    call: &RecordedCall,
    values: &[DataValue],
    symbols: &HashMap<String, i32>,
) -> Result<WeaponDefinition, GameplayError> {
    let input = call.script.as_str();
    let minimum = 3 + WEAPON_CONFIG_FIELDS;

    if values.len() < minimum {
        return Err(malformed(
            input,
            call.pc,
            format!(
                "WeaponConfig expects {WEAPON_CONFIG_FIELDS} fields, found {}",
                values.len().saturating_sub(3)
            ),
        ));
    }

    validate_trailing_units(&values[minimum..], call, "WeaponConfig")?;

    let mut reader = ArgumentReader::new(values, input, call.pc, "WeaponConfig", 3);
    let mut weapon = read_weapon_core(&mut reader, symbols)?;

    weapon.projectile_task_type = reader.task_type("Projectile Task Type")?;
    weapon.weapon_task_type = reader.task_type("Weapon Task Type")?;
    weapon.selectable_when_empty = reader.bool("Is weapon selectable when empty")?;
    weapon.seed_script = call.script.clone();
    weapon.config_script = Some(call.script.clone());
    weapon.raw_fields = values[3..minimum].to_vec();
    weapon.trailing = values[minimum..].to_vec();

    Ok(weapon)
}

/// Validates that trailing parent arguments are only unit placeholders.
fn validate_trailing_units(
    trailing: &[DataValue],
    call: &RecordedCall,
    context: &str,
) -> Result<(), GameplayError> {
    if trailing
        .iter()
        .all(|value| matches!(value, DataValue::Unit))
    {
        return Ok(());
    }

    Err(malformed(
        &call.script,
        call.pc,
        format!("{context} has non-unit trailing field values"),
    ))
}

/// Parses TagItem child records in direct argument order.
fn parse_child_extras(
    calls: &[RecordedCall],
    children: &[usize],
) -> Result<Vec<WeaponExtra>, GameplayError> {
    let mut extras = Vec::new();

    for &index in children {
        let call = &calls[index];

        if call.callback != CallbackKind::TaskNew {
            continue;
        }

        let values = call_values(call);
        let Some(kind) = task_type_name(&values) else {
            continue;
        };

        if let Some(extra) = parse_tag_item(kind, &values, call)? {
            extras.push(extra);
        }
    }

    Ok(extras)
}

/// Parses one supported TagItem child task or ignores unrelated child types.
fn parse_tag_item(
    kind: &str,
    values: &[DataValue],
    call: &RecordedCall,
) -> Result<Option<WeaponExtra>, GameplayError> {
    if !matches!(
        kind,
        "TagItemReal32" | "TagItemString16" | "TagItemString256" | "TagItemInt32"
    ) {
        return Ok(None);
    }

    if values.len() < 5 {
        return Err(malformed(
            &call.script,
            call.pc,
            format!("{kind} expects name and value fields"),
        ));
    }

    let mut reader = ArgumentReader::new(values, &call.script, call.pc, kind, 3);
    let name = reader.text("Name")?;
    let extra = match kind {
        "TagItemReal32" => WeaponExtra::Real {
            name,
            value: reader.float("Value")?,
        },
        "TagItemString16" | "TagItemString256" => WeaponExtra::Text {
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

/// Applies parsed final weapon configs over seed definitions by weapon id.
pub(crate) fn apply_weapon_configs(
    seeds: &[WeaponDefinition],
    configs: Vec<WeaponConfigRecord>,
    config_script: &str,
) -> Result<Vec<WeaponDefinition>, GameplayError> {
    let mut by_id: HashMap<i32, WeaponDefinition> = seeds
        .iter()
        .cloned()
        .map(|weapon| (weapon.weapon_id, weapon))
        .collect();
    let mut applied = Vec::new();

    for mut record in configs {
        record.weapon.extras = record.extras;
        record.weapon.config_script = Some(config_script.to_owned());

        let id = record.weapon.weapon_id;
        let Some(seed) = by_id.remove(&id) else {
            return Err(GameplayError::at(
                GameplayErrorKind::UnknownDefinition,
                config_script,
                0,
                format!("WeaponConfig references unknown weapon id {id}"),
            ));
        };

        record.weapon.seed_script = seed.seed_script;

        applied.push(record.weapon);
    }

    applied.sort_by_key(|weapon| weapon.weapon_id);

    Ok(applied)
}
