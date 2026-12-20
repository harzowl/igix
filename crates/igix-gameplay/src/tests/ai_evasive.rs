//! Authored AI movement speed and evasive behavior tests.

use crate::player::WorldVector;
use crate::systems::{
    AiAgent, AiAgentState, AiCombatConfig, AiEvasiveAction, AiMovementConfig, AiPerception,
    advance_evasive,
};

/// Builds one test perception snapshot.
fn sample_perception() -> AiPerception {
    AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 50.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    }
}

/// Builds an engaged agent with one target position and config.
fn engaged_agent(id: i32, target_x: f64, config: AiCombatConfig) -> AiAgent {
    let mut agent = AiAgent::new(
        id,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );

    agent.state = AiAgentState::Engage;
    agent.target_position = Some(WorldVector::new(target_x, 0.0, 0.0));
    agent.combat.config = Some(config);

    agent
}

#[test]
fn ai_movement_uses_loaded_walk_and_run_speeds() {
    let mut agent = AiAgent::new(
        1,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );
    let world = crate::player::CollisionWorld::default();

    agent.combat.movement = AiMovementConfig {
        walk_speed: 2.0,
        run_speed: 5.0,
    };
    agent.set_destination(WorldVector::new(20.0, 0.0, 0.0));
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 2.0).abs() < 1.0e-6);

    agent.position = WorldVector::new(0.0, 0.0, 0.0);
    agent.set_destination(WorldVector::new(20.0, 0.0, 0.0));
    agent.move_run = true;
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 5.0).abs() < 1.0e-6);
}

#[test]
fn ai_evasive_lie_down_and_side_roll_respect_distance() {
    let config = AiCombatConfig {
        combat_movement_delay_seconds: 0.5,
        combat_lie_down_min_distance_metres: 5.0,
        evasive_action_probability: 1.0,
        evasive_stand_roll_lie_down_probability: 1.0,
        evasive_kneel_roll_lie_down_probability: 0.0,
        evasive_stand_roll_side_probability: 0.0,
        evasive_kneel_roll_side_probability: 0.0,
        ..AiCombatConfig::default()
    };
    let mut far = engaged_agent(2, 10.0, config);

    assert_eq!(
        advance_evasive(&mut far),
        Some(AiEvasiveAction::StandLieDown)
    );
    assert!(far.combat.evasive_ticks_remaining > 0);
    assert_eq!(advance_evasive(&mut far), None);

    let mut close = engaged_agent(2, 2.0, config);

    assert_eq!(
        advance_evasive(&mut close),
        Some(AiEvasiveAction::StandSideRoll)
    );
    assert_ne!(close.combat.evasive_direction, 0);
}

#[test]
fn ai_evasive_disabled_probability_does_not_trigger() {
    let config = AiCombatConfig {
        evasive_action_probability: 0.0,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(2, 10.0, config);

    assert_eq!(advance_evasive(&mut agent), None);
    assert_eq!(agent.combat.evasive_action, AiEvasiveAction::None);
}
