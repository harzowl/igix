//! Mission-flow runtime transition, objective, HUD and retry tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::{FlowObjective, MissionFlowOutcome, MissionFlowRuntime, MissionFlowTransition};
use crate::mission::MissionGameplayData;
use crate::tests::fixtures::symbol as bool_symbol;
use crate::tests::fixtures::{float, int, manifest_args, recorded, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record, runtime_from_calls};

mod extra;

fn flow_declarations() -> Vec<RecordedCall> {
    let mut declarations = vec![flow_declaration(
        "LevelTimer",
        &[("On", "VarString"), ("Reset", "VarString")],
    )];

    declarations.extend(flow_message_declarations());
    declarations.extend(flow_objective_declarations());

    declarations
}

/// Builds the status-message and cutscene declaration fixtures for the mission flow.
fn flow_message_declarations() -> Vec<RecordedCall> {
    vec![
        flow_declaration(
            "StatusMessage",
            &[
                ("Send", "VarString"),
                ("Text", "VarString"),
                ("Sprite", "String256"),
                ("Sound", "String16"),
                ("Is send once", "bool8"),
                ("Cutscene message", "bool8"),
                ("Duration", "Real32"),
            ],
        ),
        flow_declaration(
            "CutScene",
            &[
                ("Run", "VarString"),
                ("Reset", "VarString"),
                ("Time delta (seconds)", "VarString"),
                ("Start time (seconds)", "Real32"),
                ("Initial run", "bool8"),
                ("Time scale", "Real32"),
                ("Viewport height factor", "Real32"),
                ("Viewport height factor fade in time", "Real32"),
                ("Viewport height factor fade out time", "Real32"),
                ("Time of day", "Real32"),
            ],
        ),
    ]
}

/// Builds the container, objective and variable declaration fixtures for the mission flow.
fn flow_objective_declarations() -> Vec<RecordedCall> {
    vec![
        flow_declaration(
            "ConditionalContainer",
            &[
                ("Condition", "VarString"),
                ("Run at start", "VarString"),
                ("Run at stop", "VarString"),
            ],
        ),
        flow_declaration(
            "DefineComputerObjective",
            &[
                ("Objective 1 Complete", "VarString"),
                ("Objective 1 Failed", "VarString"),
            ],
        ),
        flow_declaration(
            "EditVariable",
            &[("Initial value", "Int32"), ("Add", "VarString")],
        ),
        flow_declaration(
            "LevelFlow",
            &[("Complete", "VarString"), ("Failed", "VarString")],
        ),
    ]
}

fn flow_tasks() -> Vec<RecordedCall> {
    let mut tasks = flow_timing_and_message_tasks();

    tasks.extend(flow_objective_and_level_tasks());

    tasks
}

/// Builds timer, status-message and cutscene task records for the mission flow.
fn flow_timing_and_message_tasks() -> Vec<RecordedCall> {
    vec![
        flow_task_record(1, "LevelTimer", "Timer_1", &[text("TRUE"), text("FALSE")]),
        flow_task_record(
            2,
            "StatusMessage",
            "StatusMessage_2",
            &[
                text("LevelTimer_1.nTick == 2"),
                text("FLOW_MESSAGE"),
                text(""),
                text(""),
                bool_symbol("TRUE"),
                bool_symbol("FALSE"),
                float(1.0),
            ],
        ),
        flow_task_record(
            3,
            "CutScene",
            "CutScene_3",
            &[
                text("LevelTimer_1.nTick < 4"),
                text("FALSE"),
                text(""),
                float(0.0),
                bool_symbol("FALSE"),
                float(1.0),
                float(0.7),
                float(0.0),
                float(0.0),
                float(0.0),
            ],
        ),
    ]
}

/// Builds container, objective, variable and level-flow task records.
fn flow_objective_and_level_tasks() -> Vec<RecordedCall> {
    vec![
        flow_task_record(
            4,
            "ConditionalContainer",
            "Container_1",
            &[text("LevelTimer_1.nTick > 0"), text(""), text("")],
        ),
        flow_task_record(
            5,
            "DefineComputerObjective",
            "Objectives_1",
            &[text("LevelTimer_1.nTick >= 2"), text("external.failed")],
        ),
        flow_task_record(6, "EditVariable", "EditVariable_6", &[int(0), text("1")]),
        flow_task_record(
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
    let mut runtime = runtime_from_calls(&flow_calls());

    runtime.set_symbol("external.dead", Scalar::Bool { value: false });
    runtime.set_symbol("external.failed", Scalar::Bool { value: false });

    runtime
}

/// Steps a mission flow runtime and returns every transition emitted across those ticks.
fn step_flow_transitions(
    runtime: &mut MissionFlowRuntime,
    ticks: usize,
) -> Vec<MissionFlowTransition> {
    let mut transitions = Vec::new();

    for _ in 0..ticks {
        let step = runtime.step().expect("step");

        transitions.extend(step.transitions);
    }

    transitions
}

#[test]
fn mission_flow_completes_tasks_emits_transitions_and_updates_hud() {
    let mut runtime = runtime();
    let transitions = step_flow_transitions(&mut runtime, 5);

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
        link_task_id: None,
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
        let step = runtime.step().expect("failure tick");

        outcome = step.outcome;
        transitions.extend(step.transitions);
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
    assert_eq!(runtime.hud().objectives.len(), 1);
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

fn loaded_field_calls() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration(
            "EditVariable",
            &[
                ("Initial value", "Int32"),
                ("Add", "VarString"),
                ("Sub", "VarString"),
            ],
        ),
        flow_declaration(
            "DefineComputerObjective",
            &[
                ("Objectives Valid", "VarString"),
                ("Objective 1 Text Resource", "String32"),
                ("Objective 1 Link To Position", "Int32"),
                ("Objective 1 Complete Expression", "VarString"),
                ("Objective 1 Failed Expression", "VarString"),
                ("Objective 2 Text Resource", "String32"),
                ("Objective 2 Link To Position", "Int32"),
                ("Objective 2 Complete Expression", "VarString"),
                ("Objective 2 Failed Expression", "VarString"),
            ],
        ),
        flow_task_record(
            20,
            "EditVariable",
            "EditVariable_20",
            &[int(5), text("external.add"), text("external.sub")],
        ),
        flow_task_record(
            21,
            "DefineComputerObjective",
            "Objectives_21",
            &[
                text(""),
                text("OBJ_ONE"),
                int(10),
                text("external.one_done"),
                text("external.one_failed"),
                text("OBJ_TWO"),
                int(-1),
                text("external.two_done"),
                text(""),
            ],
        ),
    ]
}

#[test]
fn flow_uses_loaded_edit_variable_fields() {
    let mut runtime = runtime_from_calls(&loaded_field_calls());

    runtime.set_symbol("external.add", Scalar::Bool { value: true });
    runtime.set_symbol("external.sub", Scalar::Bool { value: false });
    runtime.step().expect("step");

    assert_eq!(
        runtime.symbol("EditVariable_20.nValue"),
        Some(Scalar::Int { value: 6 })
    );

    runtime.set_symbol("external.add", Scalar::Bool { value: false });
    runtime.set_symbol("external.sub", Scalar::Bool { value: true });
    runtime.step().expect("step");

    assert_eq!(
        runtime.symbol("EditVariable_20.nValue"),
        Some(Scalar::Int { value: 5 })
    );
}

#[test]
fn flow_groups_declared_computer_objectives() {
    let mut runtime = runtime_from_calls(&loaded_field_calls());

    runtime.set_symbol("external.one_done", Scalar::Bool { value: false });
    runtime.set_symbol("external.one_failed", Scalar::Bool { value: false });
    runtime.set_symbol("external.two_done", Scalar::Bool { value: true });
    runtime.step().expect("step");

    let objectives = runtime.hud().objectives;

    assert_eq!(objectives.len(), 2);
    assert_eq!(objectives[0].label, "OBJ_ONE");
    assert_eq!(objectives[0].link_task_id, Some(10));
    assert!(!objectives[0].complete);
    assert_eq!(objectives[1].label, "OBJ_TWO");
    assert_eq!(objectives[1].link_task_id, None);
    assert!(objectives[1].complete);

    runtime.set_symbol("external.one_failed", Scalar::Bool { value: true });
    runtime.step().expect("step");

    assert!(runtime.hud().objectives[0].failed);
}

#[test]
fn flow_validity_expression_gates_declared_objectives() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration(
            "DefineComputerObjective",
            &[
                ("Objectives Valid", "VarString"),
                ("Objective 1 Text Resource", "String32"),
                ("Objective 1 Complete Expression", "VarString"),
            ],
        ),
        flow_task_record(
            21,
            "DefineComputerObjective",
            "Objectives_21",
            &[
                text("external.objectives_valid"),
                text("OBJ_ONE"),
                text("TRUE"),
            ],
        ),
    ];
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.objectives_valid", Scalar::Bool { value: false });
    runtime.step().expect("invalid objectives step");
    assert!(runtime.hud().objectives.is_empty());

    runtime.set_symbol("external.objectives_valid", Scalar::Bool { value: true });
    runtime.step().expect("valid objectives step");

    let objectives = runtime.hud().objectives;

    assert_eq!(objectives.len(), 1);
    assert_eq!(objectives[0].label, "OBJ_ONE");
    assert!(objectives[0].complete);
}

fn command_flow_calls() -> Vec<RecordedCall> {
    let mut calls = command_flow_declarations();

    calls.extend(command_flow_tasks());

    calls
}

/// Builds the mission manifest and task declarations for command-flow tests.
fn command_flow_declarations() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("LevelTimer", &[("On", "VarString"), ("Reset", "VarString")]),
        flow_declaration(
            "StatusMessage",
            &[
                ("Send", "VarString"),
                ("Text", "VarString"),
                ("Sprite", "String256"),
                ("Sound", "String16"),
                ("Is send once", "bool8"),
                ("Cutscene message", "bool8"),
                ("Duration", "Real32"),
            ],
        ),
        flow_declaration(
            "ConditionalContainer",
            &[
                ("Condition", "VarString"),
                ("Run at start", "VarString"),
                ("Run at stop", "VarString"),
            ],
        ),
    ]
}

/// Builds timer, message and container task records for command-flow tests.
fn command_flow_tasks() -> Vec<RecordedCall> {
    vec![
        flow_task_record(1, "LevelTimer", "", &[text("TRUE"), text("FALSE")]),
        flow_task_record(
            2,
            "StatusMessage",
            "",
            &[
                text("LevelTimer_1.nTick == 2*GAME_FREQUENCY"),
                text("FLOW_MESSAGE"),
                text(""),
                text(""),
                bool_symbol("TRUE"),
                bool_symbol("FALSE"),
                float(1.0),
            ],
        ),
        flow_task_record(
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
    let projected = MissionGameplayData::project(&data).expect("projected");

    MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("runtime")
}
