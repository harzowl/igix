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

fn material_floor_world() -> CollisionWorld {
    CollisionWorld::from_triangles(vec![crate::player::CollisionTriangle {
        first: WorldVector::new(-10.0, 0.0, 10.0),
        second: WorldVector::new(10.0, 0.0, 10.0),
        third: WorldVector::new(0.0, 0.0, -10.0),
        material: 0,
    }])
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
fn player_motion_emits_authored_material_footstep_landing_and_rain_sounds() {
    let (_temp, _root, result) = session_with_objects(Vec::new());
    let mut session = result.expect("load session");
    let world = material_floor_world();
    let samples = collect_walking_sounds(&mut session, &world);

    assert!(!samples.is_empty());
    assert!(samples.iter().all(|sample| sample.starts_with("step_")));

    let (_temp, _root, result) = session_with_objects(Vec::new());
    let mut session = result.expect("load landing session");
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
