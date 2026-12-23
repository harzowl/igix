//! Mission AI agent construction with authored weapon and config wiring.

use std::collections::HashMap;

use igix_core::EnginePosition;
use igix_mission::{GunRecord, HumanAiRecord, MissionData, StaticModelRecord, TaskTree};

use crate::coords::MissionOriginExt;
use crate::coords::ObjectPositionExt;
use crate::definitions::GameplayDefinitions;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;
use crate::systems::ai::AiAgentScript;
use crate::systems::ai_types::AiPerceptionViews;
use crate::systems::{AiAgent, AiCombatConfig, AiMovementConfig, AiPerception};

/// Builds AI agents from authored soldier placements, guns and AI config.
pub(super) fn mission_ai_agents(
    mission: &MissionData,
    _spawn: WorldVector,
    _spawn_yaw: f64,
    definitions: &GameplayDefinitions,
    difficulty: &str,
) -> Result<Vec<AiAgent>, GameplayError> {
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let origin = mission.mission_origin_engine();
    let static_models: HashMap<usize, &StaticModelRecord> = mission
        .model_state
        .static_models
        .iter()
        .map(|record| (record.header.raw_task_index, record))
        .collect();
    let guns = gun_map(mission);
    let movement = movement_config(definitions);
    let mut agents = Vec::with_capacity(mission.model_state.human_ai.len());

    for (index, record) in mission.model_state.human_ai.iter().enumerate() {
        let soldier = soldier_for_ai(mission, &tree, &static_models, record.header.raw_task_index)
            .ok_or_else(|| unpaired_human_ai_error(record))?;
        let mut agent = agent_from_soldier(
            index,
            record.header.task_id,
            soldier,
            origin,
            record.graph_id,
        );
        let gun = primary_gun_for_soldier(&tree, soldier, &guns);
        let weapon = gun.and_then(|gun| resolve_weapon(definitions, gun));

        if let Some(weapon) = weapon {
            apply_weapon_state(&mut agent, weapon);
        }

        agent.combat.movement = movement;
        configure_agent(&mut agent, record, &tree, mission, definitions, difficulty);
        agents.push(agent);
    }

    Ok(agents)
}

/// Builds the fail-closed error for a HumanAI task without an authored soldier parent.
fn unpaired_human_ai_error(record: &HumanAiRecord) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        "missions/objects.qvm",
        format!(
            "HumanAI task {} has no authored soldier placement parent",
            record.header.task_id
        ),
    )
}

/// Binds one loaded weapon's magazine capacity and reload duration to an AI agent.
fn apply_weapon_state(agent: &mut AiAgent, weapon: &crate::definitions::WeaponDefinition) {
    let capacity = weapon.ballistics.rounds_per_clip.max(0);
    let reload_ticks = (f64::from(weapon.ballistics.reload_time.max(0.0)) * 30.0)
        .ceil()
        .max(0.0) as i32;

    agent.combat.weapon_state.weapon_id = Some(weapon.identity.weapon_id);
    agent.combat.weapon_state.clip_capacity = capacity;
    agent.combat.weapon_state.clip_remaining = capacity;
    agent.combat.weapon_state.reload_duration_ticks = reload_ticks;
}

/// Applies authored AI config and generator state to one agent.
fn configure_agent(
    agent: &mut AiAgent,
    record: &HumanAiRecord,
    tree: &TaskTree,
    mission: &MissionData,
    definitions: &GameplayDefinitions,
    difficulty: &str,
) {
    if let Some(profile) = definitions.ai_configs.profile(&record.ai_type, difficulty) {
        agent.combat.weapon_state.config = Some(AiCombatConfig::from_profile(profile));
    }

    if tree.has_ancestor_type(
        &mission.world_state.raw_tasks,
        record.header.raw_task_index,
        "GuardGenerator",
    ) {
        agent.state = crate::systems::AiAgentState::Dead;
    }
}

/// Derives walk and run speeds from loaded locomotion root motion.
fn movement_config(definitions: &GameplayDefinitions) -> AiMovementConfig {
    let scale = f64::from(definitions.player.general.movement_scale);

    AiMovementConfig {
        walk_speed: definitions.locomotion.walk.forward.forward * scale,
        run_speed: definitions.locomotion.run.forward.forward * scale,
    }
}

/// Indexes mission gun child tasks by raw task index.
pub(super) fn gun_map(mission: &MissionData) -> HashMap<usize, &GunRecord> {
    mission
        .model_state
        .guns
        .iter()
        .map(|record| (record.header.raw_task_index, record))
        .collect()
}

/// Builds one agent from authored soldier placement fields.
fn agent_from_soldier(
    index: usize,
    ai_task_id: i32,
    soldier: &StaticModelRecord,
    origin: EnginePosition,
    graph_id: i32,
) -> AiAgent {
    let local = soldier.position.object_to_local(origin);
    let team = soldier.rig.map_or(1, |rig| rig.team);
    let yaw = authored_yaw_degrees(soldier.orientation.third);

    let core = crate::systems::ai::AiAgentCore::new(index as i32 + 1, team, yaw)
        .ai_task_id(ai_task_id)
        .graph_id(graph_id)
        .build();
    let target = crate::systems::ai::AiAgentTarget::builder()
        .soldier_task_id(soldier.header.task_id)
        .soldier_raw_task_index(soldier.header.raw_task_index)
        .build();

    AiAgent::new(core, local, default_perception())
        .target(target)
        .script(script_perception_views())
        .build()
}

/// Builds script state carrying the recovered default primary/secondary view cones.
fn script_perception_views() -> AiAgentScript {
    let mut script = AiAgentScript::default();

    script.perception_views = Some(AiPerceptionViews::default());

    script
}

/// Returns the default perception limits before script overrides apply.
///
/// Primary yaw/pitch/range come from `InitializeHumanAiState`; hearing uses
/// the recovered 60 m HumanAIConfigItem default. The firing alignment cone
/// starts from the recovered primary horizontal view half-angle.
fn default_perception() -> AiPerception {
    let views = AiPerceptionViews::default();

    AiPerception {
        cone_half_angle_degrees: views.primary.yaw_half_angle_degrees,
        sight_range: views.primary.normal_range,
        hearing_range: 60.0,
        aim_tolerance_degrees: views.primary.yaw_half_angle_degrees,
    }
}

/// Converts an authored raw heading into the agent yaw convention.
///
/// Character models face local `-Z`, so raw gamma zero faces engine `-Z` and
/// the gameplay forward convention `(sin yaw, cos yaw)` maps to `gamma + pi`.
#[must_use]
pub(crate) fn authored_yaw_degrees(raw_gamma: f32) -> f64 {
    f64::from(raw_gamma).to_degrees() + 180.0
}

/// Finds the authored soldier parent of one HumanAI task.
fn soldier_for_ai<'a>(
    mission: &MissionData,
    tree: &TaskTree,
    static_models: &'a HashMap<usize, &'a StaticModelRecord>,
    ai_raw_index: usize,
) -> Option<&'a StaticModelRecord> {
    let mut cursor = tree.parent(ai_raw_index);

    while let Some(parent) = cursor {
        if let Some(record) = static_models.get(&parent)
            && record.rig.is_some()
        {
            return Some(record);
        }

        cursor = mission
            .world_state
            .raw_tasks
            .get(parent)
            .and_then(|_| tree.parent(parent));
    }

    None
}

/// Finds the primary slot gun task attached to one soldier.
fn primary_gun_for_soldier<'a>(
    tree: &TaskTree,
    soldier: &StaticModelRecord,
    guns: &'a HashMap<usize, &'a GunRecord>,
) -> Option<&'a GunRecord> {
    tree.find_primary_gun(soldier.header.raw_task_index, guns)
}

/// Resolves one authored gun weapon script id into a loaded weapon definition.
fn resolve_weapon<'a>(
    definitions: &'a GameplayDefinitions,
    gun: &GunRecord,
) -> Option<&'a crate::definitions::WeaponDefinition> {
    definitions.weapons.iter().find(|weapon| {
        weapon
            .identity
            .script_constant
            .eq_ignore_ascii_case(&gun.weapon_id)
    })
}

#[cfg(test)]
mod tests {
    use super::authored_yaw_degrees;

    #[test]
    fn authored_gamma_maps_to_negative_z_forward_heading() {
        assert!((authored_yaw_degrees(0.0) - 180.0).abs() < 1.0e-6);
        assert!((authored_yaw_degrees(std::f32::consts::FRAC_PI_2) - 270.0).abs() < 1.0e-4);
    }
}
