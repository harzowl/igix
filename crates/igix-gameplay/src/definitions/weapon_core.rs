//! Shared weapon core field reader for seed and final config callbacks.

use std::collections::HashMap;

use igix_qvm::RecordedCall;

use crate::error::GameplayError;
use crate::value::{DataValue, call_values, malformed};

use super::reader::ArgumentReader;
use super::types::TaskTypeRef;
use super::weapon_model::{WeaponAnimations, WeaponDefinition};

/// Parses one `DefineWeaponType` baseline seed callback.
pub(crate) fn parse_weapon_seed(
    call: &RecordedCall,
    symbols: &HashMap<String, i32>,
) -> Result<WeaponDefinition, GameplayError> {
    let values = call_values(call);
    let input = call.script.as_str();

    if values.len() < 48 {
        return Err(malformed(
            input,
            call.pc,
            format!(
                "DefineWeaponType expects at least 48 arguments, found {}",
                values.len()
            ),
        ));
    }

    let mut reader = ArgumentReader::new(&values, input, call.pc, "DefineWeaponType", 0);
    let mut seed = read_weapon_core(&mut reader, symbols)?;

    seed.projectile_task_type = reader.task_type("Projectile Task Type")?;

    if values.len() > 48 {
        seed.weapon_task_type = optional_task_type(&values[48]);
    }

    seed.selectable_when_empty = true;
    seed.seed_script = call.script.clone();
    seed.raw_fields = values[..48].to_vec();
    seed.trailing = values[48..].to_vec();

    Ok(seed)
}

/// Reads the shared core weapon fields from token zero through detection range.
pub(crate) fn read_weapon_core(
    reader: &mut ArgumentReader<'_>,
    symbols: &HashMap<String, i32>,
) -> Result<WeaponDefinition, GameplayError> {
    let mut weapon = blank_weapon();

    read_identity(reader, symbols, &mut weapon)?;
    read_ballistics(reader, &mut weapon)?;
    read_presentation(reader, &mut weapon)?;

    Ok(weapon)
}

/// Creates a placeholder weapon record filled by ordered core readers.
fn blank_weapon() -> WeaponDefinition {
    WeaponDefinition {
        weapon_id: 0,
        script_constant: String::new(),
        name: String::new(),
        manufacturer: String::new(),
        description: String::new(),
        weapon_type: 0,
        sight_display_type: 0,
        ammo_display_type: 0,
        mass_grams: 0,
        calibre_id: 0,
        damage_factor: 0.0,
        penetration_power: 0.0,
        reload_time: 0.0,
        muzzle_velocity: 0.0,
        bullets_per_round: 0,
        rounds_per_minute: 0,
        rounds_per_clip: 0,
        max_rounds_per_burst: 0,
        min_random_spread: 0.0,
        max_random_spread: 0.0,
        fixed_view_change_x: 0.0,
        fixed_view_change_z: 0.0,
        random_view_change_x: 0.0,
        random_view_change_z: 0.0,
        type_of_weapon: String::new(),
        effective_range: 0.0,
        weapon_users: String::new(),
        weapon_length: 0,
        barrel_length: 0,
        gun_model: String::new(),
        casing_model: String::new(),
        animations: empty_animations(),
        fire_sound: String::new(),
        fire_sound_loop_end: String::new(),
        ai_detection_event_range: DataValue::Unit,
        projectile_task_type: missing_task_type(),
        weapon_task_type: missing_task_type(),
        selectable_when_empty: true,
        extras: Vec::new(),
        seed_script: String::new(),
        config_script: None,
        raw_fields: Vec::new(),
        trailing: Vec::new(),
    }
}

/// Creates zeroed animation clip ids for placeholder records.
fn empty_animations() -> WeaponAnimations {
    WeaponAnimations {
        stand: 0,
        moving: 0,
        fire_primary: 0,
        fire_secondary: 0,
        fire_tertiary: 0,
        reload: 0,
        upper_stand: 0,
        upper_walk: 0,
        upper_crouch: 0,
        upper_crouch_run: 0,
        upper_run: 0,
        upper_fire: 0,
        upper_reload: 0,
    }
}

/// Reads weapon identity fields from tokens zero through seven.
fn read_identity(
    reader: &mut ArgumentReader<'_>,
    symbols: &HashMap<String, i32>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.weapon_id = reader.int("Weapon ID")?;
    weapon.script_constant = reader.text("Script ID")?;
    weapon.name = reader.text("Name")?;
    weapon.manufacturer = reader.text("Manufacturer")?;
    weapon.description = reader.text("Description")?;
    weapon.weapon_type = reader.resolved_int("Weapon Type", symbols)?;
    weapon.sight_display_type = reader.resolved_int("Sight Display Type", symbols)?;
    weapon.ammo_display_type = reader.resolved_int("Ammo Display Type", symbols)?;

    Ok(())
}

/// Reads ballistics, cadence, spread and recoil fields from tokens 8..24.
fn read_ballistics(
    reader: &mut ArgumentReader<'_>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.mass_grams = reader.int("Mass of Weapon (grams)")?;
    weapon.calibre_id = reader.int("Calibre ID")?;
    weapon.damage_factor = reader.float("Damage Factor")?;
    weapon.penetration_power = reader.float("Penetration Power")?;
    weapon.reload_time = reader.float("Reload Time")?;
    weapon.muzzle_velocity = reader.float("Muzzle Velocity")?;
    weapon.bullets_per_round = reader.int("Bullets/Round")?;
    weapon.rounds_per_minute = reader.int("Rounds/Minute")?;
    weapon.rounds_per_clip = reader.int("Rounds/Clip")?;
    weapon.max_rounds_per_burst = reader.int("Maximum Rounds/Burst")?;
    weapon.min_random_spread = reader.float("Minimum random spread")?;
    weapon.max_random_spread = reader.float("Maximum random spread")?;
    weapon.fixed_view_change_x = reader.float("Fixed view change X")?;
    weapon.fixed_view_change_z = reader.float("Fixed view change Z")?;
    weapon.random_view_change_x = reader.float("Random view change X")?;
    weapon.random_view_change_z = reader.float("Random view change Z")?;

    Ok(())
}

/// Reads presentation, model, animation and sound fields from tokens 25..46.
fn read_presentation(
    reader: &mut ArgumentReader<'_>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.type_of_weapon = reader.text("Type of weapon")?;
    weapon.effective_range = reader.float("Effective Range of Weapon")?;
    weapon.weapon_users = reader.text("Weapon Users")?;
    weapon.weapon_length = reader.int("Weapon Length")?;
    weapon.barrel_length = reader.int("Barrel Length")?;
    weapon.gun_model = reader.text("Gun Model")?;
    weapon.casing_model = reader.text("Casing Model")?;
    weapon.animations = read_animations(reader)?;
    weapon.fire_sound = reader.text("Fire Sound Loop/Single Sample")?;
    weapon.fire_sound_loop_end = reader.text("Fire Sound Loop End Sample")?;
    weapon.ai_detection_event_range = reader.raw("AI Detection Event Range")?;

    Ok(())
}

/// Reads the 13 ordered weapon animation clip ids.
fn read_animations(reader: &mut ArgumentReader<'_>) -> Result<WeaponAnimations, GameplayError> {
    Ok(WeaponAnimations {
        stand: reader.int("StandAnim")?,
        moving: reader.int("MoveAnim")?,
        fire_primary: reader.int("FireAnim1")?,
        fire_secondary: reader.int("FireAnim2")?,
        fire_tertiary: reader.int("FireAnim3")?,
        reload: reader.int("ReloadAnim")?,
        upper_stand: reader.int("UpperBodyStandAnim")?,
        upper_walk: reader.int("UpperBodyWalkAnim")?,
        upper_crouch: reader.int("UpperBodyCrouchAnim")?,
        upper_crouch_run: reader.int("UpperBodyCrouchRunAnim")?,
        upper_run: reader.int("UpperBodyRunAnim")?,
        upper_fire: reader.int("UpperBodyFireAnim")?,
        upper_reload: reader.int("UpperBodyReloadAnim")?,
    })
}

/// Seed task type token default when a seed omits an optional task type.
fn missing_task_type() -> TaskTypeRef {
    TaskTypeRef::Code { value: -1 }
}

/// Reads an optional seed task type when the token is a name or integer.
fn optional_task_type(value: &DataValue) -> TaskTypeRef {
    match value {
        DataValue::Symbol { name } => TaskTypeRef::Named { name: name.clone() },
        DataValue::Text { value } => TaskTypeRef::Named {
            name: value.clone(),
        },
        DataValue::Int { value } => TaskTypeRef::Code { value: *value },
        _ => missing_task_type(),
    }
}
