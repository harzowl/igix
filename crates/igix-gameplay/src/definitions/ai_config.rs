//! Typed AI type and difficulty configuration from `common/ai/settings.qvm`.

use std::collections::HashMap;

use igix_assets::{AssetErrorKind, DataRoot};
use igix_mission::{RawTask, ScriptTaskCatalog, TaskType};
use igix_qvm::Value;

use crate::error::{GameplayError, GameplayErrorKind};

/// Logical path of the generic shipped AI configuration task script.
const AI_CONFIG_SCRIPT: &str = "common/ai/settings.qvm";

/// One `HumanAIConfigItem` profile for an AI type and difficulty pair.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiConfigProfile {
    /// Authored AI type token such as `AITYPE_PATROL_AK`.
    pub ai_type: String,

    /// Authored difficulty token such as `GD_2`.
    pub difficulty: String,

    /// Authored Outgoing damage scale factor.
    pub damage_scale: f32,

    /// Authored Recoil threshold probability.
    pub recoil_threshold: f32,

    /// Authored Combat initial movement delay in seconds.
    pub combat_initial_movement_delay_seconds: f32,

    /// Authored Combat movement delay in seconds.
    pub combat_movement_delay_seconds: f32,

    /// Authored Combat targeting timeout in seconds.
    pub combat_targeting_timeout_seconds: f32,

    /// Authored Combat tracking distance in metres.
    pub combat_tracking_distance_metres: f32,

    /// Authored Combat lie-down minimum distance in metres.
    pub combat_lie_down_min_distance_metres: f32,

    /// Authored Evasive action probability.
    pub evasive_action_probability: f32,

    /// Authored Evasive stand roll/lie-down probability.
    pub evasive_stand_roll_lie_down_probability: f32,

    /// Authored Evasive kneel roll/lie-down probability.
    pub evasive_kneel_roll_lie_down_probability: f32,

    /// Authored Evasive stand roll side probability.
    pub evasive_stand_roll_side_probability: f32,

    /// Authored Evasive kneel roll side probability.
    pub evasive_kneel_roll_side_probability: f32,

    /// Authored Hit probability at minimum weapon range.
    pub firing_hit_probability_min_range: f32,

    /// Authored Hit probability at maximum weapon range.
    pub firing_hit_probability_max_range: f32,

    /// Authored Maximum rounds per firing sequence.
    pub firing_max_rounds_per_sequence: i32,

    /// Authored Firing aim precision factor.
    pub firing_aim_precision: f32,

    /// Authored Firing minimum clip percentage.
    pub firing_min_clip_percentage: f32,

    /// Authored Firing random clip percentage.
    pub firing_random_clip_percentage: f32,

    /// Authored Firing minimum sequence delay in seconds.
    pub firing_minimum_delay_seconds: f32,

    /// Authored Firing random sequence delay in seconds.
    pub firing_random_delay_seconds: f32,

    /// Authored Firing minimum shot delay in seconds.
    pub firing_minimum_shot_delay_seconds: f32,

    /// Authored Firing random shot delay in seconds.
    pub firing_random_shot_delay_seconds: f32,

    /// Authored Grenade throw probability.
    pub grenade_throw_probability: f32,

    /// Authored Grenade throw-when-reload probability.
    pub grenade_throw_when_reload_probability: f32,

    /// Authored Grenade minimum distance in metres.
    pub grenade_min_distance_metres: f32,

    /// Authored Grenade maximum distance in metres.
    pub grenade_max_distance_metres: f32,

    /// Authored Grenade minimum fly time in seconds.
    pub grenade_min_fly_time_seconds: f32,

    /// Authored Grenade random fly time in seconds.
    pub grenade_random_fly_time_seconds: f32,

    /// Authored Grenade minimum explode time in seconds.
    pub grenade_min_explode_time_seconds: f32,

    /// Authored Grenade random explode time in seconds.
    pub grenade_random_explode_time_seconds: f32,

    /// Authored Close-combat hit probability.
    pub close_combat_hit_probability: f32,

    /// Authored Close-combat damage amount.
    pub close_combat_damage: f32,
}

/// All loaded AI type and difficulty profiles in script order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiConfigCatalog {
    /// Profile entries keyed by authored AI type and difficulty.
    pub profiles: Vec<AiConfigProfile>,
}

impl AiConfigCatalog {
    /// Looks up one profile by case-insensitive AI type and difficulty token.
    #[must_use]
    pub fn profile(&self, ai_type: &str, difficulty: &str) -> Option<&AiConfigProfile> {
        self.profiles.iter().find(|profile| {
            profile.ai_type.eq_ignore_ascii_case(ai_type)
                && profile.difficulty.eq_ignore_ascii_case(difficulty)
        })
    }

    /// Projects every `HumanAIConfigItem` task record fail-closed.
    fn from_task_catalog(catalog: &ScriptTaskCatalog) -> Result<Self, GameplayError> {
        let declaration = catalog
            .declarations
            .iter()
            .find(|declaration| {
                TaskType::from_name(&declaration.type_name) == Some(TaskType::HumanAIConfigItem)
            })
            .ok_or_else(|| declaration_error("missing HumanAIConfigItem declaration"))?;
        let fields: HashMap<&str, usize> = declaration
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| (field.name.as_str(), index))
            .collect();
        let mut profiles = Vec::new();

        for task in &catalog.raw_tasks {
            if TaskType::from_name(&task.type_name) == Some(TaskType::HumanAIConfig) {
                continue;
            }

            if TaskType::from_name(&task.type_name) != Some(TaskType::HumanAIConfigItem) {
                return Err(GameplayError::at(
                    GameplayErrorKind::MalformedCallback,
                    &task.script,
                    task.pc,
                    format!("unexpected AI settings task type '{}'", task.type_name),
                ));
            }

            let profile = read_profile(task, &fields)?;
            ensure_unique(&profiles, &profile, task)?;
            profiles.push(profile);
        }

        if profiles.is_empty() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::MalformedCallback,
                AI_CONFIG_SCRIPT,
                "HumanAIConfigItem declaration has no task records",
            ));
        }

        Ok(Self { profiles })
    }
}

impl AiConfigCatalog {
    /// Loads optional AI configuration; missing synthetic settings stay empty.
    pub fn load(root: &DataRoot) -> Result<Self, GameplayError> {
        let missing = root
            .read_relative(AI_CONFIG_SCRIPT)
            .err()
            .is_some_and(|error| error.kind() == AssetErrorKind::MissingFile);

        if missing {
            return Ok(Self::default());
        }

        let catalog = igix_mission::ScriptTaskCatalog::builder()
            .root(root)
            .logical_path(AI_CONFIG_SCRIPT)
            .build()
            .map_err(|error| GameplayError::from_mission(&error))?;

        Self::from_task_catalog(&catalog)
    }
}

/// Reads one profile entry from a typed raw task and its declaration map.
fn read_profile(
    task: &RawTask,
    fields: &HashMap<&str, usize>,
) -> Result<AiConfigProfile, GameplayError> {
    let mut profile = AiConfigProfile {
        ai_type: read_text(task, fields, "AI Type")?,
        difficulty: read_text(task, fields, "Difficulty")?,
        ..AiConfigProfile::default()
    };

    fill_combat_base(&mut profile, task, fields)?;
    fill_evasion(&mut profile, task, fields)?;
    fill_firing(&mut profile, task, fields)?;
    fill_secondary_combat(&mut profile, task, fields)?;

    Ok(profile)
}

/// Fills damage, timing, tracking and distance base fields.
fn fill_combat_base(
    profile: &mut AiConfigProfile,
    task: &RawTask,
    fields: &HashMap<&str, usize>,
) -> Result<(), GameplayError> {
    profile.damage_scale = read_f32(task, fields, "Damage scale")?;
    profile.recoil_threshold = read_f32(task, fields, "Recoil threshold")?;
    profile.combat_initial_movement_delay_seconds =
        read_f32(task, fields, "Combat initial movement delay (in seconds)")?;
    profile.combat_movement_delay_seconds =
        read_f32(task, fields, "Combat movement delay (in seconds)")?;
    profile.combat_targeting_timeout_seconds =
        read_f32(task, fields, "Combat targeting timeout (in seconds)")?;
    profile.combat_tracking_distance_metres =
        read_f32(task, fields, "Combat tracking distance (in meters)")?;
    profile.combat_lie_down_min_distance_metres =
        read_f32(task, fields, "Combat liedown mim distance (in meters)")?;

    Ok(())
}

/// Fills evasive maneuver probability fields.
fn fill_evasion(
    profile: &mut AiConfigProfile,
    task: &RawTask,
    fields: &HashMap<&str, usize>,
) -> Result<(), GameplayError> {
    profile.evasive_action_probability =
        read_f32(task, fields, "Combat evasive action probability")?;
    profile.evasive_stand_roll_lie_down_probability = read_f32(
        task,
        fields,
        "Combat evasive stand roll / liedown probability",
    )?;
    profile.evasive_kneel_roll_lie_down_probability = read_f32(
        task,
        fields,
        "Combat evasive kneel roll / liedown probability",
    )?;
    profile.evasive_stand_roll_side_probability =
        read_f32(task, fields, "Combat evasive stand roll side probability")?;
    profile.evasive_kneel_roll_side_probability =
        read_f32(task, fields, "Combat evasive kneel roll side probability")?;

    Ok(())
}

/// Fills firing accuracy, cadence and clip percentage fields.
fn fill_firing(
    profile: &mut AiConfigProfile,
    task: &RawTask,
    fields: &HashMap<&str, usize>,
) -> Result<(), GameplayError> {
    profile.firing_hit_probability_min_range = read_f32(
        task,
        fields,
        "Combat firing hit probability at minimum range",
    )?;
    profile.firing_hit_probability_max_range = read_f32(
        task,
        fields,
        "Combat firing hit probability at maximum range",
    )?;
    profile.firing_max_rounds_per_sequence = read_i32(
        task,
        fields,
        "Combat Firing Max Number Of Rounds per sequence",
    )?;
    profile.firing_aim_precision = read_f32(task, fields, "Combat firing Aim precision")?;
    profile.firing_min_clip_percentage =
        read_f32(task, fields, "Combat firing minimum clip percentage")?;
    profile.firing_random_clip_percentage =
        read_f32(task, fields, "Combat firing random clip percentage")?;
    profile.firing_minimum_delay_seconds =
        read_f32(task, fields, "Combat firing minimum delay (in seconds)")?;
    profile.firing_random_delay_seconds =
        read_f32(task, fields, "Combat firing random delay (in seconds)")?;
    profile.firing_minimum_shot_delay_seconds = read_f32(
        task,
        fields,
        "Combat firing minimum shot delay (in seconds)",
    )?;
    profile.firing_random_shot_delay_seconds =
        read_f32(task, fields, "Combat firing random shot delay (in seconds)")?;

    Ok(())
}

/// Fills grenade and close-combat authored fields.
fn fill_secondary_combat(
    profile: &mut AiConfigProfile,
    task: &RawTask,
    fields: &HashMap<&str, usize>,
) -> Result<(), GameplayError> {
    profile.grenade_throw_probability = read_f32(task, fields, "Combat grenade throw probability")?;
    profile.grenade_throw_when_reload_probability =
        read_f32(task, fields, "Combat grenade throw when reload probability")?;
    profile.grenade_min_distance_metres =
        read_f32(task, fields, "Combat grenade minimum distance (in meters)")?;
    profile.grenade_max_distance_metres =
        read_f32(task, fields, "Combat grenade maximum distance (in meters)")?;
    profile.grenade_min_fly_time_seconds =
        read_f32(task, fields, "Combat grenade minimum fly time (in seconds)")?;
    profile.grenade_random_fly_time_seconds =
        read_f32(task, fields, "Combat grenade random fly time (in seconds)")?;
    profile.grenade_min_explode_time_seconds = read_f32(
        task,
        fields,
        "Combat grenade minimum explode time (in seconds)",
    )?;
    profile.grenade_random_explode_time_seconds = read_f32(
        task,
        fields,
        "Combat grenade random explode time (in seconds)",
    )?;
    profile.close_combat_hit_probability = read_f32(task, fields, "Close Combat hit probability")?;
    profile.close_combat_damage = read_f32(task, fields, "Close Combat damage")?;

    Ok(())
}

/// Rejects duplicate AI type and difficulty profiles.
fn ensure_unique(
    profiles: &[AiConfigProfile],
    profile: &AiConfigProfile,
    task: &RawTask,
) -> Result<(), GameplayError> {
    let duplicate = profiles.iter().any(|existing| {
        existing.ai_type.eq_ignore_ascii_case(&profile.ai_type)
            && existing
                .difficulty
                .eq_ignore_ascii_case(&profile.difficulty)
    });

    if duplicate {
        return Err(GameplayError::at(
            GameplayErrorKind::DuplicateDefinition,
            &task.script,
            task.pc,
            format!(
                "duplicate AI profile '{}' for difficulty '{}'",
                profile.ai_type, profile.difficulty
            ),
        ));
    }

    Ok(())
}

/// Locates one declared field index and its raw task value.
fn field_value<'a>(
    task: &'a RawTask,
    fields: &HashMap<&str, usize>,
    name: &str,
) -> Result<&'a Value, GameplayError> {
    let index = *fields.get(name).ok_or_else(|| {
        GameplayError::at(
            GameplayErrorKind::InvalidDeclaration,
            &task.script,
            task.pc,
            format!("HumanAIConfigItem declaration is missing field '{name}'"),
        )
    })?;

    task.arguments.get(index + 3).ok_or_else(|| {
        GameplayError::at(
            GameplayErrorKind::MalformedCallback,
            &task.script,
            task.pc,
            format!("HumanAIConfigItem record is missing field '{name}'"),
        )
    })
}

/// Reads one string profile field.
fn read_text(
    task: &RawTask,
    fields: &HashMap<&str, usize>,
    name: &str,
) -> Result<String, GameplayError> {
    match field_value(task, fields, name)? {
        Value::String { text } => Ok(text.trim().to_owned()),
        other => Err(type_error(task, name, "string", other)),
    }
}

/// Reads one float profile field, accepting integer literals as real values.
fn read_f32(
    task: &RawTask,
    fields: &HashMap<&str, usize>,
    name: &str,
) -> Result<f32, GameplayError> {
    match field_value(task, fields, name)? {
        Value::Float { value } if value.is_finite() => Ok(*value),
        Value::Int { value } => Ok(*value as f32),
        other => Err(type_error(task, name, "finite number", other)),
    }
}

/// Reads one integer profile field.
fn read_i32(
    task: &RawTask,
    fields: &HashMap<&str, usize>,
    name: &str,
) -> Result<i32, GameplayError> {
    match field_value(task, fields, name)? {
        Value::Int { value } => Ok(*value),
        other => Err(type_error(task, name, "int", other)),
    }
}

/// Builds a typed field mismatch error.
fn type_error(task: &RawTask, name: &str, expected: &str, actual: &Value) -> GameplayError {
    GameplayError::at(
        GameplayErrorKind::InvalidValue,
        &task.script,
        task.pc,
        format!(
            "HumanAIConfigItem.{name}: expected {expected}, found {}",
            actual.kind_name()
        ),
    )
}

/// Builds a declaration error for missing AI configuration metadata.
fn declaration_error(reason: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidDeclaration,
        AI_CONFIG_SCRIPT,
        reason,
    )
}
