//! Material-driven player footstep, landing and rain sound tests.

use crate::player::{CollisionWorld, PlayerInput, WorldVector};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, ambient_area_task_values, build_script, declaration_args, float,
    graph_args, nested, sound_definition_args, symbol, task_new_args, text,
};

use super::loader::{session_with_objects, session_with_objects_and_sound_script};

/// Builds one flat fixture call with a dynamic name.
fn flat_call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Collects transient sound sample keys for one walking session run.
fn collect_walking_sounds(
    session: &mut crate::GameplaySession,
    world: &CollisionWorld,
) -> Vec<String> {
    let mut samples = Vec::new();

    for _ in 0..300 {
        session
            .step(
                &PlayerInput {
                    forward: true,
                    ..PlayerInput::default()
                },
                &[],
                world,
            )
            .expect("walking step");
        samples.extend(
            session
                .drain_transient_sound_requests()
                .into_iter()
                .map(|request| request.sample_key),
        );
    }

    samples
}

/// Jumps once and collects transient landing sounds emitted during the fall.
fn collect_landing_sounds(
    session: &mut crate::GameplaySession,
    world: &CollisionWorld,
) -> Vec<String> {
    let mut landing = Vec::new();

    session
        .step(
            &PlayerInput {
                jump: true,
                ..PlayerInput::default()
            },
            &[],
            world,
        )
        .expect("jump step");

    let takeoff = session.drain_transient_sound_requests();

    assert!(
        takeoff
            .iter()
            .any(|request| request.sample_key == "jump_1" || request.sample_key == "JUMP_1"),
        "{takeoff:?}"
    );

    for _ in 0..240 {
        session
            .step(&PlayerInput::default(), &[], world)
            .expect("fall step");
        landing.extend(
            session
                .drain_transient_sound_requests()
                .into_iter()
                .map(|request| request.sample_key),
        );

        if !landing.is_empty() {
            break;
        }
    }

    landing
}

/// Builds one flat floor triangle at a chosen height and material.
fn floor_triangle(y: f64, material: i16) -> crate::player::CollisionTriangle {
    crate::player::CollisionTriangle {
        first: WorldVector::new(-9.0, y, 9.0),
        second: WorldVector::new(9.0, y, 9.0),
        third: WorldVector::new(-9.0, y, -9.0),
        material,
    }
}

fn material_floor_world(material: i16) -> CollisionWorld {
    CollisionWorld::from_triangles(vec![floor_triangle(0.0, material)])
}

/// Collects walking sounds for one authored surface material fixture.
fn material_walking_sounds(material: i16) -> Vec<String> {
    let (_temp, _root, mut session) = walking_session();
    let world = material_floor_world(material);

    collect_walking_sounds(&mut session, &world)
}

fn walking_session() -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    crate::GameplaySession,
) {
    let (temp, root, result) = session_with_objects(Vec::new());

    (temp, root, result.expect("load session"))
}

fn rain_effect_calls() -> Vec<ScriptCall> {
    vec![
        flat_call(
            "Task_DeclareParameters",
            declaration_args(
                "RainEffect",
                &[
                    ("Is Rain", "bool8"),
                    ("Traceline start", "Real32"),
                    ("Traceline end", "Real32"),
                    ("Is Active", "VarString"),
                    ("Rain Alpha", "Real32"),
                ],
            ),
        ),
        flat_call(
            "Task_New",
            task_new_args(
                10,
                "RainEffect",
                &[
                    symbol("TRUE"),
                    float(50.0),
                    float(20.0),
                    text("TRUE"),
                    float(0.2),
                ],
            ),
        ),
    ]
}

#[test]
fn footsteps_follow_authored_locomotion_clip_event_timing() {
    let (_temp, _root, mut session) = walking_session();
    let world = material_floor_world(0);
    let input = PlayerInput {
        forward: true,
        ..PlayerInput::default()
    };
    let mut first_footstep_tick = None;

    for tick in 0..5 {
        let frame = session.step(&input, &[], &world).expect("walk step");

        if frame.player.motion_events.iter().any(|event| {
            matches!(
                event.kind,
                crate::player::PlayerMotionEventKind::Footstep { .. }
            )
        }) {
            first_footstep_tick = Some(tick);
            break;
        }
    }

    assert_eq!(first_footstep_tick, Some(2));
}

/// Asserts every walking sample resolved the ground material's footstep bank.
fn assert_ground_footsteps(samples: &[String]) {
    assert!(!samples.is_empty());
    assert!(
        samples
            .iter()
            .all(|sample| sample.starts_with("step_ground_")),
        "{samples:?}"
    );
}

#[test]
fn footsteps_use_the_surface_material_under_the_player() {
    let samples = material_walking_sounds(1);

    assert_ground_footsteps(&samples);
}

#[test]
fn footsteps_resolve_authored_material_from_detailed_layer_below_player_hull() {
    let (_temp, _root, mut session) = walking_session();
    let mut world = CollisionWorld::from_triangles(vec![floor_triangle(0.0, 1)]);

    world.add_player_triangles(vec![floor_triangle(0.1, 0)]);

    let samples = collect_walking_sounds(&mut session, &world);

    assert_ground_footsteps(&samples);
}

#[test]
fn jump_takeoff_plays_authored_jump_sound_once_per_edge() {
    let sound_script = build_script(&[
        flat_call(
            "DefineSound",
            sound_definition_args("jump_1", "JUMP_1", false),
        ),
        flat_call("DefineGraph", graph_args()),
    ]);
    let (_temp, _root, result) =
        session_with_objects_and_sound_script(Vec::new(), Some(sound_script));
    let mut session = result.expect("load jump sound session");
    let world = material_floor_world(0);
    let jump = PlayerInput {
        jump: true,
        ..PlayerInput::default()
    };

    session.step(&jump, &[], &world).expect("jump takeoff step");

    let takeoff = session.drain_transient_sound_requests();

    assert_eq!(takeoff.len(), 1, "{takeoff:?}");
    assert_eq!(takeoff[0].sample_key, "JUMP_1");
    assert!(!takeoff[0].spatial.looping);

    session
        .step(&jump, &[], &world)
        .expect("held jump airborne step");

    assert!(session.drain_transient_sound_requests().is_empty());
}

#[test]
fn player_motion_emits_authored_material_footstep_landing_and_rain_sounds() {
    let (_temp, _root, mut session) = walking_session();
    let world = material_floor_world(0);
    let samples = collect_walking_sounds(&mut session, &world);

    assert!(!samples.is_empty());
    assert!(samples.iter().all(|sample| sample.starts_with("step_")));

    let (_temp, _root, mut session) = walking_session();
    let landing = collect_landing_sounds(&mut session, &world);

    assert_eq!(landing, vec!["land".to_owned()]);

    let (_temp, _root, result) = session_with_objects(rain_effect_calls());
    let mut session = result.expect("load rain session");
    let rainy_samples = collect_walking_sounds(&mut session, &world);

    assert!(
        rainy_samples
            .iter()
            .any(|sample| sample.starts_with("walk_rain_"))
    );
    assert!(!rainy_samples.iter().any(|sample| sample == "rain"));
    assert!(
        rainy_samples
            .iter()
            .any(|sample| sample.starts_with("step_"))
    );
}

/// Builds the authored wet-footstep and ambient-rain sound definitions.
fn wet_footstep_sound_script() -> Vec<u8> {
    let mut calls = Vec::new();

    for index in 1..=6 {
        calls.push(flat_call(
            "DefineSound",
            sound_definition_args(
                &format!("walk_rain_{index}"),
                &format!("WALK_RAIN_{index}"),
                false,
            ),
        ));
    }

    calls.push(flat_call(
        "DefineSound",
        sound_definition_args("rain_2", "RAIN_2", true),
    ));

    build_script(&calls)
}

#[test]
fn wet_footsteps_use_non_looping_walk_rain_slots_not_ambient_rain_beds() {
    let (_temp, _root, result) = session_with_objects_and_sound_script(
        rain_effect_calls(),
        Some(wet_footstep_sound_script()),
    );
    let mut session = result.expect("load wet footstep sound session");
    let world = material_floor_world(0);
    let input = PlayerInput {
        forward: true,
        ..PlayerInput::default()
    };
    let mut rain_requests = Vec::new();

    for _ in 0..300 {
        session.step(&input, &[], &world).expect("wet walk step");

        for request in session.drain_transient_sound_requests() {
            if request.sample_key.starts_with("WALK_RAIN_") || request.sample_key == "RAIN_2" {
                rain_requests.push(request);
            }
        }
    }

    assert!(!rain_requests.is_empty());
    assert!(rain_requests.iter().all(|request| {
        request.sample_key.starts_with("WALK_RAIN_")
            && !request.spatial.looping
            && request.mix.channel == crate::sound::SoundChannel::Effects
    }));
}

/// Builds raw `AmbientArea` declarations and one task per sound list.
fn ambient_area_calls(sound_defs: &[&str]) -> Vec<ScriptCall> {
    let mut calls = vec![flat_call(
        "Task_DeclareParameters",
        declaration_args(
            "AmbientArea",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Size", "Real64x3"),
                ("Min Delay", "Real64"),
                ("Random wait", "Real64"),
                ("SoundDef", "String256"),
            ],
        ),
    )];

    for sound_def in sound_defs {
        calls.push(flat_call(
            "Task_New",
            task_new_args(-1, "AmbientArea", &ambient_area_task_values(sound_def)),
        ));
    }

    calls
}

/// Builds one non-looping and one looping ambient-area sound definition.
fn ambient_area_sound_script() -> Vec<u8> {
    build_script(&[
        flat_call(
            "DefineSound",
            sound_definition_args("dog_01", "DOG_01", false),
        ),
        flat_call(
            "DefineSound",
            sound_definition_args("wind_1", "WIND_1", true),
        ),
    ])
}

#[test]
fn ambient_area_beds_honor_authored_looping_flags() {
    let (_temp, _root, result) = session_with_objects_and_sound_script(
        ambient_area_calls(&["dog_01", "wind_1"]),
        Some(ambient_area_sound_script()),
    );
    let mut session = result.expect("load ambient sound session");

    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("ambient session step");

    let requests = session.sound_playback_requests();

    assert_eq!(requests.len(), 2, "{requests:?}");

    let dog = requests
        .iter()
        .find(|request| request.sample_key == "DOG_01")
        .expect("dog one-shot ambient request");
    let wind = requests
        .iter()
        .find(|request| request.sample_key == "WIND_1")
        .expect("wind looping ambient request");

    assert!(!dog.spatial.looping, "one-shot dog bark must not loop");
    assert!(wind.spatial.looping, "looping wind bed must loop");
}

/// Builds one `DefineSound` call with a raw z-up offset.
fn sound_with_raw_offset(name: &str, sample: &str, offset: (f32, f32, f32)) -> ScriptCall {
    let mut args = sound_definition_args(name, sample, false);

    args[2] = float(offset.0);
    args[3] = float(offset.1);
    args[4] = float(offset.2);

    flat_call("DefineSound", args)
}

/// Collects the first ambient request position and matching listener camera.
fn ambient_request_position(
    sound_name: &str,
    sound_script: Vec<u8>,
) -> (crate::player::WorldVector, crate::player::WorldVector) {
    let (_temp, _root, result) = session_with_objects_and_sound_script(
        ambient_area_calls(&[sound_name]),
        Some(sound_script),
    );
    let mut session = result.expect("load ambient offset session");

    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("ambient offset step");

    let camera = session.camera_pose().position;
    let requests = session.sound_playback_requests();

    assert_eq!(requests.len(), 1, "{requests:?}");

    (camera, requests[0].spatial.position)
}

#[test]
fn ambient_root_leaf_ignores_authored_offset() {
    let script = build_script(&[sound_with_raw_offset(
        "heli_by_01",
        "HELI_BY",
        (24_260_572.0, -56_117_744.0, 174_477_020.0),
    )]);
    let (camera, position) = ambient_request_position("heli_by_01", script);

    assert!(
        position.minus(camera).length() < 1.0e-6,
        "root leaf offset must be overwritten by SetSoundInstancePosition: {position:?}"
    );
}

#[test]
fn ambient_group_child_applies_raw_offset_in_local_metres() {
    let child = flat_call(
        "DefineSound",
        sound_with_raw_offset(
            "offset_child",
            "CHILD",
            (29_519.0, -479.049_68, 1_523.862_4),
        )
        .args,
    );
    let script = build_script(&[flat_call(
        "DefineGroup",
        vec![text("radardishsounds"), nested(vec![child])],
    )]);
    let (camera, position) = ambient_request_position("radardishsounds", script);
    let delta = position.minus(camera);

    assert!((delta.x - 29_519.0 / 4096.0).abs() < 1.0e-5, "{delta:?}");
    assert!((delta.y - 1_523.862_4 / 4096.0).abs() < 1.0e-5, "{delta:?}");
    assert!((delta.z - 479.049_68 / 4096.0).abs() < 1.0e-5, "{delta:?}");
}
