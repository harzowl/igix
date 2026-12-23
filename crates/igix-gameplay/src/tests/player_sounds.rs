//! Material-driven player footstep, landing and rain sound tests.

use crate::player::{CollisionWorld, PlayerInput, WorldVector};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, declaration_args, float, symbol, task_new_args, text,
};

use super::loader::session_with_objects;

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

    assert!(rainy_samples.iter().any(|sample| sample == "rain"));
    assert!(
        rainy_samples
            .iter()
            .any(|sample| sample.starts_with("step_"))
    );
}
