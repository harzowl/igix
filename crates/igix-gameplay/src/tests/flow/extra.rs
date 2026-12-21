//! Command-driven mission flow edge tests.

use super::*;

#[test]
fn flow_commands_fire_on_container_edges_and_use_game_frequency() {
    let mut runtime = command_runtime();

    assert_eq!(
        runtime.symbol("GAME_FREQUENCY"),
        Some(Scalar::Int { value: 30 })
    );
    runtime.step().expect("tick 1");

    assert_eq!(runtime.tick(), 1);
    assert!(runtime.player_input_enabled());
    assert!(runtime.menu_enabled());
    assert!(runtime.music_enabled());

    runtime.step().expect("tick 2");
    assert!(!runtime.player_input_enabled());
    assert!(!runtime.menu_enabled());
    assert!(!runtime.music_enabled());
    assert_eq!(runtime.cutscene_deletions(), 1);

    runtime.step().expect("tick 3");
    assert_eq!(runtime.cutscene_deletions(), 1);

    runtime.step().expect("tick 4");
    assert!(runtime.player_input_enabled());
    assert!(runtime.menu_enabled());
    assert!(runtime.music_enabled());
    assert_eq!(runtime.cutscene_deletions(), 1);

    for _ in 4..60 {
        runtime.step().expect("step to tick 60");
    }

    assert_eq!(runtime.tick(), 60);
    assert_eq!(runtime.hud().messages[0].sent_tick, 60);
}
