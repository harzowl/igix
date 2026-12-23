//! Shared weapon core field reader for seed and final config callbacks.

use crate::error::GameplayError;
use crate::value::DataValue;

use super::reader::ArgumentReader;
use super::script::ScriptCall;
use super::types::TaskTypeRef;
use super::weapon_model::{WeaponAnimations, WeaponDefinition};

impl WeaponDefinition {
    /// Parses one `DefineWeaponType` baseline seed callback.
    pub(crate) fn from_seed_call(call: &ScriptCall) -> Result<Self, GameplayError> {
        let values = call.values();

        if values.len() < 48 {
            return Err(GameplayError::malformed(
                &call.script,
                call.pc,
                format!(
                    "DefineWeaponType expects at least 48 arguments, found {}",
                    values.len()
                ),
            ));
        }

        let mut reader = call.reader("DefineWeaponType", 0);
        let mut seed = Self::read_core(&mut reader)?;

        seed.projectile_task_type = reader.task_type("Projectile Task Type")?;

        if values.len() > 48 {
            seed.weapon_task_type = optional_task_type(&values[48]);
        }

        seed.presentation.selectable_when_empty = true;
        seed.presentation.seed_script = call.script.clone();
        seed.scripting.raw_fields = values[..48].to_vec();
        seed.scripting.trailing = values[48..].to_vec();

        Ok(seed)
    }

    /// Reads the shared core weapon fields from token zero through detection range.
    pub(crate) fn read_core(reader: &mut ArgumentReader<'_>) -> Result<Self, GameplayError> {
        let mut weapon = blank_weapon();

        read_identity(reader, &mut weapon)?;
        read_ballistics(reader, &mut weapon)?;
        read_presentation(reader, &mut weapon)?;

        Ok(weapon)
    }
}

/// Creates a placeholder weapon record filled by ordered core readers.
fn blank_weapon() -> WeaponDefinition {
    WeaponDefinition {
        identity: blank_identity(),
        ballistics: blank_ballistics(),
        presentation: crate::definitions::weapon_model::WeaponPresentation {
            type_of_weapon: String::new(),
            effective_range: 0.0,
            weapon_users: String::new(),
            weapon_length: 0,
            barrel_length: 0,
            gun_model: String::new(),
            casing_model: String::new(),
            fire_sound: String::new(),
            fire_sound_loop_end: String::new(),
            selectable_when_empty: true,
            extras: Vec::new(),
            seed_script: String::new(),
        },
        animations: empty_animations(),
        ai_detection_event_range: DataValue::Unit,
        projectile_task_type: missing_task_type(),
        weapon_task_type: missing_task_type(),
        scripting: crate::definitions::weapon_model::WeaponScripting::default(),
    }
}

/// Creates zeroed weapon identity fields for placeholder records.
fn blank_identity() -> crate::definitions::weapon_model::WeaponIdentity {
    crate::definitions::weapon_model::WeaponIdentity {
        weapon_id: 0,
        script_constant: String::new(),
        name: String::new(),
        manufacturer: String::new(),
        description: String::new(),
        weapon_type: 0,
        sight_display_type: crate::definitions::SightDisplayType::None,
        ammo_display_type: crate::definitions::AmmoDisplayType::None,
        mass_grams: 0,
        calibre_id: 0,
        damage_factor: 0.0,
        penetration_power: 0.0,
    }
}

/// Creates zeroed weapon ballistics fields for placeholder records.
fn blank_ballistics() -> crate::definitions::weapon_model::WeaponBallistics {
    crate::definitions::weapon_model::WeaponBallistics {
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
    }
}

/// Creates zeroed animation clip ids for placeholder records.
fn empty_animations() -> WeaponAnimations {
    WeaponAnimations {
        core: crate::definitions::weapon_model::WeaponAnimationsCore {
            stand: 0,
            moving: 0,
            reload: 0,
        },
        fire: crate::definitions::weapon_model::WeaponAnimationsFire {
            fire_primary: 0,
            fire_secondary: 0,
            fire_tertiary: 0,
        },
        upper: crate::definitions::weapon_model::WeaponAnimationsUpper {
            upper_stand: 0,
            upper_walk: 0,
            upper_crouch: 0,
            upper_crouch_run: 0,
            upper_run: 0,
            upper_fire: 0,
            upper_reload: 0,
        },
    }
}

/// Reads weapon identity fields from tokens zero through seven.
fn read_identity(
    reader: &mut ArgumentReader<'_>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.identity.weapon_id = reader.int("Weapon ID")?;
    weapon.identity.script_constant = reader.text("Script ID")?;
    weapon.identity.name = reader.text("Name")?;
    weapon.identity.manufacturer = reader.text("Manufacturer")?;
    weapon.identity.description = reader.text("Description")?;
    weapon.identity.weapon_type = reader.resolved_int("Weapon Type")?;

    let sight_code = reader.resolved_int("Sight Display Type")?;

    weapon.identity.sight_display_type =
        crate::definitions::SightDisplayType::from_code(sight_code).ok_or_else(|| {
            reader.invalid_choice(
                "Sight Display Type",
                "SIGHTDISPLAYTYPE_NONE or SIGHTDISPLAYTYPE_CROSSHAIR",
                sight_code,
            )
        })?;

    let ammo_code = reader.resolved_int("Ammo Display Type")?;

    weapon.identity.ammo_display_type = crate::definitions::AmmoDisplayType::from_code(ammo_code)
        .ok_or_else(|| {
        reader.invalid_choice(
            "Ammo Display Type",
            "AMMODISPLAYTYPE_NONE through AMMODISPLAYTYPE_GRENADE",
            ammo_code,
        )
    })?;

    Ok(())
}

/// Reads ballistics, cadence, spread and recoil fields from tokens 8..24.
fn read_ballistics(
    reader: &mut ArgumentReader<'_>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.identity.mass_grams = reader.int("Mass of Weapon (grams)")?;
    weapon.identity.calibre_id = reader.int("Calibre ID")?;
    weapon.identity.damage_factor = reader.float("Damage Factor")?;
    weapon.identity.penetration_power = reader.float("Penetration Power")?;
    weapon.ballistics.reload_time = reader.float("Reload Time")?;
    weapon.ballistics.muzzle_velocity = reader.float("Muzzle Velocity")?;
    weapon.ballistics.bullets_per_round = reader.int("Bullets/Round")?;
    weapon.ballistics.rounds_per_minute = reader.int("Rounds/Minute")?;
    weapon.ballistics.rounds_per_clip = reader.int("Rounds/Clip")?;
    weapon.ballistics.max_rounds_per_burst = reader.int("Maximum Rounds/Burst")?;
    weapon.ballistics.min_random_spread = reader.float("Minimum random spread")?;
    weapon.ballistics.max_random_spread = reader.float("Maximum random spread")?;
    weapon.ballistics.fixed_view_change_x = reader.float("Fixed view change X")?;
    weapon.ballistics.fixed_view_change_z = reader.float("Fixed view change Z")?;
    weapon.ballistics.random_view_change_x = reader.float("Random view change X")?;
    weapon.ballistics.random_view_change_z = reader.float("Random view change Z")?;

    Ok(())
}

/// Reads presentation, model, animation and sound fields from tokens 25..46.
fn read_presentation(
    reader: &mut ArgumentReader<'_>,
    weapon: &mut WeaponDefinition,
) -> Result<(), GameplayError> {
    weapon.presentation.type_of_weapon = reader.text("Type of weapon")?;
    weapon.presentation.effective_range = reader.float("Effective Range of Weapon")?;
    weapon.presentation.weapon_users = reader.text("Weapon Users")?;
    weapon.presentation.weapon_length = reader.int("Weapon Length")?;
    weapon.presentation.barrel_length = reader.int("Barrel Length")?;
    weapon.presentation.gun_model = reader.text("Gun Model")?;
    weapon.presentation.casing_model = reader.text("Casing Model")?;
    weapon.animations = read_animations(reader)?;
    weapon.presentation.fire_sound = reader.text("Fire Sound Loop/Single Sample")?;
    weapon.presentation.fire_sound_loop_end = reader.text("Fire Sound Loop End Sample")?;
    weapon.ai_detection_event_range = reader.raw("AI Detection Event Range")?;

    Ok(())
}

/// Reads the 13 ordered weapon animation clip ids.
///
/// The authored token order places `ReloadAnim` after the three `FireAnim`
/// clips; decoding must preserve that order rather than grouping the core
/// clips together.
fn read_animations(reader: &mut ArgumentReader<'_>) -> Result<WeaponAnimations, GameplayError> {
    let stand = read_clip(reader, "StandAnim")?;
    let moving = read_clip(reader, "MoveAnim")?;
    let fire_primary = read_clip(reader, "FireAnim1")?;
    let fire_secondary = read_clip(reader, "FireAnim2")?;
    let fire_tertiary = read_clip(reader, "FireAnim3")?;
    let reload = read_clip(reader, "ReloadAnim")?;

    Ok(WeaponAnimations {
        core: crate::definitions::weapon_model::WeaponAnimationsCore {
            stand,
            moving,
            reload,
        },
        fire: crate::definitions::weapon_model::WeaponAnimationsFire {
            fire_primary,
            fire_secondary,
            fire_tertiary,
        },
        upper: crate::definitions::weapon_model::WeaponAnimationsUpper {
            upper_stand: read_clip(reader, "UpperBodyStandAnim")?,
            upper_walk: read_clip(reader, "UpperBodyWalkAnim")?,
            upper_crouch: read_clip(reader, "UpperBodyCrouchAnim")?,
            upper_crouch_run: read_clip(reader, "UpperBodyCrouchRunAnim")?,
            upper_run: read_clip(reader, "UpperBodyRunAnim")?,
            upper_fire: read_clip(reader, "UpperBodyFireAnim")?,
            upper_reload: read_clip(reader, "UpperBodyReloadAnim")?,
        },
    })
}

/// Reads one animation clip id, allowing only -1 (unset) or non-negative ids.
fn read_clip(reader: &mut ArgumentReader<'_>, field: &str) -> Result<i32, GameplayError> {
    let clip = reader.int(field)?;

    if clip < -1 {
        return Err(reader.invalid_choice(field, "-1 or a non-negative clip id", clip));
    }

    Ok(clip)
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
