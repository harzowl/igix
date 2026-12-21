//! Loaded `AreaActivate` occupant feeds from player, actors and vehicles.

use std::collections::HashMap;

use igix_mission::StaticModelKind;

use crate::coords::{MissionOriginExt, ObjectPositionExt};
use crate::flow::AreaHuman;
use crate::systems::AiAgentState;

use super::GameplaySession;

impl GameplaySession {
    /// Publishes living humans and loaded vehicle placements to mission flow areas.
    pub(super) fn publish_area_occupants(&mut self) {
        let humans = area_humans(self);
        let vehicles = area_vehicles(self);

        self.session_flow
            .flow
            .set_area_occupants(&humans, &vehicles);
    }
}

/// Builds living player, soldier and AI positions with authored teams.
fn area_humans(session: &GameplaySession) -> Vec<AreaHuman> {
    let mut humans = Vec::new();
    let player_team = session
        .session_mission
        .mission
        .world_state
        .human_players
        .first()
        .map_or(0, |player| player.team);

    if session.session_player.player.health() > 0.0 {
        humans.push(AreaHuman {
            position: session.session_player.player.position(),
            team: player_team,
        });
    }

    let agents_by_raw = agent_raw_indices(session);
    let mut matched = Vec::new();
    let origin = session.session_mission.mission.mission_origin_engine();

    append_static_humans(session, &agents_by_raw, origin, &mut matched, &mut humans);
    append_unmatched_agents(session, &matched, &mut humans);

    humans
}

/// Maps authored soldier raw task indices to agent slots.
fn agent_raw_indices(session: &GameplaySession) -> HashMap<usize, usize> {
    session
        .state
        .dynamic_state
        .ai
        .iter()
        .enumerate()
        .filter_map(|(index, agent)| {
            agent
                .target
                .soldier_raw_task_index
                .map(|raw_task_index| (raw_task_index, index))
        })
        .collect()
}

/// Appends static placement humans, preferring live paired agent positions.
fn append_static_humans(
    session: &GameplaySession,
    agents_by_raw: &HashMap<usize, usize>,
    origin: igix_core::EnginePosition,
    matched: &mut Vec<usize>,
    humans: &mut Vec<AreaHuman>,
) {
    for record in &session.session_mission.mission.model_state.static_models {
        let Some(rig) = record.rig else {
            continue;
        };
        let Some(&agent_index) = agents_by_raw.get(&record.header.raw_task_index) else {
            humans.push(static_area_human(record, origin, rig.team));

            continue;
        };

        matched.push(agent_index);
        append_live_agent(&session.state.dynamic_state.ai[agent_index], humans);
    }
}

/// Builds one area activation human from one static placement record.
fn static_area_human(
    record: &igix_mission::StaticModelRecord,
    origin: igix_core::EnginePosition,
    team: i32,
) -> AreaHuman {
    AreaHuman {
        position: record.position.object_to_local(origin),
        team,
    }
}

/// Appends one paired agent when it is alive.
fn append_live_agent(agent: &crate::systems::AiAgent, humans: &mut Vec<AreaHuman>) {
    if agent.state == AiAgentState::Dead {
        return;
    }

    humans.push(agent_area_human(agent));
}

/// Builds one area activation human from an agent's loaded state.
fn agent_area_human(agent: &crate::systems::AiAgent) -> AreaHuman {
    AreaHuman {
        position: agent.position,
        team: agent.core.team,
    }
}

/// Appends live agents that have no authored static placement record.
fn append_unmatched_agents(
    session: &GameplaySession,
    matched: &[usize],
    humans: &mut Vec<AreaHuman>,
) {
    for (index, agent) in session.state.dynamic_state.ai.iter().enumerate() {
        if matched.contains(&index) || agent.state == AiAgentState::Dead {
            continue;
        }

        humans.push(agent_area_human(agent));
    }
}

/// Collects loaded vehicle placement positions in render-local coordinates.
fn area_vehicles(session: &GameplaySession) -> Vec<crate::player::WorldVector> {
    let origin = session.session_mission.mission.mission_origin_engine();

    session
        .session_mission
        .mission
        .model_state
        .static_models
        .iter()
        .filter(|record| {
            matches!(
                record.kind,
                StaticModelKind::Car | StaticModelKind::Heli | StaticModelKind::Plane
            )
        })
        .map(|record| record.position.object_to_local(origin))
        .collect()
}
