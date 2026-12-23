//! Synthetic tests for remaining native script families and task catalogs.

use igix_mission::{MagicObjectDefinition, MagicObjectParameters, ScriptTaskCatalog};

use crate::definitions::definition_runtime;
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, build_script, declaration_args, float, int, symbol, task_new_args,
    text, write_root,
};
use crate::tests::script_helpers::{call, run_calls};

fn physics_args(task_type: &str, model: &str) -> Vec<FixtureArg> {
    vec![
        symbol(task_type),
        int(0),
        float(1.0),
        float(2.0),
        float(3.0),
        float(4.0),
        text("Limo"),
        text("Long limousine"),
        text(model),
        int(1),
        int(4),
        int(0),
        int(0),
        float(0.1),
        float(0.2),
        float(0.3),
        float(4.5),
        float(0.25),
        int(77),
        text("extra"),
    ]
}

fn subtitle_text_args() -> Vec<FixtureArg> {
    vec![
        int(0),
        text("Mission failed"),
        int(120),
        int(240),
        float(1.0),
        float(0.5),
        float(0.25),
        symbol("TRUE"),
        float(0.0),
        float(1.0),
        int(1),
        float(2.0),
        int(0),
        float(0.0),
    ]
}

fn config_calls() -> Vec<ScriptCall> {
    vec![
        call("GOStart", vec![int(0)]),
        call("GOContentControlPW", vec![text("secret")]),
        call("GOPlayer", vec![text("Joe")]),
        call("GOActiveMission", vec![int(3)]),
        call(
            "GOInRemap",
            vec![symbol("MoveLeft"), symbol("KEYBOARD"), symbol("KEY_LEFT")],
        ),
        call("GOInMouInv", vec![int(1)]),
        call("GOInMouSens", vec![float(0.5)]),
        call("GOGfxDisp", vec![int(800), int(600), int(32)]),
        call("GOGfxDevice", vec![text("Device")]),
        call("GOGfxGamma", vec![int(1)]),
        call("GOGfxPerformance", vec![int(4)]),
        call("GOGameLang", vec![symbol("FRENCH")]),
        call("GOGameDiff", vec![symbol("GD_3")]),
        call("GOIsBlood", vec![symbol("FALSE")]),
        call("GOSoundSpeech", vec![int(1), float(0.5)]),
        call("GOSoundMusic", vec![int(0), float(0.25)]),
        call("GOSoundFX", vec![int(1), float(0.75)]),
    ]
}

fn assert_config_profile(profile: &crate::definitions::PlayerProfile) {
    assert_eq!(profile.player_core.name, "Joe");
    assert_eq!(profile.player_core.active_mission, 3);
    assert_eq!(profile.player_core.remaps.len(), 1);
    assert_eq!(profile.player_core.remaps[0].action, "MoveLeft");
    assert_eq!(profile.player_core.remaps[0].device, "KEYBOARD");
    assert_eq!(profile.player_core.remaps[0].key, "KEY_LEFT");
    assert_eq!(profile.player_mouse.mouse_invert, 1);
    assert!((profile.player_mouse.mouse_sensitivity - 0.5).abs() < 1.0e-6);
    assert_eq!(
        (
            profile.player_display.display_width,
            profile.player_display.display_height,
            profile.player_display.display_bpp
        ),
        (800, 600, 32)
    );
    assert_eq!(profile.player_core.graphics_device, "Device");
    assert_eq!(profile.player_core.performance, 4);
    assert_eq!(profile.player_core.language, "FRENCH");
    assert_eq!(profile.player_core.difficulty, "GD_3");
    assert!(!profile.player_core.blood_enabled);
    assert!(profile.player_speech.speech_enabled);
    assert!((profile.player_speech.speech_volume - 0.5).abs() < 1.0e-6);
    assert!(!profile.player_music.music_enabled);
    assert!((profile.player_music.music_volume - 0.25).abs() < 1.0e-6);
    assert!(profile.player_fx.fx_enabled);
    assert!((profile.player_fx.fx_volume - 0.75).abs() < 1.0e-6);
}

#[test]
fn config_script_builds_player_profile_and_options() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(&mut runtime, "config.qvm", &config_calls()).expect("config profile");

    let catalog = std::mem::take(&mut runtime.state_mut().core_state.profiles);

    assert_eq!(catalog.active_index, 0);
    assert_eq!(catalog.content_control_password, "secret");
    assert_eq!(catalog.profiles.len(), 1);
    assert_config_profile(&catalog.profiles[0]);
}

fn assert_physics_object(object: &crate::definitions::PhysicsObjectDefinition) {
    assert_eq!(
        object.task_type,
        crate::DataValue::Symbol {
            name: "TASKTYPE_CAR".to_owned()
        }
    );
    assert_eq!(object.spec.variant, 0);
    assert_eq!(
        (
            object.spec.primary_tuning,
            object.spec.secondary_tuning,
            object.spec.tertiary_tuning,
            object.spec.quaternary_tuning
        ),
        (1.0, 2.0, 3.0, 4.0)
    );
    assert_eq!(object.spec.name, "Limo");
    assert_eq!(object.spec.description, "Long limousine");
    assert_eq!(object.spec.model, "616_01_1");
    assert_eq!(object.spec.bones.len(), 1);
    assert_eq!(
        object.spec.bones[0],
        crate::definitions::PhysicsBone {
            kind: 4,
            attachment: 0,
            flags: 0,
            x: 0.1,
            y: 0.2,
            z: 0.3,
        }
    );
    assert_eq!(
        (object.spec.penultimate_tuning, object.spec.final_tuning),
        (4.5, 0.25)
    );
    assert_eq!(object.spec.payload.len(), 2);
}

#[test]
fn physics_object_callbacks_parse_bones_and_reject_duplicates() {
    let mut runtime = definition_runtime().expect("runtime");
    let valid = call(
        "DefinePhysicsObjType",
        physics_args("TASKTYPE_CAR", "616_01_1"),
    );

    run_calls(&mut runtime, "physicsobj/cars/Limo/car.qvm", &[valid]).expect("physics definition");

    let objects = runtime.state().core_state.physics_objects.clone();

    assert_eq!(objects.len(), 1);
    assert_physics_object(&objects[0]);

    let duplicate = call(
        "DefinePhysicsObjType",
        physics_args("TASKTYPE_CAR", "616_01_1"),
    );
    let error = run_calls(&mut runtime, "physicsobj/cars/Limo/car.qvm", &[duplicate])
        .expect_err("duplicate model");

    assert_eq!(error.kind(), crate::GameplayErrorKind::DuplicateDefinition);
}

#[test]
fn animation_trigger_callbacks_preserve_event_and_payload() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(
        &mut runtime,
        "animtrigger/animtrigger.qvm",
        &[call(
            "DefineAnimTrigger",
            vec![
                int(7),
                symbol("TASKTYPE_ANIMSOUND"),
                text("trigger.wav"),
                symbol("TRUE"),
            ],
        )],
    )
    .expect("animation trigger");

    let triggers = std::mem::take(&mut runtime.state_mut().presentation_state.anim_triggers);

    assert_eq!(triggers.len(), 1);
    assert_eq!(triggers[0].trigger_id, 7);
    assert_eq!(
        triggers[0].event_type,
        crate::definitions::AnimTriggerEventType::AnimSound
    );
    assert_eq!(triggers[0].sound_name, "trigger.wav");
    assert!(triggers[0].trigger_flag());
}

#[test]
fn animation_trigger_callback_rejects_unknown_type_and_shape() {
    let mut runtime = definition_runtime().expect("runtime");

    let unknown = call(
        "DefineAnimTrigger",
        vec![
            int(7),
            symbol("TASKTYPE_ANIMSOUND"),
            text("trigger.wav"),
            symbol("TRUE"),
        ],
    );
    let wrong_shape = call(
        "DefineAnimTrigger",
        vec![int(7), symbol("TASKTYPE_ANIMSOUND"), text("trigger.wav")],
    );
    let unknown_type = call(
        "DefineAnimTrigger",
        vec![
            int(7),
            symbol("TASKTYPE_UNKNOWN"),
            text("trigger.wav"),
            symbol("TRUE"),
        ],
    );
    run_calls(&mut runtime, "animtrigger/animtrigger.qvm", &[unknown]).expect("valid trigger");

    let error = run_calls(&mut runtime, "animtrigger/animtrigger.qvm", &[wrong_shape])
        .expect_err("short trigger");

    assert_eq!(error.kind(), crate::GameplayErrorKind::MalformedCallback);

    let error = run_calls(&mut runtime, "animtrigger/animtrigger.qvm", &[unknown_type])
        .expect_err("unknown trigger type");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
}

#[test]
fn movie_subtitle_callbacks_parse_fonts_and_text_descriptors() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(
        &mut runtime,
        "screens/intro/intro_eu.qvm",
        &[
            call(
                "MovieSubtitle_RegisterFont",
                vec![int(1), text("font1.fnt")],
            ),
            call("MovieSubtitle_RegisterText", subtitle_text_args()),
        ],
    )
    .expect("subtitle script");

    let catalog = std::mem::take(&mut runtime.state_mut().presentation_state.subtitles);

    assert_eq!(catalog.fonts.len(), 1);
    assert_eq!(catalog.fonts[0].slot, 1);
    assert_eq!(catalog.fonts[0].path, "font1.fnt");
    assert_eq!(catalog.texts.len(), 1);

    let subtitle = &catalog.texts[0];

    assert_eq!(subtitle.font_slot, 0);
    assert_eq!(subtitle.text, "Mission failed");
    assert_eq!((subtitle.x, subtitle.y), (120, 240));
    assert!((subtitle.red - 1.0).abs() < 1.0e-6);
    assert!((subtitle.green - 0.5).abs() < 1.0e-6);
    assert!((subtitle.blue - 0.25).abs() < 1.0e-6);
    assert!(subtitle.centered);
    assert_eq!(subtitle.arguments.len(), 14);

    let short = call("MovieSubtitle_RegisterText", vec![int(0), text("short")]);
    let error = run_calls(&mut runtime, "screens/intro/intro_eu.qvm", &[short])
        .expect_err("short subtitle callback");

    assert_eq!(error.kind(), crate::GameplayErrorKind::MalformedCallback);
}

#[test]
fn generic_task_and_magic_scripts_load_through_native_bindings() {
    let task_script = build_script(&[
        call(
            "Task_DeclareParameters",
            declaration_args("LevelTimer", &[("On", "VarString")]),
        ),
        call(
            "Task_New",
            task_new_args(12, "LevelTimer", &[text("FALSE")]),
        ),
    ]);
    let magic_args = vec![
        text("400_17_1"),
        text("400_17_1"),
        symbol("TASKTYPE_HATCH"),
        int(90),
    ];
    let magic_script = build_script(&[call("DefineMagicObj", magic_args)]);
    let (_temp, root) = write_root(&[
        ("lod.qvm", task_script),
        ("magicobj/editormagicobj.qvm", magic_script),
    ]);

    let tasks = ScriptTaskCatalog::builder()
        .root(&root)
        .logical_path("lod.qvm")
        .build()
        .expect("task catalog");

    assert_eq!(tasks.declarations.len(), 1);
    assert_eq!(tasks.raw_tasks.len(), 1);
    assert_eq!(tasks.raw_tasks[0].task_id, 12);
    assert_eq!(tasks.raw_tasks[0].type_name, "LevelTimer");

    let magic = MagicObjectDefinition::load_script(&root, "magicobj/editormagicobj.qvm")
        .expect("magic script");

    assert_eq!(magic.len(), 1);
    assert_eq!(magic[0].part_name, "400_17_1");
    assert_eq!(magic[0].task_type, "TASKTYPE_HATCH");
    assert_eq!(magic[0].parameters.len(), 1);
    assert_eq!(
        magic[0].behavior,
        MagicObjectParameters::Hatch {
            angle_degrees: 90.0
        }
    );
}
