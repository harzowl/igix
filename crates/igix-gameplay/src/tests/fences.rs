//! Electric-fence task expression, geometry and shock runtime tests.

use igix_core::MissionPath;

use crate::GameplaySession;
use crate::player::{FenceHazard, WorldVector};
use crate::tests::fixtures::{
    ScriptCall, build_script, declaration_args, float, player_general_args, task_new_args, text,
    write_root,
};
use crate::tests::loader::{player_fixture_script_with_general, root_files};

/// Builds one top-level synthetic callback call.
fn flat_call(name: &'static str, args: Vec<crate::tests::fixtures::FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Builds one synthetic Fence task `Task_New` callback.
fn fence_call(expression: &str) -> ScriptCall {
    flat_call(
        "Task_New",
        task_new_args(
            55,
            "Fence",
            &[
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                text("302_01_1"),
                text(expression),
            ],
        ),
    )
}

/// Builds one synthetic session with authored fence shock limit and expression.
fn fence_session(expression: &str) -> (tempfile::TempDir, GameplaySession) {
    let mut general = player_general_args();

    general[7] = float(3.0);
    general[8] = float(0.5);

    let mut files = root_files();

    for (path, bytes) in &mut files {
        if *path == "humanplayer/humanplayer.qvm" {
            *bytes = player_fixture_script_with_general(general.clone());
        }

        if *path == "missions/location0/level1/objects.qvm" {
            *bytes = build_script(&[
                flat_call(
                    "Task_DeclareParameters",
                    declaration_args(
                        "Fence",
                        &[
                            ("Position", "ObjectPos"),
                            ("Gamma", "Angle"),
                            ("Model", "String16"),
                            ("Electric Expression", "VarString"),
                        ],
                    ),
                ),
                fence_call(expression),
            ]);
        }
    }

    let (temp, root) = write_root(&files);
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");
    let session = GameplaySession::builder()
        .root(&root)
        .mission_path(&mission)
        .spawn_position(WorldVector::ZERO)
        .spawn_yaw(0.0)
        .build()
        .expect("load fence session");

    (temp, session)
}

/// Builds one horizontal fence slab through the player spawn point.
fn horizontal_fence(raw_task_index: usize) -> FenceHazard {
    FenceHazard {
        raw_task_index,
        origin: WorldVector::ZERO,
        length_min_metres: -1.0,
        length_max_metres: 1.0,
        length_axis: WorldVector::new(1.0, 0.0, 0.0),
        lateral_axis: WorldVector::new(0.0, 0.0, 1.0),
        up_axis: WorldVector::new(0.0, 1.0, 0.0),
    }
}

#[test]
fn active_fence_shocks_player_with_loaded_limit_and_cooldown() {
    let (_temp, mut session) = fence_session("TRUE");
    let raw_task_index = session.mission().static_state.fences[0]
        .header
        .raw_task_index;

    session.set_fence_hazards(vec![horizontal_fence(raw_task_index)]);

    let frame = session
        .step(&Default::default(), &[], &Default::default())
        .expect("first fence tick");

    assert!((frame.player.hud.health - 2.5).abs() < 1.0e-6);
    assert!(
        session
            .drain_transient_sound_requests()
            .iter()
            .any(|request| request.sample_key == "elfence_spark1")
    );

    for _ in 0..44 {
        let frame = session
            .step(&Default::default(), &[], &Default::default())
            .expect("locked fence tick");

        assert!((frame.player.hud.health - 2.5).abs() < 1.0e-6);
    }

    let frame = session
        .step(&Default::default(), &[], &Default::default())
        .expect("rearmed fence tick");

    assert!((frame.player.hud.health - 2.0).abs() < 1.0e-6);
}

#[test]
fn inactive_fence_expression_does_not_shock() {
    let (_temp, mut session) = fence_session("FALSE");
    let raw_task_index = session.mission().static_state.fences[0]
        .header
        .raw_task_index;

    session.set_fence_hazards(vec![horizontal_fence(raw_task_index)]);

    for _ in 0..3 {
        let frame = session
            .step(&Default::default(), &[], &Default::default())
            .expect("inactive fence tick");

        assert!((frame.player.hud.health - 3.0).abs() < 1.0e-6);
    }
}

#[test]
fn fence_geometry_rejects_mismatched_raw_task_and_boundaries() {
    let (_temp, mut session) = fence_session("TRUE");

    session.set_fence_hazards(vec![horizontal_fence(9999)]);

    let error = session
        .step(&Default::default(), &[], &Default::default())
        .expect_err("mismatched fence hazard");

    assert_eq!(error.kind(), crate::GameplayErrorKind::UnknownDefinition);

    let fence = horizontal_fence(0);

    assert!(fence.contains_point(WorldVector::new(0.0, 1.0, 0.0)));
    assert!(!fence.contains_point(WorldVector::new(1.4, 1.0, 0.0)));
    assert!(!fence.contains_point(WorldVector::new(0.0, 1.0, 0.31)));
    assert!(!fence.contains_point(WorldVector::new(0.0, 3.1, 0.0)));
}
