//! Electric-fence task expression, geometry and shock runtime tests.

use igix_core::MissionPath;

use crate::GameplaySession;
use crate::player::{CollisionTriangle, CollisionWorld, FenceHazard, PlayerInput, WorldVector};
use crate::systems::{
    BreakableKind, BreakableObject, BreakableShard, BreakableSource, ModelEffectBasis,
};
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

/// Steps neutral ticks and asserts the player takes no further fence shock.
fn assert_fence_shock_disabled(session: &mut GameplaySession, world: &CollisionWorld, health: f32) {
    for _ in 0..46 {
        let frame = session
            .step(&PlayerInput::default(), &[], world)
            .expect("post-break fence tick");

        assert!((frame.player.hud.health - health).abs() < 1.0e-6);
    }
}

/// Builds one tagged wall directly ahead of the player camera.
fn tagged_wall_ahead(session: &GameplaySession, tag: u32) -> CollisionWorld {
    let pose = session.camera_pose();
    let forward = pose.direction.normalized();
    let right = forward.cross(WorldVector::Y_AXIS).normalized();
    let up = right.cross(forward).normalized();
    let center = pose.position.offset_by(forward.scale(2.0));
    let corner = |side: f64, rise: f64| {
        center
            .offset_by(right.scale(side * 4.0))
            .offset_by(up.scale(rise * 4.0))
    };
    let mut world = CollisionWorld::new();

    world.add_triangles_tagged(
        vec![
            CollisionTriangle {
                first: corner(-1.0, -1.0),
                second: corner(1.0, -1.0),
                third: corner(1.0, 1.0),
                material: 0,
            },
            CollisionTriangle {
                first: corner(-1.0, -1.0),
                second: corner(1.0, 1.0),
                third: corner(-1.0, 1.0),
                material: 0,
            },
        ],
        tag,
    );

    world
}

/// Builds one breakable fence descriptor matching the synthetic fence task.
fn breakable_fence(raw_task_index: usize, position: WorldVector) -> BreakableObject {
    BreakableObject {
        placement_tag: 9,
        kind: BreakableKind::Fence,
        source: BreakableSource {
            raw_task_index,
            model_instance_index: 0,
            attachment_path: Vec::new(),
            shards: vec![BreakableShard {
                model_name: "fence_shard_test".to_owned(),
                local_offset: igix_core::RenderPosition::new(0.0, 0.0, 0.0),
            }],
        },
        position,
        basis: ModelEffectBasis::identity(),
    }
}

#[test]
fn destroyed_fence_stops_shocking_player_and_emits_shards() {
    let (_temp, mut session) = fence_session("TRUE");
    let raw_task_index = session.mission().static_state.fences[0]
        .header
        .raw_task_index;
    let position = session.camera_pose().position;

    session.set_weapon_model_points(std::collections::BTreeMap::from([(1, WorldVector::ZERO)]));
    session.set_fence_hazards(vec![horizontal_fence(raw_task_index)]);
    session.set_breakable_objects(vec![breakable_fence(raw_task_index, position)]);

    let input = PlayerInput {
        fire: true,
        ..PlayerInput::default()
    };

    for _ in 0..2 {
        let world = tagged_wall_ahead(&session, 9);

        session
            .step(&input, &[], &world)
            .expect("non-lethal fence hit tick");

        assert!(session.broken_world_object_tags().is_empty());

        for _ in 0..10 {
            session
                .step(&PlayerInput::default(), &[], &world)
                .expect("fence weapon cooldown tick");
        }
    }

    let world = tagged_wall_ahead(&session, 9);
    let frame = session.step(&input, &[], &world).expect("fence shot tick");
    let health_after_break = frame.player.hud.health;

    assert_eq!(session.broken_world_object_tags(), vec![9]);
    assert!((health_after_break - 2.5).abs() < 1.0e-6);
    assert!(
        session
            .effect_model_descriptors()
            .iter()
            .any(|descriptor| descriptor.model_name == "fence_shard_test")
    );

    assert_fence_shock_disabled(&mut session, &world, health_after_break);
}
