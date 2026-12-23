//! Authored object interaction durations and fail-closed timing tests.

use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::GameplayTaskRecord;
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression,
};
use crate::tests::gameplay_fields::{
    gameplay_float as float_field, gameplay_int as int_field, gameplay_record as record,
};
use crate::tests::object_support::{
    bool_symbol as flag, generic_tba_fields, runtime_from, set_bool_symbol, terminal_fields,
    try_runtime_from,
};

/// Builds a door task with an optional authored pick-lock duration.
fn door_task(pick_seconds: Option<f32>) -> GameplayTaskRecord {
    let mut fields = vec![
        expression("Locked expression", "external.locked"),
        expression("Open door expression", "external.open"),
        expression("Close door expression", "external.close"),
        float_field("Position slider", 0.0),
        float_field("Open time", 0.1),
        bool_field("Pickable", true),
    ];

    if let Some(seconds) = pick_seconds {
        fields.push(float_field("Pick lock time (s)", seconds));
    }

    record(30, "Door", fields)
}

/// Builds a cabinet task with an authored search duration.
fn cabinet_task(search_seconds: f32) -> GameplayTaskRecord {
    record(
        32,
        "Cabinet",
        vec![float_field("Search Time (s)", search_seconds)],
    )
}

/// Builds a runtime containing all timed interaction objects.
fn interaction_runtime(
    door_seconds: f32,
    terminal_seconds: f32,
    cabinet_seconds: f32,
    tba_seconds: f32,
) -> MissionFlowRuntime {
    let mut runtime = runtime_from(vec![
        door_task(Some(door_seconds)),
        record(31, "Terminal", terminal_fields(terminal_seconds)),
        cabinet_task(cabinet_seconds),
        record(33, "GenericTBA", generic_tba_fields(tba_seconds)),
    ]);

    for (name, value) in [
        ("external.locked", true),
        ("external.open", false),
        ("external.close", false),
        ("external.tba_on", true),
    ] {
        set_bool_symbol(&mut runtime, name, value);
    }

    runtime
}

/// Advances one runtime by a number of 30 Hz ticks.
fn advance_ticks(runtime: &mut MissionFlowRuntime, ticks: usize) {
    for _ in 0..ticks {
        runtime.step().expect("interaction step");
    }
}

#[test]
fn door_lock_pick_honors_authored_duration() {
    let mut runtime = interaction_runtime(0.5, 0.0, 0.0, 0.0);

    runtime.step().expect("locked door step");
    runtime.apply_interaction(30, "use").expect("start pick");

    advance_ticks(&mut runtime, 14);
    assert!(!flag(&runtime, "Door_30.isPicked"));

    advance_ticks(&mut runtime, 1);
    assert!(flag(&runtime, "Door_30.isPicked"));
    assert!(!flag(&runtime, "Door_30.isLocked"));
}

#[test]
fn terminal_hack_honors_authored_duration_and_pulse() {
    let mut runtime = interaction_runtime(0.0, 0.5, 0.0, 0.0);

    runtime.apply_interaction(31, "use").expect("start hack");
    assert!(!flag(&runtime, "Terminal_31.isHacked"));

    advance_ticks(&mut runtime, 14);
    assert!(!flag(&runtime, "Terminal_31.isHacked"));

    advance_ticks(&mut runtime, 1);
    assert!(flag(&runtime, "Terminal_31.isHacked"));
    assert!(flag(&runtime, "Terminal_31.isHackedThisTick"));

    advance_ticks(&mut runtime, 3);
    assert!(flag(&runtime, "Terminal_31.isHacked"));
    assert!(!flag(&runtime, "Terminal_31.isHackedThisTick"));
}

#[test]
fn cabinet_search_honors_authored_duration() {
    let mut runtime = interaction_runtime(0.0, 0.0, 0.5, 0.0);

    runtime.apply_interaction(32, "use").expect("start search");
    assert!(!flag(&runtime, "Cabinet_32.isSearched"));
    assert!(flag(&runtime, "Cabinet_32.isInUse"));

    advance_ticks(&mut runtime, 14);
    assert!(!flag(&runtime, "Cabinet_32.isSearched"));

    advance_ticks(&mut runtime, 1);
    assert!(flag(&runtime, "Cabinet_32.isSearched"));
    assert!(!flag(&runtime, "Cabinet_32.isInUse"));
}

#[test]
fn generic_tba_activation_honors_authored_duration() {
    let mut runtime = interaction_runtime(0.0, 0.0, 0.0, 0.5);

    runtime.apply_interaction(33, "use").expect("start tba");
    assert!(!flag(&runtime, "GenericTBA_33.isFinished"));
    assert!(flag(&runtime, "GenericTBA_33.isInUse"));

    advance_ticks(&mut runtime, 14);
    assert!(!flag(&runtime, "GenericTBA_33.isFinished"));

    advance_ticks(&mut runtime, 1);
    assert!(flag(&runtime, "GenericTBA_33.isFinished"));
    assert!(flag(&runtime, "GenericTBA_33.isFinishedThisTick"));

    advance_ticks(&mut runtime, 3);
    assert!(flag(&runtime, "GenericTBA_33.isFinished"));
    assert!(!flag(&runtime, "GenericTBA_33.isFinishedThisTick"));
}

#[test]
fn door_and_terminal_interactions_fail_closed_on_missing_duration() {
    let missing_terminal = terminal_fields(0.0)
        .into_iter()
        .filter(|field| field.name != "Hack Time (s)")
        .collect();
    let mut runtime = runtime_from(vec![
        door_task(None),
        record(41, "Terminal", missing_terminal),
    ]);

    set_bool_symbol(&mut runtime, "external.locked", true);
    runtime.step().expect("lock step");

    let pick_error = runtime
        .apply_interaction(30, "use")
        .expect_err("missing pick time");
    assert!(
        pick_error.reason().contains("Pick lock time (s)"),
        "{}",
        pick_error.reason()
    );

    let hack_error = runtime
        .apply_interaction(41, "use")
        .expect_err("missing hack time");
    assert!(
        hack_error.reason().contains("Hack Time (s)"),
        "{}",
        hack_error.reason()
    );
}

#[test]
fn cabinet_and_tba_interactions_fail_closed_on_missing_duration() {
    let missing_tba = generic_tba_fields(0.0)
        .into_iter()
        .filter(|field| field.name != "Activate Time (s)")
        .collect();
    let mut runtime = runtime_from(vec![
        record(42, "Cabinet", Vec::new()),
        record(43, "GenericTBA", missing_tba),
    ]);

    let search_error = runtime
        .apply_interaction(42, "use")
        .expect_err("missing search time");
    assert!(
        search_error.reason().contains("Search Time (s)"),
        "{}",
        search_error.reason()
    );

    let activate_error = runtime
        .apply_interaction(43, "use")
        .expect_err("missing activate time");
    assert!(
        activate_error.reason().contains("Activate Time (s)"),
        "{}",
        activate_error.reason()
    );
}

#[test]
fn door_position_slider_seeds_initial_progress() {
    let mut runtime = runtime_from(vec![record(
        44,
        "Door",
        vec![
            expression("Locked expression", "external.locked"),
            expression("Open door expression", "external.open"),
            expression("Close door expression", "external.close"),
            float_field("Position slider", 0.5),
            float_field("Open time", 1.0),
        ],
    )]);

    for name in ["external.locked", "external.open", "external.close"] {
        set_bool_symbol(&mut runtime, name, false);
    }

    runtime.step().expect("initial door step");
    assert!(!flag(&runtime, "Door_44.isClosed"));
    assert!(flag(&runtime, "Door_44.isOpen") == false);
}

#[test]
fn non_explodable_generic_tba_ignores_explosion_trigger() {
    let tba_fields: Vec<_> = generic_tba_fields(0.0)
        .into_iter()
        .map(|mut field| {
            if field.name == "Explodable" {
                field.value = crate::mission::GameplayFieldValue::Bool { value: false };
            }

            field
        })
        .collect();
    let mut runtime = runtime_from(vec![record(34, "GenericTBA", tba_fields)]);

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.set_symbol("external.tba_on", Scalar::Bool { value: true });
    runtime.step().expect("non-explodable step");

    assert!(!flag(&runtime, "GenericTBA_34.isExploded"));
    assert!(flag(&runtime, "GenericTBA_34.isOn"));
}

/// Builds PlaceExplosiveTBA fields with the shared activation group.
fn place_explosive_fields(radius: f32, target_task_id: i32) -> Vec<crate::mission::GameplayField> {
    let mut fields = generic_tba_fields(0.5);

    fields.push(float_field("Activate radius (meters)", radius));
    fields.push(int_field("Task ID to place", target_task_id));

    fields
}

#[test]
fn tba_activations_expose_authored_animation_icon_radius_and_target() {
    let runtime = runtime_from(vec![
        record(33, "GenericTBA", generic_tba_fields(0.5)),
        record(34, "PlaceExplosiveTBA", place_explosive_fields(6.8, 1610)),
    ]);
    let activations = runtime.tba_activations();

    assert_eq!(activations.len(), 2);
    assert_eq!(activations[0].task_id, 33);
    assert_eq!(activations[0].activate_animation_id, 7);
    assert_eq!(activations[0].status_icon, "spr_1");
    assert_eq!(activations[0].activate_radius_metres, None);
    assert_eq!(activations[0].task_id_to_place, None);
    assert_eq!(activations[1].task_id, 34);
    assert_eq!(activations[1].activate_animation_id, 7);
    assert_eq!(activations[1].activate_radius_metres, Some(6.8));
    assert_eq!(activations[1].task_id_to_place, Some(1610));
}

#[test]
fn tba_activation_fields_fail_closed_when_missing_or_malformed() {
    let missing_anim = generic_tba_fields(0.5)
        .into_iter()
        .filter(|field| field.name != "Activate Anim")
        .collect();
    let error = try_runtime_from(vec![record(33, "GenericTBA", missing_anim)])
        .expect_err("missing activate anim");

    assert!(
        error.reason().contains("Activate Anim"),
        "{}",
        error.reason()
    );

    let negative_radius = try_runtime_from(vec![record(
        34,
        "PlaceExplosiveTBA",
        place_explosive_fields(-1.0, 1610),
    )])
    .expect_err("negative activate radius");

    assert!(
        negative_radius
            .reason()
            .contains("Activate radius (meters)"),
        "{}",
        negative_radius.reason()
    );

    let bad_target = try_runtime_from(vec![record(
        35,
        "PlaceExplosiveTBA",
        place_explosive_fields(0.75, -2),
    )])
    .expect_err("invalid placement target id");

    assert!(
        bad_target.reason().contains("Task ID to place"),
        "{}",
        bad_target.reason()
    );
}

/// Builds computer-map highlight fields with one authored expression source.
fn computer_hilight_fields(expression_source: &str) -> Vec<crate::mission::GameplayField> {
    vec![
        crate::tests::gameplay_fields::gameplay_position("Position", 100.0, 200.0, 300.0),
        expression("Hilight", expression_source),
        crate::tests::gameplay_fields::gameplay_text("TaskID", "94 1700-1702"),
        crate::tests::gameplay_fields::gameplay_text("Click to select sprite", "COMPUTER:h_1.spr"),
        crate::tests::gameplay_fields::gameplay_text("Marker mesh", "MARKER_NONE"),
        crate::tests::gameplay_fields::gameplay_text("Marker color", "MARKER_COLOR_NONE"),
        crate::tests::gameplay_fields::gameplay_text("Title text resource", "TITLE_KEY"),
        crate::tests::gameplay_fields::gameplay_text("Info text resource", "INFO_KEY"),
    ]
}

#[test]
fn computer_hilight_evaluates_expression_and_preserves_marker_fields() {
    let mut runtime = runtime_from(vec![record(
        70,
        "ComputerHilight",
        computer_hilight_fields("external.hilight"),
    )]);

    set_bool_symbol(&mut runtime, "external.hilight", false);
    runtime.step().expect("hidden marker step");

    let hidden = runtime.computer_highlights();

    assert_eq!(hidden.len(), 1);
    assert!(!hidden[0].active);
    assert_eq!(hidden[0].task_id, 70);
    assert_eq!(hidden[0].target_task_ids, vec![94, 1700, 1701, 1702]);
    assert_eq!(hidden[0].click_sprite, "COMPUTER:h_1.spr");
    assert_eq!(hidden[0].marker_mesh, "MARKER_NONE");
    assert_eq!(hidden[0].marker_color, "MARKER_COLOR_NONE");
    assert_eq!(hidden[0].title_text_resource, "TITLE_KEY");
    assert_eq!(hidden[0].info_text_resource, "INFO_KEY");

    set_bool_symbol(&mut runtime, "external.hilight", true);
    runtime.step().expect("visible marker step");
    assert!(runtime.computer_highlights()[0].active);
}

#[test]
fn computer_hilight_fails_closed_on_missing_required_fields() {
    let missing_mesh = computer_hilight_fields("1")
        .into_iter()
        .filter(|field| field.name != "Marker mesh")
        .collect();
    let error = try_runtime_from(vec![record(71, "ComputerHilight", missing_mesh)])
        .expect_err("missing marker mesh");

    assert!(error.reason().contains("Marker mesh"), "{}", error.reason());
}

/// Builds HumanPlayerInput fields with one map-computer expression source.
fn human_input_fields(
    record: bool,
    playback: bool,
    expression_source: &str,
) -> Vec<crate::mission::GameplayField> {
    vec![
        bool_field("Record", record),
        bool_field("Playback", playback),
        crate::tests::gameplay_fields::gameplay_text("File", "missions/level1/humanrec/start"),
        expression("Mapcomputer on expression", expression_source),
    ]
}

#[test]
fn human_player_input_rounds_mapcomputer_expression() {
    let mut runtime = runtime_from(vec![record(
        72,
        "HumanPlayerInput",
        human_input_fields(false, false, "external.map_task"),
    )]);

    runtime.set_symbol("external.map_task", Scalar::Float { value: 3.5 });
    runtime.step().expect("map computer step");
    assert_eq!(runtime.map_computer_task(), Some(4));

    runtime.set_symbol("external.map_task", Scalar::Float { value: 2.6 });
    runtime.step().expect("map computer step");
    assert_eq!(runtime.map_computer_task(), Some(3));

    let mut empty = runtime_from(vec![record(
        73,
        "HumanPlayerInput",
        human_input_fields(false, false, ""),
    )]);
    empty.step().expect("empty map computer step");
    assert_eq!(empty.map_computer_task(), Some(1));
}

#[test]
fn human_player_input_defaults_and_fails_closed_on_unsupported_recording() {
    let mut runtime = runtime_from(vec![record(
        74,
        "HumanPlayerInput",
        human_input_fields(false, false, ""),
    )]);
    runtime.step().expect("empty expression step");
    assert_eq!(runtime.map_computer_task(), Some(1));

    let record_error = try_runtime_from(vec![record(
        75,
        "HumanPlayerInput",
        human_input_fields(true, false, ""),
    )])
    .expect_err("recording flag");
    assert!(
        record_error.reason().contains("recording/playback"),
        "{}",
        record_error.reason()
    );

    let missing_file = human_input_fields(false, false, "1")
        .into_iter()
        .filter(|field| field.name != "File")
        .collect();
    let file_error = try_runtime_from(vec![record(76, "HumanPlayerInput", missing_file)])
        .expect_err("missing input file field");
    assert!(
        file_error.reason().contains("File"),
        "{}",
        file_error.reason()
    );
}

/// Builds AIStationaryGunHolder fields with authored expressions and view cone.
fn ai_gun_holder_fields(team_expression: &str) -> Vec<crate::mission::GameplayField> {
    vec![
        expression("On expression", "external.holder_on"),
        expression("Team expression", team_expression),
        float_field("Viewcone Alpha", 120.0),
        float_field("Viewcone Gamma", 360.0),
        float_field("Viewcone Length", 25.0),
    ]
}

#[test]
fn ai_gun_holder_evaluates_team_and_viewcone_fields() {
    let mut runtime = runtime_from(vec![record(
        80,
        "AIStationaryGunHolder",
        ai_gun_holder_fields("external.holder_team"),
    )]);

    set_bool_symbol(&mut runtime, "external.holder_on", true);
    runtime.set_symbol("external.holder_team", Scalar::Float { value: 2.6 });
    runtime.step().expect("holder step");

    let holders = runtime.ai_gun_holder_states();

    assert_eq!(holders.len(), 1);
    assert_eq!(holders[0].task_id, 80);
    assert!(holders[0].active);
    assert_eq!(holders[0].team, 3);
    assert_eq!(holders[0].viewcone_alpha_degrees, 120.0);
    assert_eq!(holders[0].viewcone_gamma_degrees, 360.0);
    assert_eq!(holders[0].viewcone_length_metres, 25.0);
}

#[test]
fn ai_gun_holder_fails_closed_on_missing_team_expression() {
    let missing_team = ai_gun_holder_fields("external.holder_team")
        .into_iter()
        .filter(|field| field.name != "Team expression")
        .collect();
    let error = try_runtime_from(vec![record(81, "AIStationaryGunHolder", missing_team)])
        .expect_err("missing team expression");

    assert!(
        error.reason().contains("Team expression"),
        "{}",
        error.reason()
    );
}
