//! Loaded stationary-gun mount, aim, fire and fail-closed data tests.

use crate::GameplaySession;
use crate::player::{CameraMode, CollisionWorld, PlayerInput, WorldVector};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, corpus_session, float, int, task_new_args, text,
};
use crate::tests::loader::session_with_objects;

/// Builds one synthetic top-level QVM callback call.
fn flat_call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Builds synthetic stationary-gun fields in authored task order.
fn stationary_gun_fields(
    weapon_id: &str,
    max_up: f32,
    max_down: f32,
    max_sideways: f32,
    ammo: i32,
) -> Vec<FixtureArg> {
    vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("holder"),
        text(weapon_id),
        float(max_up),
        float(max_down),
        float(max_sideways),
        int(ammo),
    ]
}

/// Loads one synthetic session containing one stationary gun task.
fn session_with_stationary_gun(
    fields: Vec<FixtureArg>,
) -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    Result<GameplaySession, crate::GameplayError>,
) {
    let call = flat_call("Task_New", task_new_args(8, "StationaryGun", &fields));

    session_with_objects(vec![call])
}

/// Steps one synthetic session with supplied input and default world.
fn step(session: &mut GameplaySession, input: PlayerInput) {
    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("gameplay step");
}

/// Asserts mounting, loaded aim clamps and mounted camera state.
fn assert_mount_and_aim(session: &mut GameplaySession) {
    let mut interact = PlayerInput::default();

    interact.interact = true;
    step(session, interact);

    assert_eq!(session.stationary_gun_mount().task_id, Some(8));
    assert_eq!(session.stationary_gun_mount().ammo, 2);
    assert_eq!(
        session
            .stationary_gun_mount()
            .limits()
            .expect("limits")
            .max_sideways_degrees,
        20.0
    );
    assert!(matches!(
        session.camera_pose().mode,
        CameraMode::StationaryGun { .. }
    ));

    session.look(100.0, 100.0);

    let mount = session.stationary_gun_mount();
    assert_eq!(mount.pitch_degrees, 10.0);
    assert!((mount.yaw_degrees - 110.0).abs() < 1.0e-6);
    session.look(-200.0, -100.0);

    let mount = session.stationary_gun_mount();
    assert_eq!(mount.pitch_degrees, -5.0);
    assert!((mount.yaw_degrees - 70.0).abs() < 1.0e-6);
}

/// Asserts mounted firing consumes rounds and dismounts on jump.
fn assert_mounted_fire_and_dismount(session: &mut GameplaySession) {
    let mut fire = PlayerInput::default();
    fire.fire = true;
    step(session, fire);
    assert_eq!(session.stationary_gun_mount().ammo, 1);

    let release = PlayerInput::default();

    for _ in 0..6 {
        step(session, release);
    }

    step(session, fire);
    assert_eq!(session.stationary_gun_mount().ammo, 0);

    let mut eject = PlayerInput::default();
    eject.jump = true;
    step(session, eject);
    assert!(!session.stationary_gun_mount().mounted());
}

#[test]
fn loaded_stationary_gun_mounts_aims_and_consumes_authored_ammo() {
    let (_temp, _root, result) = session_with_stationary_gun(stationary_gun_fields(
        "WEAPON_ID_GLOCK",
        10.0,
        -5.0,
        20.0,
        2,
    ));
    let mut session = result.expect("session");

    assert_mount_and_aim(&mut session);
    assert_mounted_fire_and_dismount(&mut session);
}

#[test]
fn malformed_stationary_gun_weapon_or_limits_fail_closed() {
    let (_temp, _root, unknown) = session_with_stationary_gun(stationary_gun_fields(
        "WEAPON_ID_MISSING",
        10.0,
        -5.0,
        20.0,
        2,
    ));
    let error = unknown.expect_err("unknown weapon must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::UnknownDefinition);
    assert!(error.reason().contains("WEAPON_ID_MISSING"));

    let (_temp, _root, negative_ammo) = session_with_stationary_gun(stationary_gun_fields(
        "WEAPON_ID_GLOCK",
        10.0,
        -5.0,
        20.0,
        -2,
    ));
    let error = negative_ammo.expect_err("invalid ammo must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Ammo"));

    let (_temp, _root, negative_side) = session_with_stationary_gun(stationary_gun_fields(
        "WEAPON_ID_GLOCK",
        10.0,
        -5.0,
        -1.0,
        2,
    ));
    let error = negative_side.expect_err("invalid limits must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("aim limits"));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level7_stationary_gun_uses_loaded_weapon_ammo_and_limits() {
    let mut session = corpus_session("location0/level7");
    let expected_weapon = session
        .definitions()
        .weapon_by_script_constant("WEAPON_ID_M2HB")
        .expect("M2HB definition")
        .identity
        .weapon_id;

    assert!(session.mount_stationary_gun(3301).expect("mount gun"));

    let mount = session.stationary_gun_mount();
    let limits = mount.limits().expect("loaded limits");

    assert_eq!(mount.task_id, Some(3301));
    assert_eq!(mount.ammo, 10000);
    assert_eq!(limits.max_pitch_degrees, 25.0);
    assert_eq!(limits.min_pitch_degrees, -15.0);
    assert_eq!(limits.max_sideways_degrees, 75.0);
    assert!(expected_weapon >= 0);

    let base_yaw = mount.yaw_degrees;
    session.look(1000.0, 1000.0);

    let mount = session.stationary_gun_mount();
    let yaw_delta = (mount.yaw_degrees - base_yaw).rem_euclid(360.0);

    assert!((yaw_delta - 75.0).abs() < 1.0e-4);
    assert_eq!(mount.pitch_degrees, 25.0);

    let mut fire = PlayerInput::default();
    fire.fire = true;
    step(&mut session, fire);
    assert_eq!(session.stationary_gun_mount().ammo, 9999);
}
