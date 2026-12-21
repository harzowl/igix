//! Loaded `StatusMessage` fields/timing and `CutScene` field tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::tests::fixtures::{float, int, manifest_args, recorded, symbol, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record, runtime_from_calls};

fn status_calls() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration(
            "StatusMessage",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Send", "VarString"),
                ("Text", "VarString"),
                ("Sprite", "String256"),
                ("Sound", "String16"),
                ("Is send once", "bool8"),
                ("Cutscene message", "bool8"),
                ("Duration", "Real32"),
            ],
        ),
        status_task(
            10,
            "external.send",
            "M1_MSG_6",
            "message.spr",
            "message",
            "TRUE",
            "FALSE",
        ),
        status_task(
            11,
            "external.repeat",
            "M1_REPEAT",
            "",
            "fail",
            "FALSE",
            "TRUE",
        ),
    ]
}

fn status_task(
    task_id: i32,
    send: &str,
    text_key: &str,
    sprite: &str,
    sound: &str,
    once: &str,
    cutscene: &str,
) -> RecordedCall {
    flow_task_record(
        task_id,
        "StatusMessage",
        &format!("StatusMessage_{task_id}"),
        &[
            int(0),
            int(0),
            int(0),
            int(0),
            int(0),
            int(0),
            text(send),
            text(text_key),
            text(sprite),
            text(sound),
            symbol(once),
            symbol(cutscene),
            float(0.2),
        ],
    )
}

fn status_runtime() -> MissionFlowRuntime {
    let mut runtime = runtime_from_calls(&status_calls());

    runtime.set_symbol("external.send", Scalar::Bool { value: false });
    runtime.set_symbol("external.repeat", Scalar::Bool { value: false });
    runtime.step().expect("tick 1");

    runtime
}

#[test]
fn status_messages_use_loaded_fields_and_repeat_flag() {
    let mut runtime = status_runtime();

    runtime.set_symbol("external.send", Scalar::Bool { value: true });
    runtime.set_symbol("external.repeat", Scalar::Bool { value: true });
    runtime.step().expect("tick 2");
    assert_eq!(
        runtime.symbol("StatusMessage_10.nTickSendt"),
        Some(Scalar::Int { value: 2 })
    );

    let hud = runtime.hud();
    let first = hud
        .messages
        .iter()
        .find(|message| message.label == "M1_MSG_6")
        .expect("loaded text message");
    let repeat = hud
        .messages
        .iter()
        .find(|message| message.label == "M1_REPEAT")
        .expect("repeat message");

    assert_eq!(first.sprite, "message.spr");
    assert_eq!(first.sound, "message");
    assert!(!first.cutscene_message);
    assert!(!first.finished_display);
    assert!(repeat.cutscene_message);

    runtime.set_symbol("external.repeat", Scalar::Bool { value: false });
    runtime.step().expect("tick 3");
    runtime.set_symbol("external.repeat", Scalar::Bool { value: true });
    runtime.step().expect("tick 4");

    assert_eq!(
        runtime.symbol("StatusMessage_10.nTickSendt"),
        Some(Scalar::Int { value: 2 })
    );
    assert_eq!(
        runtime.symbol("StatusMessage_11.nTickSendt"),
        Some(Scalar::Int { value: 4 })
    );
}

#[test]
fn status_messages_track_display_completion_ticks() {
    let mut runtime = status_runtime();

    runtime.set_symbol("external.send", Scalar::Bool { value: true });
    runtime.step().expect("tick 2");

    for _ in 0..38 {
        runtime.step().expect("ticks 3 to 40");
    }

    assert_eq!(
        runtime.symbol("StatusMessage_10.isFinishedDisplay"),
        Some(Scalar::Bool { value: false })
    );

    runtime.step().expect("tick 41");
    assert_eq!(
        runtime.symbol("StatusMessage_10.isFinishedDisplay"),
        Some(Scalar::Bool { value: true })
    );
    assert_eq!(
        runtime.symbol("StatusMessage_10.nFinishedDisplay"),
        Some(Scalar::Int { value: 41 })
    );
    assert_eq!(
        runtime.symbol("StatusMessage_10.nTicksSinceFinishedDisplay"),
        Some(Scalar::Int { value: 0 })
    );

    runtime.step().expect("tick 42");
    assert_eq!(
        runtime.symbol("StatusMessage_10.nTicksSinceFinishedDisplay"),
        Some(Scalar::Int { value: 1 })
    );
}

#[test]
fn cutscene_status_messages_finish_after_authored_duration() {
    let mut runtime = status_runtime();

    runtime.set_symbol("external.repeat", Scalar::Bool { value: true });
    runtime.step().expect("tick 2");

    for _ in 0..5 {
        runtime.step().expect("ticks 3 to 7");
    }

    assert_eq!(
        runtime.symbol("StatusMessage_11.isFinishedDisplay"),
        Some(Scalar::Bool { value: false })
    );

    runtime.step().expect("tick 8");
    assert_eq!(
        runtime.symbol("StatusMessage_11.isFinishedDisplay"),
        Some(Scalar::Bool { value: true })
    );
    assert_eq!(
        runtime.symbol("StatusMessage_11.nFinishedDisplay"),
        Some(Scalar::Int { value: 8 })
    );
}

fn cutscene_declaration() -> RecordedCall {
    flow_declaration(
        "CutScene",
        &[
            ("Position", "ObjectPos"),
            ("Orientation", "Real32x9"),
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
            ("Start expression", "VarString"),
            ("Stop expression", "VarString"),
        ],
    )
}

fn cutscene_task(task_id: i32, initial_run: &str, scale: f32) -> RecordedCall {
    flow_task_record(
        task_id,
        "CutScene",
        &format!("CutScene_{task_id}"),
        &[
            int(0),
            int(0),
            int(0),
            int(0),
            int(0),
            int(0),
            text(""),
            text(""),
            text(""),
            float(0.0),
            symbol(initial_run),
            float(scale),
            float(0.7),
            float(0.0),
            float(0.0),
            float(0.0),
            text(""),
            text(""),
        ],
    )
}

#[test]
fn cutscene_uses_loaded_initial_run_and_time_scale() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        cutscene_declaration(),
        cutscene_task(1, "TRUE", 2.0),
        cutscene_task(2, "FALSE", 1.0),
    ];
    let mut runtime = runtime_from_calls(&calls);

    assert_eq!(
        runtime.symbol("CutScene_1.isRun"),
        Some(Scalar::Bool { value: true })
    );
    assert_eq!(
        runtime.symbol("CutScene_2.isRun"),
        Some(Scalar::Bool { value: false })
    );

    runtime.step().expect("step one");

    assert_eq!(
        runtime.symbol("CutScene_1.nTick"),
        Some(Scalar::Int { value: 2 })
    );
    assert_eq!(
        runtime.symbol("CutScene_2.nTick"),
        Some(Scalar::Int { value: 0 })
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_status_messages_expose_loaded_text_key() {
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_test_support::corpus_root;

    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission = igix_mission::MissionData::builder()
        .root(&root)
        .mission(&MissionPath::parse("location0/level1").expect("mission path"))
        .build()
        .expect("level1 mission");
    let mut runtime = MissionFlowRuntime::load(&mission).expect("flow");

    runtime.step().expect("step");

    let message = runtime
        .hud()
        .messages
        .into_iter()
        .find(|message| message.label == "M1_MSG_6")
        .expect("level1 loaded message text");

    assert_eq!(message.sound, "message");
    assert!(!message.cutscene_message);
}

#[test]
fn status_message_text_symbol_restores_on_restart() {
    let mut runtime = status_runtime();
    let expected = Some(Scalar::Text {
        value: "M1_MSG_6".to_owned(),
    });

    assert_eq!(runtime.symbol("StatusMessage_10.Text"), expected);

    runtime.restart();

    assert_eq!(runtime.symbol("StatusMessage_10.Text"), expected);
}
