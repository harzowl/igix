//! Object task-state initialization, expression and interaction tests.

use igix_mission::TaskHeader;
use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::{
    GameplayField, GameplayFieldValue, GameplayTaskFamily, GameplayTaskRecord, MissionGameplayData,
};
use crate::tests::fixtures::{manifest_args, recorded};

fn field(name: &str, type_name: &str, value: GameplayFieldValue) -> GameplayField {
    GameplayField {
        name: name.to_owned(),
        type_name: type_name.to_owned(),
        raw_values: Vec::new(),
        value,
    }
}

fn expression(name: &str, source: &str) -> GameplayField {
    field(
        name,
        "VarString",
        GameplayFieldValue::Expression {
            source: source.to_owned(),
        },
    )
}

fn bool_field(name: &str, value: bool) -> GameplayField {
    field(name, "bool8", GameplayFieldValue::Bool { value })
}

fn float_field(name: &str, value: f32) -> GameplayField {
    field(name, "Real32", GameplayFieldValue::Float { value })
}

fn record(task_id: i32, type_name: &str, fields: Vec<GameplayField>) -> GameplayTaskRecord {
    GameplayTaskRecord {
        header: TaskHeader {
            raw_task_index: 0,
            task_id,
            script_name: String::new(),
        },
        type_name: type_name.to_owned(),
        script_name: String::new(),
        family: GameplayTaskFamily::Other,
        fields,
        trailing: Vec::new(),
    }
}

fn object_tasks_a() -> Vec<GameplayTaskRecord> {
    vec![
        record(
            1,
            "AnimTask",
            vec![
                expression("Run", "external.run"),
                bool_field("Initial run", false),
            ],
        ),
        record(
            2,
            "Door",
            vec![
                expression("Locked expression", "external.locked"),
                expression("Open door expression", "external.open"),
                expression("Close door expression", "external.close"),
                float_field("Open time", 0.1),
                bool_field("Pickable", true),
            ],
        ),
        record(
            3,
            "Switch",
            vec![
                expression("On", "external.switch_on"),
                bool_field("Initial on", false),
            ],
        ),
        record(
            4,
            "Terminal",
            vec![
                expression("On Expression", "external.terminal_on"),
                expression("Explosion expression", "external.boom"),
                float_field("Explosion delay", 0.0),
            ],
        ),
        record(
            5,
            "Generator",
            vec![
                expression("On expression", "external.power"),
                expression("Explosion expression", "external.boom"),
                float_field("Explosion delay", 0.0),
            ],
        ),
        record(
            6,
            "AlarmControl",
            vec![
                expression("On Expression", "external.alarm_on"),
                expression("Trigger Expression", "external.trigger"),
                expression("Alarm Expression", "external.alarm"),
            ],
        ),
    ]
}

fn object_tasks_b() -> Vec<GameplayTaskRecord> {
    vec![
        record(
            7,
            "SCamera",
            vec![expression("On Expression", "external.camera_on")],
        ),
        record(
            8,
            "SCameraControl",
            vec![
                expression("On Expression", "external.camera_control_on"),
                expression("Detection Expression", "SCamera_7.isDetection"),
                expression("Explosion expression", "external.boom"),
                float_field("Explosion delay", 0.0),
            ],
        ),
        record(
            9,
            "GenericTBA",
            vec![
                expression("On Expression", "external.tba_on"),
                expression("Explosion expression", "external.boom"),
                float_field("Explosion delay", 0.0),
            ],
        ),
        record(10, "GenericPickup", Vec::new()),
        record(11, "HumanAI", Vec::new()),
        record(12, "HumanPlayer", Vec::new()),
        record(13, "HumanSoldier", Vec::new()),
    ]
}

fn object_runtime() -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data");
    let mut tasks = object_tasks_a();

    tasks.extend(object_tasks_b());

    let projected = MissionGameplayData { tasks };
    let mut runtime = MissionFlowRuntime::from_mission(&data, &projected).expect("runtime");

    runtime.set_symbol("external.run", Scalar::Bool { value: false });
    runtime.set_symbol("external.locked", Scalar::Bool { value: false });
    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.set_symbol("external.close", Scalar::Bool { value: false });
    runtime.set_symbol("external.switch_on", Scalar::Bool { value: false });
    runtime.set_symbol("external.terminal_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.boom", Scalar::Bool { value: false });
    runtime.set_symbol("external.power", Scalar::Bool { value: true });
    runtime.set_symbol("external.alarm_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.trigger", Scalar::Bool { value: false });
    runtime.set_symbol("external.alarm", Scalar::Bool { value: false });
    runtime.set_symbol("external.camera_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.camera_control_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.tba_on", Scalar::Bool { value: true });

    runtime
}

fn flag(runtime: &MissionFlowRuntime, name: &str) -> bool {
    match runtime.symbol(name) {
        Some(Scalar::Bool { value }) => value,
        other => panic!("{name}: expected bool, found {other:?}"),
    }
}

fn integer(runtime: &MissionFlowRuntime, name: &str) -> i64 {
    match runtime.symbol(name) {
        Some(Scalar::Int { value }) => value,
        other => panic!("{name}: expected int, found {other:?}"),
    }
}

#[test]
fn object_initial_state_matches_retail_defaults() {
    let runtime = object_runtime();

    assert!(!flag(&runtime, "AnimTask_1.isRun"));
    assert_eq!(integer(&runtime, "AnimTask_1.nTick"), 0);
    assert!(flag(&runtime, "Door_2.isClosed"));
    assert!(!flag(&runtime, "Door_2.isOpen"));
    assert!(flag(&runtime, "Door_2.isLastClosed"));
    assert!(!flag(&runtime, "Switch_3.isOn"));
    assert!(flag(&runtime, "Terminal_4.isOn"));
    assert!(flag(&runtime, "GenericTBA_9.isOn"));
    assert!(flag(&runtime, "SCameraControl_8.isOn"));
    assert!(!flag(&runtime, "HumanPlayer_12.isDead"));
    assert!(!flag(&runtime, "HumanAI_11.isDetection"));
    assert!(!flag(&runtime, "GenericPickup_10.isPickedUp"));
}

#[test]
fn object_expressions_update_anim_door_and_generator_state() {
    let mut runtime = object_runtime();

    runtime.step().expect("first step");
    assert!(flag(&runtime, "Generator_5.isOn"));
    assert!(!flag(&runtime, "Switch_3.isOn"));

    runtime.set_symbol("external.run", Scalar::Bool { value: true });
    runtime.step().expect("run step");
    runtime.step().expect("second run step");
    assert!(flag(&runtime, "AnimTask_1.isRun"));
    assert_eq!(integer(&runtime, "AnimTask_1.nTick"), 2);

    runtime.set_symbol("external.run", Scalar::Bool { value: false });
    runtime.step().expect("stop step");
    assert!(!flag(&runtime, "AnimTask_1.isRun"));
    assert_eq!(integer(&runtime, "AnimTask_1.nTick"), 2);

    runtime.set_symbol("external.open", Scalar::Bool { value: true });

    for _ in 0..3 {
        runtime.step().expect("open door step");
    }

    assert!(flag(&runtime, "Door_2.isOpen"));
    assert!(!flag(&runtime, "Door_2.isClosed"));
    assert!(integer(&runtime, "Door_2.nDoorOpenTicks") >= 1);
    assert!(!flag(&runtime, "Door_2.isLastClosed"));

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.set_symbol("external.close", Scalar::Bool { value: true });

    for _ in 0..3 {
        runtime.step().expect("close door step");
    }

    assert!(flag(&runtime, "Door_2.isClosed"));
    assert!(!flag(&runtime, "Door_2.isOpen"));
    assert_eq!(integer(&runtime, "Door_2.nDoorOpenTicks"), 0);
    assert!(!flag(&runtime, "Door_2.isLastOpen"));
}

#[test]
fn door_switch_terminal_and_pickup_interactions_update_state() {
    let mut runtime = object_runtime();

    runtime.set_symbol("external.locked", Scalar::Bool { value: true });
    runtime.step().expect("locked step");
    assert!(flag(&runtime, "Door_2.isLocked"));

    runtime.apply_interaction(2, "use").expect("pick door lock");
    runtime.step().expect("picked step");
    assert!(flag(&runtime, "Door_2.isPicked"));
    assert!(!flag(&runtime, "Door_2.isLocked"));

    runtime.apply_interaction(3, "use").expect("press switch");
    assert!(flag(&runtime, "Switch_3.isPressed"));

    for _ in 0..3 {
        runtime.step().expect("switch pulse step");
    }

    assert!(!flag(&runtime, "Switch_3.isPressed"));
    assert!(flag(&runtime, "Switch_3.isLastPressed"));
    runtime.step().expect("switch settle step");
    assert!(!flag(&runtime, "Switch_3.isLastPressed"));

    runtime.apply_interaction(4, "use").expect("hack terminal");
    assert!(flag(&runtime, "Terminal_4.isHacked"));
    assert!(flag(&runtime, "Terminal_4.isHackedThisTick"));

    for _ in 0..3 {
        runtime.step().expect("hack pulse step");
    }

    assert!(flag(&runtime, "Terminal_4.isHacked"));
    assert!(!flag(&runtime, "Terminal_4.isHackedThisTick"));

    runtime
        .apply_interaction(10, "pickup")
        .expect("pickup item");
    assert!(flag(&runtime, "GenericPickup_10.isPickedUp"));
}

#[test]
fn alarm_camera_actor_and_explosion_state_updates() {
    let mut runtime = object_runtime();

    runtime.set_symbol("external.trigger", Scalar::Bool { value: true });
    runtime.step().expect("trigger step");
    assert!(flag(&runtime, "AlarmControl_6.isTrigger"));
    assert!(integer(&runtime, "AlarmControl_6.nTriggerLastTick") >= 1);

    runtime.set_symbol("external.alarm", Scalar::Bool { value: true });
    runtime.step().expect("alarm step");
    assert!(flag(&runtime, "AlarmControl_6.isAlarm"));

    runtime.set_symbol("external.alarm_on", Scalar::Bool { value: false });
    runtime.step().expect("alarm off step");
    assert!(!flag(&runtime, "AlarmControl_6.isTrigger"));
    assert!(!flag(&runtime, "AlarmControl_6.isAlarm"));

    runtime
        .set_task_flag("SCamera", 7, "isDetection", true)
        .expect("camera detection event");
    runtime.step().expect("camera control detection step");
    assert!(flag(&runtime, "SCamera_7.isLastDetection"));
    assert!(flag(&runtime, "SCameraControl_8.isDetection"));

    runtime.set_symbol("external.camera_on", Scalar::Bool { value: false });
    runtime.step().expect("camera off step");
    runtime.step().expect("camera control off step");
    assert!(!flag(&runtime, "SCamera_7.isDetection"));
    assert!(!flag(&runtime, "SCameraControl_8.isDetection"));

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.step().expect("explosion step");
    assert!(flag(&runtime, "Terminal_4.isExploded"));
    assert!(!flag(&runtime, "Terminal_4.isOn"));
    assert!(flag(&runtime, "Generator_5.isExploded"));
    assert!(!flag(&runtime, "Generator_5.isOn"));
    assert!(flag(&runtime, "SCameraControl_8.isExploded"));
    assert!(flag(&runtime, "GenericTBA_9.isExploded"));

    runtime
        .set_task_flag("HumanPlayer", 12, "isDead", true)
        .expect("player death event");
    runtime
        .set_task_flag("HumanSoldier", 13, "isDead", true)
        .expect("soldier death event");
    runtime
        .set_task_flag("HumanAI", 11, "isDetection", true)
        .expect("AI detection event");

    assert!(flag(&runtime, "HumanPlayer_12.isDead"));
    assert!(flag(&runtime, "HumanSoldier_13.isDead"));
    assert!(flag(&runtime, "HumanAI_11.isDetection"));
}

#[test]
fn object_restart_restores_initial_task_state() {
    let mut runtime = object_runtime();

    runtime
        .apply_interaction(10, "pickup")
        .expect("pickup item");
    runtime
        .set_task_flag("HumanPlayer", 12, "isDead", true)
        .expect("player death");
    runtime.step().expect("step mutated mission");
    runtime.restart();

    assert!(!flag(&runtime, "GenericPickup_10.isPickedUp"));
    assert!(!flag(&runtime, "HumanPlayer_12.isDead"));
    assert!(flag(&runtime, "Door_2.isClosed"));
    assert!(!flag(&runtime, "Door_2.isPicked"));
    assert!(!flag(&runtime, "Terminal_4.isHacked"));
    assert!(flag(&runtime, "Terminal_4.isOn"));
    assert!(!flag(&runtime, "AnimTask_1.isRun"));
    assert_eq!(integer(&runtime, "AnimTask_1.nTick"), 0);
}
