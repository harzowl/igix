//! Loaded `AreaActivate` occupant feeds from player, actors and vehicles.

use std::collections::HashMap;

use igix_mission::StaticModelKind;

use crate::coords::{mission_origin_engine, object_to_local};
use crate::flow::AreaHuman;
use crate::systems::AiAgentState;

use super::GameplaySession;

impl GameplaySession {
    /// Publishes living humans and loaded vehicle placements to mission flow areas.
    pub(super) fn publish_area_occupants(&mut self) {
        let humans = area_humans(self);
        let vehicles = area_vehicles(self);

        self.flow.set_area_occupants(&humans, &vehicles);
    }
}

/// Builds living player, soldier and AI positions with authored teams.
fn area_humans(session: &GameplaySession) -> Vec<AreaHuman> {
    let mut humans = Vec::new();
    let player_team = session
        .mission
        .human_players
        .first()
        .map_or(0, |player| player.team);

    if session.player.health() > 0.0 {
        humans.push(AreaHuman {
            position: session.player.position(),
            team: player_team,
        });
    }

    let agents_by_raw = agent_raw_indices(session);
    let mut matched = Vec::new();
    let origin = mission_origin_engine(&session.mission);

    append_static_humans(session, &agents_by_raw, origin, &mut matched, &mut humans);
    append_unmatched_agents(session, &matched, &mut humans);

    humans
}

/// Maps authored soldier raw task indices to agent slots.
fn agent_raw_indices(session: &GameplaySession) -> HashMap<usize, usize> {
    session
        .ai
        .iter()
        .enumerate()
        .filter_map(|(index, agent)| {
            agent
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
    for record in &session.mission.static_models {
        let Some(rig) = record.rig else {
            continue;
        };
        let Some(&agent_index) = agents_by_raw.get(&record.header.raw_task_index) else {
            humans.push(AreaHuman {
                position: object_to_local(record.position, origin),
                team: rig.team,
            });
            continue;
        };

        matched.push(agent_index);
        append_live_agent(&session.ai[agent_index], humans);
    }
}

/// Appends one paired agent when it is alive.
fn append_live_agent(agent: &crate::systems::AiAgent, humans: &mut Vec<AreaHuman>) {
    if agent.state == AiAgentState::Dead {
        return;
    }

    humans.push(AreaHuman {
        position: agent.position,
        team: agent.team,
    });
}

/// Appends live agents that have no authored static placement record.
fn append_unmatched_agents(
    session: &GameplaySession,
    matched: &[usize],
    humans: &mut Vec<AreaHuman>,
) {
    for (index, agent) in session.ai.iter().enumerate() {
        if matched.contains(&index) || agent.state == AiAgentState::Dead {
            continue;
        }

        humans.push(AreaHuman {
            position: agent.position,
            team: agent.team,
        });
    }
}

/// Collects loaded vehicle placement positions in render-local coordinates.
fn area_vehicles(session: &GameplaySession) -> Vec<crate::player::WorldVector> {
    let origin = mission_origin_engine(&session.mission);

    session
        .mission
        .static_models
        .iter()
        .filter(|record| {
            matches!(
                record.kind,
                StaticModelKind::Car | StaticModelKind::Heli | StaticModelKind::Plane
            )
        })
        .map(|record| object_to_local(record.position, origin))
        .collect()
}
