//! Mission-flow runtime transition, objective, HUD and retry tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::{FlowObjective, MissionFlowOutcome, MissionFlowRuntime, MissionFlowTransition};
use crate::mission::project_mission_gameplay;
use crate::tests::fixtures::{FixtureArg, declaration_args, int, manifest_args, recorded, text};

fn declare(type_name: &str, fields: &[(&str, &str)]) -> RecordedCall {
    recorded(
        "Task_DeclareParameters",
        &declaration_args(type_name, fields),
    )
}

fn task(task_id: i32, type_name: &str, script_name: &str, values: &[FixtureArg]) -> RecordedCall {
    let mut args = vec![int(task_id), text(type_name), text(script_name)];

    args.extend_from_slice(values);

    recorded("Task_New", &args)
}

fn flow_declarations() -> Vec<RecordedCall> {
    vec![
        declare("LevelTimer", &[("On", "VarString"), ("Reset", "VarString")]),
        declare("StatusMessage", &[("Send", "VarString")]),
        declare("CutScene", &[("Run", "VarString"), ("Reset", "VarString")]),
        declare("ConditionalContainer", &[("Condition", "VarString")]),
        declare(
            "DefineComputerObjective",
            &[
                ("Objective 1 Complete", "VarString"),
                ("Objective 1 Failed", "VarString"),
            ],
        ),
        declare("EditVariable", &[("Add", "VarString")]),
        declare(
            "LevelFlow",
            &[("Complete", "VarString"), ("Failed", "VarString")],
        ),
    ]
}

fn flow_tasks() -> Vec<RecordedCall> {
    vec![
        task(1, "LevelTimer", "Timer_1", &[text("TRUE"), text("FALSE")]),
        task(
            2,
            "StatusMessage",
            "StatusMessage_2",
            &[text("LevelTimer_1.nTick == 2")],
        ),
        task(
            3,
            "CutScene",
            "CutScene_3",
            &[text("LevelTimer_1.nTick < 4"), text("FALSE")],
        ),
        task(
            4,
            "ConditionalContainer",
            "Container_1",
            &[text("LevelTimer_1.nTick > 0")],
        ),
        task(
            5,
            "DefineComputerObjective",
            "Objectives_1",
            &[text("LevelTimer_1.nTick >= 2"), text("external.failed")],
        ),
        task(6, "EditVariable", "EditVariable_6", &[text("1")]),
        task(
            7,
            "LevelFlow",
            "Flow_1",
            &[
                text("CutScene_3.isFinished"),
                text("StatusMessage_2.isSendt && external.dead"),
            ],
        ),
    ]
}

fn flow_calls() -> Vec<RecordedCall> {
    let mut calls = vec![recorded("DefineMission", &manifest_args())];

    calls.extend(flow_declarations());
    calls.extend(flow_tasks());

    calls
}
fn runtime() -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(&flow_calls()).expect("mission data");
    let projected = project_mission_gameplay(&data).expect("projected");
    let mut runtime = MissionFlowRuntime::from_mission(&data, &projected).expect("runtime");

    runtime.set_symbol("external.dead", Scalar::Bool { value: false });
    runtime.set_symbol("external.failed", Scalar::Bool { value: false });

    runtime
}

#[test]
fn mission_flow_completes_tasks_emits_transitions_and_updates_hud() {
    let mut runtime = runtime();
    let mut transitions = Vec::new();

    for _ in 0..5 {
        let (_, events) = runtime.step().expect("step");

        transitions.extend(events);
    }

    assert_eq!(
        runtime.outcome(),
        MissionFlowOutcome::Completed {
            next_mission_id: -1
        }
    );
    assert!(transitions.contains(&MissionFlowTransition::Completed {
        next_mission_id: -1
    }));
    assert!(
        transitions
            .iter()
            .any(|event| matches!(event, MissionFlowTransition::CutSceneFinished { .. }))
    );
    assert!(transitions.iter().any(|event| matches!(
        event,
        MissionFlowTransition::ContainerChanged { enabled: true, .. }
    )));
    assert_eq!(runtime.next_mission_id(), -1);
    assert_eq!(
        runtime.symbol("LevelTimer_1.nTick"),
        Some(Scalar::Int { value: 5 })
    );
    assert_eq!(
        runtime.symbol("EditVariable_6.nValue"),
        Some(Scalar::Int { value: 5 })
    );

    let hud = runtime.hud();

    assert_eq!(hud.tick, 5);
    assert_eq!(hud.timers[0].ticks, 5);
    assert!(hud.messages[0].sent);
    assert!(hud.messages[0].sent_tick == 2);
    assert!(hud.objectives.contains(&FlowObjective {
        label: "Objective 1".to_owned(),
        complete: true,
        failed: false,
    }));
}

#[test]
fn failure_and_restart_reload_from_mission_start() {
    let mut runtime = runtime();

    runtime.set_symbol("external.dead", Scalar::Bool { value: true });

    let mut transitions = Vec::new();
    let mut outcome = MissionFlowOutcome::Running;

    for _ in 0..3 {
        let (next, events) = runtime.step().expect("failure tick");

        outcome = next;
        transitions.extend(events);
    }

    assert_eq!(outcome, MissionFlowOutcome::Failed);
    assert!(transitions.contains(&MissionFlowTransition::Failed));

    runtime.restart();
    runtime.set_symbol("external.dead", Scalar::Bool { value: false });
    assert_eq!(runtime.outcome(), MissionFlowOutcome::Running);
    assert_eq!(runtime.tick(), 0);
    assert_eq!(
        runtime.symbol("LevelTimer_1.nTick"),
        Some(Scalar::Int { value: 0 })
    );
    assert_eq!(runtime.hud().objectives.len(), 2);
}

#[test]
fn flow_advance_scales_timers_and_edit_variables_by_real_delta() {
    let mut runtime = runtime();

    runtime.advance(1.0).expect("advance one second");

    assert_eq!(runtime.tick(), 30);
    assert_eq!(
        runtime.symbol("LevelTimer_1.nTick"),
        Some(Scalar::Int { value: 30 })
    );
    assert_eq!(
        runtime.symbol("EditVariable_6.nValue"),
        Some(Scalar::Int { value: 30 })
    );
    assert!(runtime.hud().timers[0].ticks == 30);
}

fn command_flow_calls() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        declare("LevelTimer", &[("On", "VarString"), ("Reset", "VarString")]),
        declare("StatusMessage", &[("Send", "VarString")]),
        declare(
            "ConditionalContainer",
            &[
                ("Condition", "VarString"),
                ("Run at start", "VarString"),
                ("Run at stop", "VarString"),
            ],
        ),
        task(1, "LevelTimer", "", &[text("TRUE"), text("FALSE")]),
        task(
            2,
            "StatusMessage",
            "",
            &[text("LevelTimer_1.nTick == 2*GAME_FREQUENCY")],
        ),
        task(
            3,
            "ConditionalContainer",
            "",
            &[
                text("LevelTimer_1.nTick >= 2 && LevelTimer_1.nTick < 4"),
                text(
                    "MenuManager_SetEnabled(FALSE) && Game_DisableMusic() && Game_DisablePlayerInput() && Game_CutsceneDelete()",
                ),
                text(
                    "MenuManager_SetEnabled(TRUE) && Game_EnableMusic() && Game_EnablePlayerInput()",
                ),
            ],
        ),
    ]
}

fn command_runtime() -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(&command_flow_calls()).expect("mission data");
    let projected = project_mission_gameplay(&data).expect("projected");

    MissionFlowRuntime::from_mission(&data, &projected).expect("runtime")
}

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
