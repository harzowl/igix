//! Player firing spread, pellets, tracer, recoil, sound and detection tests.

use tempfile::TempDir;

use crate::GameplaySession;
use crate::definitions::WeaponFireClipDurations;
use crate::player::{CollisionBox, CollisionTriangle, CollisionWorld, PlayerInput, WorldVector};
use crate::systems::{
    ActorCollisionBounds, AiAgentState, BreakableKind, BreakableObject, BreakableShard,
    BreakableSource, EffectDescriptor, ModelEffectBasis,
};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, ammo_args, build_script, float, graph_args, int, nested,
    sound_definition_args, symbol, task_new_args, text, weapon_base_args, write_root,
};
use crate::tests::loader::{
    player_fixture_script_with_cycle, root_files, session_from_fixture_root,
};

/// Builds one top-level synthetic QVM callback call.
fn flat_call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Configurable synthetic weapon fields used by player firing tests.
struct TestWeapon {
    /// Loaded `Bullets/Round` count.
    bullets_per_round: i32,

    /// Loaded `Maximum Rounds/Burst` value.
    max_rounds_per_burst: i32,

    /// Loaded `Rounds/Minute` value.
    rounds_per_minute: i32,

    /// Loaded `Minimum random spread` degrees.
    min_spread: f32,

    /// Loaded `Maximum random spread` degrees.
    max_spread: f32,

    /// Loaded fixed upward recoil degrees.
    fixed_view_change_x: f32,

    /// Loaded fixed lateral recoil degrees.
    fixed_view_change_z: f32,

    /// Loaded random upward recoil degrees.
    random_view_change_x: f32,

    /// Loaded random lateral recoil degrees.
    random_view_change_z: f32,

    /// Loaded first fire sound definition name.
    fire_sound: &'static str,

    /// Loaded second fire/loop-end sound definition name.
    fire_sound_loop_end: &'static str,

    /// Loaded AI detection range symbol.
    detection_symbol: &'static str,

    /// Loaded `Casing Model` weapon presentation stem.
    casing_model: &'static str,

    /// Loaded `Rounds/Clip` value.
    rounds_per_clip: i32,

    /// Loaded `Damage Factor` value.
    damage_factor: f32,

    /// Loaded `Penetration Power` value.
    penetration_power: f32,

    /// Loaded `Projectile Task Type` symbol.
    projectile_task_type: &'static str,
}

impl Default for TestWeapon {
    fn default() -> Self {
        Self {
            bullets_per_round: 1,
            max_rounds_per_burst: 1,
            rounds_per_minute: 1800,
            min_spread: 0.0,
            max_spread: 0.0,
            fixed_view_change_x: 0.0,
            fixed_view_change_z: 0.0,
            random_view_change_x: 0.0,
            random_view_change_z: 0.0,
            fire_sound: "",
            fire_sound_loop_end: "",
            detection_symbol: "HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE",
            casing_model: "113_01_1",
            rounds_per_clip: 17,
            damage_factor: 0.2,
            penetration_power: 1.0,
            projectile_task_type: "TASKTYPE_GUNSHOT",
        }
    }
}

/// Replaces one file payload in a synthetic root file list.
fn replace_file(files: &mut [(&'static str, Vec<u8>)], path: &str, bytes: Vec<u8>) {
    for (existing_path, payload) in files {
        if *existing_path == path {
            *payload = bytes;

            return;
        }
    }

    panic!("missing fixture root path {path}");
}

/// Builds the 47 shared weapon arguments with test-specific field overrides.
fn test_weapon_fields(options: &TestWeapon) -> Vec<FixtureArg> {
    let mut fields = weapon_base_args(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        options.damage_factor,
        options.rounds_per_minute,
    );

    fields[14] = int(options.bullets_per_round);
    fields[16] = int(options.rounds_per_clip);
    fields[11] = float(options.penetration_power);
    fields[17] = int(options.max_rounds_per_burst);
    fields[18] = float(options.min_spread);
    fields[19] = float(options.max_spread);
    fields[20] = float(options.fixed_view_change_x);
    fields[21] = float(options.fixed_view_change_z);
    fields[22] = float(options.random_view_change_x);
    fields[23] = float(options.random_view_change_z);
    fields[30] = text(options.casing_model);
    fields[44] = text(options.fire_sound);
    fields[45] = text(options.fire_sound_loop_end);
    fields[46] = symbol(options.detection_symbol);

    fields
}

/// Builds one `DefineWeaponType` seed script for the test weapon.
fn test_weapon_seed(options: &TestWeapon) -> Vec<u8> {
    let mut args = test_weapon_fields(options);

    args.push(symbol(options.projectile_task_type));

    build_script(&[flat_call("DefineWeaponType", args)])
}

/// Builds one `WeaponConfig` script for the test weapon.
fn test_weapon_config(options: &TestWeapon) -> Vec<u8> {
    let mut args = vec![int(10), text("WeaponConfig"), text("glock.config")];

    args.extend(test_weapon_fields(options));
    args.extend([
        symbol(options.projectile_task_type),
        symbol("TASKTYPE_GUN"),
        symbol("TRUE"),
    ]);

    build_script(&[flat_call("Task_New", args)])
}

/// Builds one synthetic ammo script with the requested tracer render flag.
fn test_ammo_script(render_tracer: bool) -> Vec<u8> {
    let mut args = ammo_args(4, "AMMO_ID_919", 919);

    args[12] = int(i32::from(render_tracer));

    build_script(&[flat_call("DefineAmmoType", args)])
}

/// Builds a sound catalog containing the supplied fire sample definitions.
fn test_sound_script(sounds: &[(&str, &str, bool)]) -> Vec<u8> {
    let mut calls = vec![flat_call("DefineGraph", graph_args())];

    for (name, sample, looping) in sounds {
        calls.push(flat_call(
            "DefineSound",
            sound_definition_args(name, sample, *looping),
        ));
    }

    build_script(&calls)
}

/// Builds one paired HumanSoldier + HumanAI task at the supplied raw X.
fn soldier_agent_call(x: f32) -> ScriptCall {
    let ai = flat_call(
        "Task_New",
        task_new_args(11, "HumanAI", &[text("AITYPE_PATROL_AK"), int(0)]),
    );

    flat_call(
        "Task_New",
        task_new_args(
            10,
            "HumanSoldier",
            &[
                float(x),
                float(0.0),
                float(0.0),
                float(0.0),
                text("003_01_1"),
                int(1),
                int(1),
                int(-1),
                nested(vec![ai]),
                nested(Vec::new()),
            ],
        ),
    )
}

/// Builds one synthetic mission object script with an optional HumanAI task.
fn test_objects_script(with_agent: bool) -> Vec<u8> {
    if !with_agent {
        return build_script(&[]);
    }

    build_script(&[soldier_agent_call(10.0)])
}

/// Builds a synthetic data root with custom firing definitions and optional AI.
fn firing_root(
    weapon: &TestWeapon,
    render_tracer: bool,
    sounds: &[(&str, &str, bool)],
    with_agent: bool,
) -> (TempDir, igix_assets::DataRoot) {
    let mut files = root_files();

    replace_file(
        &mut files,
        "weapons/glock/weapon.qvm",
        test_weapon_seed(weapon),
    );
    replace_file(
        &mut files,
        "weapons/weaponconfig.qvm",
        test_weapon_config(weapon),
    );
    replace_file(
        &mut files,
        "ammo/919/ammo.qvm",
        test_ammo_script(render_tracer),
    );
    replace_file(
        &mut files,
        "common/sounds/sounds.qvm",
        test_sound_script(sounds),
    );
    replace_file(
        &mut files,
        "missions/location0/level1/objects.qvm",
        test_objects_script(with_agent),
    );

    write_root(&files)
}

/// Loads one synthetic session for the supplied firing configuration.
fn test_session(
    weapon: &TestWeapon,
    render_tracer: bool,
    sounds: &[(&str, &str, bool)],
    with_agent: bool,
) -> (TempDir, GameplaySession) {
    let (temp, root) = firing_root(weapon, render_tracer, sounds, with_agent);
    let session = session_from_fixture_root(&root);

    (temp, session)
}

/// Steps one fire input into a supplied collision world and returns effects.
fn fire_into_world(session: &mut GameplaySession, world: &CollisionWorld) -> Vec<EffectDescriptor> {
    session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            world,
        )
        .expect("fire step")
        .effects
}

/// Steps one fire input and returns the resulting session frame effects.
fn fire_once(session: &mut GameplaySession) -> Vec<EffectDescriptor> {
    fire_into_world(session, &CollisionWorld::default())
}

/// Steps one fire input expected to fail closed.
fn fire_error(session: &mut GameplaySession) -> crate::GameplayError {
    session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect_err("fire step must fail closed")
}

/// Asserts one invalid-value diagnostic kind and reason substring.
fn assert_invalid_value_error(error: &crate::GameplayError, expected: &str) {
    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains(expected), "{}", error.reason());
}

/// Steps one fire input, asserts an invalid-value diagnostic and returns its error.
fn assert_fire_error(session: &mut GameplaySession, expected: &str) -> crate::GameplayError {
    let error = fire_error(session);

    assert_invalid_value_error(&error, expected);

    error
}

/// Loads one synthetic firing session containing a paired living AI soldier.
fn actor_fire_session() -> (TempDir, GameplaySession) {
    test_session(&TestWeapon::default(), true, &[], true)
}

/// Loads one synthetic session with the supplied casing model stem.
fn casing_session(casing_model: &'static str) -> (TempDir, GameplaySession) {
    let options = TestWeapon {
        casing_model,
        ..TestWeapon::default()
    };

    test_session(&options, false, &[], false)
}

/// Steps one neutral input to release the trigger.
fn release_trigger(session: &mut GameplaySession) {
    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("release trigger");
}

/// Counts tracer descriptors in one effect snapshot.
fn tracer_count(effects: &[EffectDescriptor]) -> usize {
    effects
        .iter()
        .filter(|descriptor| matches!(descriptor, EffectDescriptor::Tracer { .. }))
        .count()
}

/// Returns the latest tracer segment from a session.
fn latest_tracer(session: &GameplaySession) -> EffectDescriptor {
    session
        .effect_descriptors()
        .into_iter()
        .rev()
        .find(|descriptor| matches!(descriptor, EffectDescriptor::Tracer { .. }))
        .expect("tracer descriptor")
}

/// Computes the angle in degrees between a tracer direction and `expected`.
fn tracer_angle_degrees(descriptor: &EffectDescriptor, expected: WorldVector) -> f64 {
    let EffectDescriptor::Tracer { start, end, .. } = descriptor else {
        panic!("expected tracer descriptor");
    };
    let direction = end.minus(*start).normalized();
    let expected = expected.normalized();
    let dot = direction
        .x
        .mul_add(
            expected.x,
            direction.y * expected.y + direction.z * expected.z,
        )
        .clamp(-1.0, 1.0);

    dot.acos().to_degrees()
}

/// Builds one automatic/single weapon option with the supplied sound fields.
fn sound_weapon(
    max_rounds_per_burst: i32,
    first: &'static str,
    second: &'static str,
) -> TestWeapon {
    TestWeapon {
        max_rounds_per_burst,
        fire_sound: first,
        fire_sound_loop_end: second,
        ..TestWeapon::default()
    }
}

/// Builds one automatic firing session with loop and loop-end sounds.
fn automatic_loop_session() -> (TempDir, GameplaySession) {
    let sounds = [
        ("fire_loop", "FIRE_LOOP", true),
        ("fire_end", "FIRE_END", false),
    ];
    let options = sound_weapon(2, "fire_loop", "fire_end");

    test_session(&options, true, &sounds, false)
}

/// Builds one synthetic knife weapon definition with random fire samples.
fn knife_weapon() -> TestWeapon {
    TestWeapon {
        rounds_per_clip: -1,
        max_rounds_per_burst: 1,
        rounds_per_minute: 150,
        casing_model: "",
        fire_sound: "knife_1",
        fire_sound_loop_end: "knife_2",
        projectile_task_type: "TASKTYPE_KNIFESTAB",
        ..TestWeapon::default()
    }
}

/// Builds one synthetic knife session with knife and AI hit sound definitions.
fn knife_session(with_agent: bool) -> (TempDir, GameplaySession) {
    let sounds = [
        ("knife_1", "KNIFE_ONE", false),
        ("knife_2", "KNIFE_TWO", false),
        ("ai_hit_1", "AI_HIT_ONE", false),
        ("ai_hit_2", "AI_HIT_TWO", false),
        ("ai_hit_3", "AI_HIT_THREE", false),
        ("stab_01", "STAB_ONE", false),
    ];

    test_session(&knife_weapon(), false, &sounds, with_agent)
}

/// Drains transient effect sound sample keys from a session.
fn drain_sound_keys(session: &mut GameplaySession) -> Vec<String> {
    session
        .drain_transient_sound_requests()
        .into_iter()
        .map(|request| request.sample_key)
        .collect()
}

/// Builds synthetic knife `FireAnim1..3` clip durations matching retail lengths.
fn test_knife_clip_durations() -> WeaponFireClipDurations {
    WeaponFireClipDurations {
        primary: 0.7,
        secondary: 0.7,
        tertiary: 0.833_333_3,
    }
}

/// Installs synthetic knife `FireAnim1..3` clip durations for the active weapon.
fn install_knife_clip_durations(session: &mut GameplaySession, durations: WeaponFireClipDurations) {
    let weapon_id = session.player_weapon().expect("weapon").weapon_id;

    session.set_weapon_action_clip_durations(std::collections::BTreeMap::from([(
        weapon_id, durations,
    )]));
}

/// Steps neutral knife cooldown ticks while keeping fire held.
fn step_knife_fire_cooldown(session: &mut GameplaySession, fire: PlayerInput) {
    for _ in 0..11 {
        step_input(session, fire);
    }
}

/// Fires one stab, asserts its variant clip, releases, and steps neutral ticks.
fn step_knife_stab_after_release(
    session: &mut GameplaySession,
    neutral_ticks: usize,
    weapon_clip: i32,
) {
    step_fire(session);
    assert_player_clips(session, weapon_clip, 21);
    release_trigger(session);

    for _ in 0..neutral_ticks {
        step_input(session, PlayerInput::default());
    }
}

/// Grants reserve ammo and installs one authored reload clip duration.
fn install_reload_fixture(session: &mut GameplaySession, clip_seconds: f32) {
    let weapon_id = session.player_weapon().expect("weapon").weapon_id;
    let ammo_id = session.definitions().ammo[0].ammo_id;

    session.add_player_ammo(ammo_id, 5);
    session.set_weapon_reload_clip_durations(std::collections::BTreeMap::from([(
        weapon_id,
        clip_seconds,
    )]));
}

/// Steps one held-fire input snapshot.
fn step_fire(session: &mut GameplaySession) {
    step_input(
        session,
        PlayerInput {
            fire: true,
            ..PlayerInput::default()
        },
    );
}

/// Returns the first test AI agent's current state.
fn agent_state(session: &GameplaySession) -> AiAgentState {
    session.ai_agent(0).expect("agent").state
}

#[test]
fn loaded_tracer_flag_controls_hitscan_tracer_emission() {
    let options = TestWeapon::default();
    let (_off_temp, mut session) = test_session(&options, false, &[], false);
    let without_tracer = fire_once(&mut session);

    assert_eq!(tracer_count(&without_tracer), 0);

    let (_on_temp, mut session) = test_session(&options, true, &[], false);
    let with_tracer = fire_once(&mut session);

    assert_eq!(tracer_count(&with_tracer), 1);

    let EffectDescriptor::Tracer {
        start_fraction,
        end_fraction,
        ..
    } = latest_tracer(&session)
    else {
        panic!("tracer descriptor");
    };

    assert_eq!(start_fraction, 0.0);
    assert!((end_fraction - 1.0).abs() < 1.0e-6);
}

#[test]
fn loaded_bullets_per_round_emits_one_ray_and_tracer_per_pellet() {
    let options = TestWeapon {
        bullets_per_round: 3,
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);
    let effects = fire_once(&mut session);

    assert_eq!(tracer_count(&effects), 3);
    assert_eq!(session.player_weapon().expect("weapon").clip, 16);
}

#[test]
fn spread_uses_minimum_for_first_four_shots_and_maximum_afterward() {
    let options = TestWeapon {
        max_rounds_per_burst: 10,
        max_spread: 40.0,
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);
    let forward = session.camera_pose().direction;

    for _ in 0..4 {
        fire_once(&mut session);

        let angle = tracer_angle_degrees(&latest_tracer(&session), forward);

        assert!(angle < 1.0e-6, "min spread shot deviated by {angle}");
    }

    fire_once(&mut session);

    let angle = tracer_angle_degrees(&latest_tracer(&session), forward);

    assert!(angle > 0.0, "fifth shot must use nonzero maximum spread");
    assert!(angle <= 40.0 + 1.0e-6, "maximum spread exceeded: {angle}");
}

#[test]
fn player_weapon_cadence_uses_fixed_30_hz_ticks_across_frame_rates() {
    let options = TestWeapon {
        max_rounds_per_burst: 20,
        rounds_per_minute: 600,
        ..TestWeapon::default()
    };

    for (frames, delta) in [
        (30_usize, 1.0_f64 / 30.0),
        (60, 1.0 / 60.0),
        (144, 1.0 / 144.0),
    ] {
        let (_temp, mut session) = test_session(&options, true, &[], false);
        let input = PlayerInput {
            fire: true,
            ..PlayerInput::default()
        };

        for _ in 0..frames {
            session
                .advance(delta, &input, &[], &CollisionWorld::default())
                .expect("fire frame");
        }

        let runtime = session.player_weapon().expect("weapon runtime");

        assert_eq!(runtime.shots_fired, 10, "frames={frames} delta={delta}");
        assert_eq!(runtime.clip, 7, "frames={frames} delta={delta}");
        assert_eq!(runtime.cooldown_ticks, 1, "frames={frames} delta={delta}");
    }
}

#[test]
fn burst_limit_gates_consecutive_shots_until_trigger_release() {
    let options = TestWeapon {
        max_rounds_per_burst: 2,
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);

    assert_eq!(tracer_count(&fire_once(&mut session)), 1);
    assert_eq!(tracer_count(&fire_once(&mut session)), 1);
    assert_eq!(tracer_count(&fire_once(&mut session)), 0);

    release_trigger(&mut session);
    assert_eq!(tracer_count(&fire_once(&mut session)), 1);
}

#[test]
fn loaded_recoil_changes_camera_aim_after_firing() {
    let options = TestWeapon {
        fixed_view_change_x: 2.0,
        fixed_view_change_z: 1.0,
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);
    let before = session.camera_pose();

    fire_once(&mut session);

    let after_fire = session.camera_pose();

    assert!(after_fire.pitch_degrees > before.pitch_degrees);
    assert_ne!(after_fire.direction, before.direction);

    release_trigger(&mut session);

    let after_decay = session.camera_pose();

    assert!(after_decay.pitch_degrees < after_fire.pitch_degrees);
    assert!(after_decay.pitch_degrees > before.pitch_degrees);
}

#[test]
fn single_shot_weapon_uses_both_loaded_fire_samples() {
    let sounds = [
        ("fire_single", "FIRE_SINGLE", false),
        ("fire_end", "FIRE_END", false),
    ];
    let options = sound_weapon(1, "fire_single", "fire_end");
    let (_temp, mut session) = test_session(&options, true, &sounds, false);
    let mut keys = std::collections::BTreeSet::new();

    for _ in 0..20 {
        let _ = fire_once(&mut session);

        keys.extend(
            session
                .drain_transient_sound_requests()
                .into_iter()
                .map(|request| request.sample_key),
        );
        release_trigger(&mut session);
    }

    assert!(keys.contains("FIRE_SINGLE"));
    assert!(keys.contains("FIRE_END"));
}

#[test]
fn knife_stab_plays_loaded_fire_sound_without_tracer_or_casing() {
    let (_temp, mut session) = knife_session(false);
    let mut keys = std::collections::BTreeSet::new();

    for _ in 0..20 {
        let effects = fire_once(&mut session);

        assert_eq!(tracer_count(&effects), 0);
        assert!(session.effect_model_descriptors().is_empty());
        keys.extend(drain_sound_keys(&mut session));
        release_trigger(&mut session);
    }

    assert!(keys.contains("KNIFE_ONE"));
    assert!(keys.contains("KNIFE_TWO"));
}

#[test]
fn knife_stab_world_hit_leaves_no_material_effects_or_sounds() {
    let (_temp, mut session) = knife_session(false);
    let world = material_wall_ahead_world(&session, 5.0, 0);

    let effects = session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &world,
        )
        .expect("knife wall hit")
        .effects;

    assert!(effects.is_empty(), "{effects:?}");

    let sounds = drain_sound_keys(&mut session);
    assert!(
        sounds
            .iter()
            .all(|key| key == "KNIFE_ONE" || key == "KNIFE_TWO"),
        "{sounds:?}"
    );
}

#[test]
fn knife_stab_actor_hit_damages_and_plays_stab_sound_without_decal() {
    let (_temp, mut session) = knife_session(true);
    let before = agent_health(&session);

    session.set_actor_collision_bounds(actor_bounds_for_ray(&session, 5.0, 0.0, 0.5));

    let effects = fire_once(&mut session);

    assert!(agent_health(&session) < before);
    assert!(
        effects
            .iter()
            .all(|descriptor| !matches!(descriptor, EffectDescriptor::Decal { .. })),
        "{effects:?}"
    );

    let sounds = drain_sound_keys(&mut session);
    assert!(
        sounds
            .iter()
            .any(|key| { matches!(key.as_str(), "AI_HIT_ONE" | "AI_HIT_TWO" | "AI_HIT_THREE") }),
        "{sounds:?}"
    );
    assert!(sounds.iter().any(|key| key == "STAB_ONE"), "{sounds:?}");
}

#[test]
fn knife_animation_variants_follow_retail_burst_cycle() {
    let (_temp, mut session) = knife_session(false);

    install_knife_clip_durations(&mut session, test_knife_clip_durations());

    let fire = PlayerInput {
        fire: true,
        ..PlayerInput::default()
    };

    step_input(&mut session, fire);
    assert_player_clips(&session, 12, 21);

    step_knife_fire_cooldown(&mut session, fire);
    step_input(&mut session, fire);
    assert_player_clips(&session, 13, 21);

    step_knife_fire_cooldown(&mut session, fire);
    step_input(&mut session, fire);
    assert_player_clips(&session, 14, 21);

    let serial_after_third = session.player_animation_serial();

    for _ in 0..24 {
        step_input(&mut session, fire);
    }

    assert_eq!(session.player_animation_serial(), serial_after_third);
    assert_player_clips(&session, 14, 21);

    step_input(&mut session, fire);
    assert_eq!(session.player_animation_serial(), serial_after_third + 1);
    assert_player_clips(&session, 12, 21);
}

#[test]
fn knife_animation_variants_continue_across_trigger_release_before_completion() {
    let (_temp, mut session) = knife_session(false);

    install_knife_clip_durations(&mut session, test_knife_clip_durations());
    step_knife_stab_after_release(&mut session, 12, 12);
    step_knife_stab_after_release(&mut session, 12, 13);
    step_knife_stab_after_release(&mut session, 40, 14);
    step_fire(&mut session);
    assert_player_clips(&session, 12, 21);
}

#[test]
fn automatic_weapon_loops_fire_sound_and_plays_loop_end_on_release() {
    let (_temp, mut session) = automatic_loop_session();

    let _ = fire_once(&mut session);

    let looping = session.sound_playback_requests();

    assert_eq!(looping.len(), 1);
    assert_eq!(looping[0].sample_key, "FIRE_LOOP");
    assert!(looping[0].spatial.looping);
    assert_eq!(looping[0].mix.pitch, 1.0);

    release_trigger(&mut session);

    assert!(session.sound_playback_requests().is_empty());

    let transient = session.drain_transient_sound_requests();

    assert_eq!(transient.len(), 1);
    assert_eq!(transient[0].sample_key, "FIRE_END");
    assert!(!transient[0].spatial.looping);

    let _ = fire_once(&mut session);
    assert_eq!(session.sound_playback_requests().len(), 1);

    let _ = fire_once(&mut session);
    assert!(session.sound_playback_requests().is_empty());

    let exhausted = session.drain_transient_sound_requests();

    assert_eq!(exhausted.len(), 1);
    assert_eq!(exhausted[0].sample_key, "FIRE_END");
    assert!(!exhausted[0].spatial.looping);
}

/// Verifies reload blocks firing and fire-loop sound until the idle transition.
fn assert_reload_lock_waits_for_idle(session: &mut GameplaySession) {
    let _ = fire_once(session);

    release_trigger(session);

    let _ = session.drain_transient_sound_requests();
    step_input(
        session,
        PlayerInput {
            reload: true,
            ..PlayerInput::default()
        },
    );

    for _ in 0..60 {
        step_fire(session);
    }

    assert_eq!(session.player_weapon().expect("weapon").clip, 17);
    assert_reload_animation(session);
    assert!(session.sound_playback_requests().is_empty());

    for _ in 0..29 {
        step_fire(session);
    }

    step_fire(session);
    assert_eq!(
        session.player_action_animation(),
        crate::definitions::PlayerActionAnimation::Stand
    );
    assert_eq!(session.player_weapon().expect("weapon").clip, 17);
    assert!(session.sound_playback_requests().is_empty());

    step_fire(session);

    assert_eq!(session.player_weapon().expect("weapon").clip, 16);

    let requests = session.sound_playback_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].sample_key, "FIRE_LOOP");
}

#[test]
fn automatic_fire_loop_stays_silent_until_reload_animation_ends() {
    let (_temp, mut session) = automatic_loop_session();

    install_reload_fixture(&mut session, 3.0);
    assert_reload_lock_waits_for_idle(&mut session);
}

#[test]
fn retry_preserves_reload_animation_lock_and_fire_sound_timing() {
    let (_temp, mut session) = automatic_loop_session();
    let weapon_id = session.player_weapon().expect("weapon").weapon_id;
    let ammo_id = session.definitions().ammo[0].ammo_id;

    session.set_weapon_reload_clip_durations(std::collections::BTreeMap::from([(weapon_id, 3.0)]));
    session.retry();
    session.add_player_ammo(ammo_id, 5);
    assert_reload_lock_waits_for_idle(&mut session);
}

#[test]
fn gunshot_detection_uses_loaded_range() {
    let normal = TestWeapon::default();
    let (_temp, mut session) = test_session(&normal, true, &[], true);

    assert_eq!(agent_state(&session), AiAgentState::Idle);

    fire_once(&mut session);

    assert_eq!(agent_state(&session), AiAgentState::Alert);

    let silenced = TestWeapon {
        detection_symbol: "HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE",
        ..TestWeapon::default()
    };
    let (_silenced_temp, mut session) = test_session(&silenced, true, &[], true);

    fire_once(&mut session);

    assert_eq!(agent_state(&session), AiAgentState::Idle);
}

/// Asserts the current player animation clip pair matches loaded fixture values.
fn assert_player_clips(session: &GameplaySession, weapon_clip: i32, upper_body_clip: i32) {
    assert_eq!(
        session.player_animation_clips(),
        crate::definitions::PlayerAnimationClips {
            weapon_clip: Some(weapon_clip),
            weapon_clip_loops: session.player_action_animation().loops_weapon_clip(),
            upper_body_clip: Some(upper_body_clip),
        }
    );
}

/// Steps one input snapshot on the empty collision world.
fn step_input(session: &mut GameplaySession, input: PlayerInput) {
    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("step");
}

#[test]
fn loaded_weapon_action_animations_follow_player_state() {
    let (_temp, mut session) = test_session(&TestWeapon::default(), false, &[], false);

    assert_player_clips(&session, 10, 16);
    step_input(
        &mut session,
        PlayerInput {
            forward: true,
            ..PlayerInput::default()
        },
    );
    assert_player_clips(&session, 11, 20);
    step_input(
        &mut session,
        PlayerInput {
            crouch: true,
            ..PlayerInput::default()
        },
    );
    assert_player_clips(&session, 10, 18);
    step_input(
        &mut session,
        PlayerInput {
            forward: true,
            crouch: true,
            ..PlayerInput::default()
        },
    );
    assert_player_clips(&session, 10, 19);
    step_input(&mut session, PlayerInput::default());
    fire_once(&mut session);
    assert_player_clips(&session, 12, 21);
}

/// Asserts the active fire animation state and restart counter.
fn assert_fire_animation_state(session: &GameplaySession, serial: u64) {
    assert_eq!(session.player_animation_serial(), serial);
    assert_eq!(
        session.player_action_animation(),
        crate::definitions::PlayerActionAnimation::Fire
    );
    assert!(!session.player_animation_clips().weapon_clip_loops);
}

#[test]
fn firing_restarts_fire_animation_serial_and_holds_while_trigger_stays_down() {
    let (_temp, mut session) = test_session(&TestWeapon::default(), false, &[], false);
    let fire = PlayerInput {
        fire: true,
        ..PlayerInput::default()
    };

    assert_eq!(session.player_animation_serial(), 0);
    assert!(!session.player_muzzle_flash_visible());
    step_input(&mut session, fire);
    assert_fire_animation_state(&session, 1);
    step_input(&mut session, fire);
    assert_fire_animation_state(&session, 1);

    step_input(&mut session, PlayerInput::default());
    assert_eq!(
        session.player_action_animation(),
        crate::definitions::PlayerActionAnimation::Stand
    );

    step_input(&mut session, fire);
    assert_fire_animation_state(&session, 2);

    let mut flashes = vec![session.player_muzzle_flash_visible()];

    for input in [PlayerInput::default(), PlayerInput::default()] {
        step_input(&mut session, input);
        flashes.push(session.player_muzzle_flash_visible());
    }

    assert_eq!(flashes, vec![true, true, false]);
}

#[test]
fn reload_animation_duration_locks_action_after_magazine_refill() {
    let (_temp, mut session) = test_session(&TestWeapon::default(), false, &[], false);
    let refilled_clip = 17;

    install_reload_fixture(&mut session, 3.0);
    fire_once(&mut session);
    step_input(
        &mut session,
        PlayerInput {
            reload: true,
            ..PlayerInput::default()
        },
    );

    for _ in 0..60 {
        step_input(&mut session, PlayerInput::default());
    }

    let runtime = session.player_weapon().expect("weapon");
    assert!(!runtime.reloading);
    assert_eq!(runtime.clip, refilled_clip);
    assert_reload_animation(&session);

    step_input(
        &mut session,
        PlayerInput {
            fire: true,
            ..PlayerInput::default()
        },
    );
    assert_eq!(session.player_weapon().expect("weapon").clip, refilled_clip);
    assert_reload_animation(&session);

    for _ in 0..28 {
        step_input(&mut session, PlayerInput::default());
    }

    assert_reload_animation(&session);
    step_input(&mut session, PlayerInput::default());
    assert_eq!(
        session.player_action_animation(),
        crate::definitions::PlayerActionAnimation::Stand
    );
}

/// Asserts the player remains in the reload action animation state.
fn assert_reload_animation(session: &GameplaySession) {
    assert_eq!(
        session.player_action_animation(),
        crate::definitions::PlayerActionAnimation::Reload
    );
}

#[test]
fn loaded_weapon_alternate_fire_animation_uses_secondary_clip() {
    let (_temp, mut session) = m203_session(&M203Extras::default(), 5);
    let world = CollisionWorld::default();

    step_alternate_fire(&mut session, &world).expect("secondary fire");
    assert_eq!(
        session.player_animation_clips(),
        crate::definitions::PlayerAnimationClips {
            weapon_clip: Some(13),
            weapon_clip_loops: false,
            upper_body_clip: Some(21),
        }
    );
}

#[test]
fn gunshot_detection_fails_closed_on_unknown_symbol() {
    let options = TestWeapon {
        detection_symbol: "HUMANAI_DETECTIONEVENT_UNKNOWN_RANGE",
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);
    let error = fire_error(&mut session);

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
}

/// Builds one weapon config script with supplied weapon task type and TagItem calls.
fn weapon_config_with_tags(task_type: &str, tag_calls: Vec<ScriptCall>) -> Vec<u8> {
    let options = TestWeapon::default();
    let mut args = vec![int(10), text("WeaponConfig"), text("glock.config")];

    args.extend(test_weapon_fields(&options));
    args.extend([
        symbol("TASKTYPE_GUNSHOT"),
        symbol(task_type),
        symbol("TRUE"),
    ]);

    if !tag_calls.is_empty() {
        args.push(nested(tag_calls));
    }

    build_script(&[flat_call("Task_New", args)])
}

/// Builds real-value TagItem child calls with sequential task ids.
fn tag_item_calls(extras: &[(&str, f32)], first_id: i32) -> Vec<ScriptCall> {
    extras
        .iter()
        .enumerate()
        .map(|(index, (name, value))| {
            flat_call(
                "Task_New",
                vec![
                    int(first_id + index as i32),
                    text("TagItemReal32"),
                    text("tag"),
                    text(name),
                    float(*value),
                ],
            )
        })
        .collect()
}

/// Builds a weapon config script with supplied task type and real tag extras.
fn optic_weapon_config(task_type: &str, extras: &[(&str, f32)]) -> Vec<u8> {
    weapon_config_with_tags(task_type, tag_item_calls(extras, 11))
}

/// Loads one synthetic weapon session with custom config, objects and extra files.
fn weapon_session(
    config: Vec<u8>,
    objects: Vec<u8>,
    extra_files: Vec<(&'static str, Vec<u8>)>,
) -> (TempDir, GameplaySession) {
    let mut files = root_files();

    replace_file(
        &mut files,
        "weapons/glock/weapon.qvm",
        test_weapon_seed(&TestWeapon::default()),
    );
    replace_file(&mut files, "weapons/weaponconfig.qvm", config);
    replace_file(&mut files, "ammo/919/ammo.qvm", test_ammo_script(false));
    replace_file(&mut files, "missions/location0/level1/objects.qvm", objects);
    files.extend(extra_files);

    let (temp, root) = write_root(&files);
    let session = session_from_fixture_root(&root);

    (temp, session)
}

/// Loads one synthetic session with a configurable optic weapon.
fn optic_session(task_type: &str, extras: &[(&str, f32)]) -> (TempDir, GameplaySession) {
    weapon_session(
        optic_weapon_config(task_type, extras),
        test_objects_script(false),
        Vec::new(),
    )
}

/// Loads one synthetic session with a zoom weapon and optional FOV extra.
fn zoom_session(task_type: &str, zoom_degrees: Option<f32>) -> (TempDir, GameplaySession) {
    let extras: Vec<(&str, f32)> = zoom_degrees
        .map(|degrees| vec![("Zoom - Min FOV (degrees)", degrees)])
        .unwrap_or_default();

    optic_session(task_type, &extras)
}

/// Builds one weapon config call for a test weapon with a loaded task type and extras.
fn weapon_config_call(
    task_id: i32,
    instance: &str,
    weapon_id: i32,
    script_constant: &str,
    name: &str,
    task_type: &str,
    extras: &[(&str, f32)],
) -> ScriptCall {
    let options = TestWeapon::default();
    let mut fields = test_weapon_fields(&options);

    fields[0] = int(weapon_id);
    fields[1] = text(script_constant);
    fields[2] = text(name);

    let mut args = vec![int(task_id), text("WeaponConfig"), text(instance)];

    args.extend(fields);
    args.extend([
        symbol("TASKTYPE_GUNSHOT"),
        symbol(task_type),
        symbol("TRUE"),
    ]);

    let tag_calls = tag_item_calls(extras, 100);

    if !tag_calls.is_empty() {
        args.push(nested(tag_calls));
    }

    flat_call("Task_New", args)
}

/// Builds synthetic mission objects with one HumanPlayer owning two Gun children.
fn two_weapon_objects_script() -> Vec<u8> {
    let mut player_fields = vec![
        float(1.0),
        float(1.0),
        float(1.0),
        float(1.0),
        text("000_01_1"),
        int(0),
    ];

    for (weapon_id, slot) in [("WEAPON_ID_OPTIC", 0), ("WEAPON_ID_GLOCK", 1)] {
        let gun_fields = [text(weapon_id), int(slot)];
        let gun = flat_call("Task_New", task_new_args(-1, "Gun", &gun_fields));

        player_fields.push(nested(vec![gun]));
    }

    let player = flat_call("Task_New", task_new_args(0, "HumanPlayer", &player_fields));

    build_script(&[player])
}

/// Loads one synthetic session with a configurable optic primary and glock sidearm.
fn two_weapon_session(task_type: &str, extras: &[(&str, f32)]) -> (TempDir, GameplaySession) {
    let options = TestWeapon::default();
    let glock_call = weapon_config_call(
        10,
        "glock.config",
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        "TASKTYPE_GUN",
        &[],
    );
    let optic_call = weapon_config_call(
        11,
        "optic.config",
        2,
        "WEAPON_ID_OPTIC",
        "Optic",
        task_type,
        extras,
    );
    let config = build_script(&[glock_call, optic_call]);
    let mut optic_fields = test_weapon_fields(&options);

    optic_fields[0] = int(2);
    optic_fields[1] = text("WEAPON_ID_OPTIC");
    optic_fields[2] = text("Optic");

    let mut seed_args = optic_fields;

    seed_args.push(symbol("TASKTYPE_GUNSHOT"));

    let seed = build_script(&[flat_call("DefineWeaponType", seed_args)]);

    weapon_session(
        config,
        two_weapon_objects_script(),
        vec![
            ("weapons/optic/weapon.qvm", seed),
            (
                "humanplayer/humanplayer.qvm",
                player_fixture_script_with_cycle(&["WEAPON_ID_OPTIC", "WEAPON_ID_GLOCK"]),
            ),
        ],
    )
}

/// Builds one input snapshot carrying only optic inputs.
fn optic_input(
    alternate_fire: bool,
    binoculars: bool,
    zoom_in: bool,
    zoom_out: bool,
) -> PlayerInput {
    PlayerInput {
        weapon: crate::player::PlayerWeaponInput {
            alternate_fire,
            binoculars,
            zoom_in,
            zoom_out,
            ..Default::default()
        },
        ..PlayerInput::default()
    }
}

/// Steps one optic input tick and returns the frame camera FOV scale.
fn step_optics(session: &mut GameplaySession, input: PlayerInput) -> f64 {
    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("optic step")
        .player
        .camera
        .fov_scale
}

/// Steps one alternate-fire press or release tick and returns the camera FOV scale.
fn step_zoom(session: &mut GameplaySession, alternate_fire: bool) -> f64 {
    step_optics(session, optic_input(alternate_fire, false, false, false))
}

/// Steps one next-weapon press tick and returns the camera FOV scale.
fn step_next_weapon(session: &mut GameplaySession) -> f64 {
    session
        .step(
            &PlayerInput {
                weapon: crate::player::PlayerWeaponInput {
                    next_weapon: true,
                    ..Default::default()
                },
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("weapon switch")
        .player
        .camera
        .fov_scale
}

/// Asserts one session camera FOV matches the baseline tangent.
fn assert_baseline_fov(fov: f64) {
    assert!((fov - 1.0).abs() < 1.0e-6);
}

/// Steps several release ticks and returns the final camera FOV scale.
fn step_zoom_release_ticks(session: &mut GameplaySession, ticks: usize) -> f64 {
    let mut last = 0.0;

    for _ in 0..ticks {
        last = step_zoom(session, false);
    }

    last
}

/// Steps several held alternate-fire ticks and returns the final camera FOV scale.
fn step_zoom_hold_ticks(session: &mut GameplaySession, ticks: usize) -> f64 {
    let mut last = 0.0;

    for _ in 0..ticks {
        last = step_zoom(session, true);
    }

    last
}

/// Runs one alternate-fire tick expected to fail and returns its diagnostic reason.
fn step_zoom_error(session: &mut GameplaySession) -> String {
    let error = session
        .step(
            &optic_input(true, false, false, false),
            &[],
            &CollisionWorld::default(),
        )
        .expect_err("invalid zoom weapon must fail closed");

    error.reason().to_owned()
}

#[test]
fn loaded_dragunov_zoom_stops_on_release_and_second_press_exits() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNDRAGUNOV", Some(15.0));
    let pressed = step_zoom(&mut session, true);

    assert!((pressed - 1.0).abs() < 1.0e-6);

    let first = step_zoom(&mut session, true);

    assert!((first - 0.9).abs() < 1.0e-6);

    let second = step_zoom(&mut session, true);

    assert!((second - 0.81).abs() < 1.0e-6);

    let stopped = step_zoom(&mut session, false);

    assert!((stopped - second).abs() < 1.0e-6);

    let still_stopped = step_zoom(&mut session, false);

    assert!((still_stopped - stopped).abs() < 1.0e-6);

    let closed = step_zoom(&mut session, true);

    assert!((closed - 1.0).abs() < 1.0e-6);
}

#[test]
fn loaded_dragunov_zoom_clamps_to_authored_min_fov_while_held() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNDRAGUNOV", Some(15.0));
    let minimum = (7.5_f64).to_radians().tan();
    let pressed = step_zoom(&mut session, true);

    assert!((pressed - 1.0).abs() < 1.0e-6);

    let held = step_zoom_hold_ticks(&mut session, 40);
    let released = step_zoom(&mut session, false);
    let closed = step_zoom(&mut session, true);

    assert!((held - minimum).abs() < 1.0e-6);
    assert!((released - held).abs() < 1.0e-6);
    assert!((closed - 1.0).abs() < 1.0e-6);
}

#[test]
fn loaded_mp5sd_zoom_toggles_and_uses_its_recovered_step_factor() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNMP5SD", Some(30.0));
    let minimum = (15.0_f64).to_radians().tan();
    let startup = step_zoom(&mut session, true);

    assert!((startup - 1.0).abs() < 1.0e-6);

    let first_zoom = step_zoom(&mut session, false);

    assert!((first_zoom - 0.8).abs() < 1.0e-6);

    let last_zoom = step_zoom_release_ticks(&mut session, 40);

    assert!((last_zoom - minimum).abs() < 1.0e-6);

    let _close = step_zoom(&mut session, true);
    let restored = step_zoom_release_ticks(&mut session, 40);

    assert!((restored - 1.0).abs() < 1.0e-6);
}

#[test]
fn reload_blocks_zoom_and_restores_baseline_fov() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNMP5SD", Some(30.0));

    install_reload_fixture(&mut session, 3.0);
    step_fire(&mut session);
    release_trigger(&mut session);

    let _ = step_zoom(&mut session, true);
    let zoomed = step_zoom(&mut session, false);

    assert!((zoomed - 0.8).abs() < 1.0e-6);

    step_input(
        &mut session,
        PlayerInput {
            reload: true,
            ..PlayerInput::default()
        },
    );

    let reloading = session.camera_pose().fov_scale;

    assert!((reloading - 1.0).abs() < 1.0e-6);

    for input in [true, false, true] {
        let fov = step_zoom(&mut session, input);

        assert!((fov - 1.0).abs() < 1.0e-6);
    }

    for _ in 0..100 {
        step_input(&mut session, PlayerInput::default());
    }

    let _ = step_zoom(&mut session, true);
    let zoomed_again = step_zoom(&mut session, false);

    assert!((zoomed_again - 0.8).abs() < 1.0e-6);
}

#[test]
fn weapon_switch_blocks_zoom_until_equipped() {
    let (_temp, mut session) =
        two_weapon_session("TASKTYPE_GUNMP5SD", &[("Zoom - Min FOV (degrees)", 30.0)]);

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, 2);

    let _ = step_zoom(&mut session, true);
    assert!((step_zoom(&mut session, false) - 0.8).abs() < 1.0e-6);

    assert_baseline_fov(step_next_weapon(&mut session));

    for tick in 0..40 {
        assert_baseline_fov(step_zoom(&mut session, tick % 2 == 0));
    }

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, 1);
    assert_baseline_fov(step_next_weapon(&mut session));

    for _ in 0..40 {
        assert_baseline_fov(step_zoom(&mut session, true));
    }

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, 2);

    let _ = step_zoom(&mut session, false);
    let _ = step_zoom(&mut session, true);
    assert!((step_zoom(&mut session, false) - 0.8).abs() < 1.0e-6);
}

#[test]
fn weapon_switch_cancels_binocular_zoom_in() {
    let extras = [
        ("Binocular - Default FOV (degrees)", 70.0),
        ("Binocular - Max FOV (degrees)", 90.0),
        ("Binocular - Min FOV (degrees)", 5.0),
    ];
    let (_temp, mut session) = two_weapon_session("TASKTYPE_BINOCULAR", &extras);
    let default = step_optics(&mut session, optic_input(false, true, false, false));
    let zoomed = step_optics(&mut session, optic_input(false, false, true, false));

    assert!(zoomed < default);

    assert_baseline_fov(step_next_weapon(&mut session));

    for _ in 0..10 {
        let fov = step_optics(&mut session, optic_input(false, true, true, false));

        assert_baseline_fov(fov);
    }
}

#[test]
fn zoom_weapon_fails_closed_without_loaded_fov_extra() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNDRAGUNOV", None);
    let reason = step_zoom_error(&mut session);

    assert!(reason.contains("Zoom - Min FOV (degrees)"));
}

#[test]
fn zoom_weapon_rejects_out_of_range_loaded_fov() {
    let (_temp, mut session) = zoom_session("TASKTYPE_GUNDRAGUNOV", Some(180.0));
    let reason = step_zoom_error(&mut session);

    assert!(reason.contains("Zoom - Min FOV (degrees)"));
}

/// Toggles binoculars once over a configured binocular weapon and returns its error.
fn binocular_toggle_error(extras: &[(&str, f32)]) -> String {
    let (_temp, mut session) = optic_session("TASKTYPE_BINOCULAR", extras);
    let error = session
        .step(
            &optic_input(false, true, false, false),
            &[],
            &CollisionWorld::default(),
        )
        .expect_err("invalid binocular extras must fail closed");

    error.reason().to_owned()
}

#[test]
fn loaded_binocular_fov_extras_drive_zoom_and_bounds() {
    let extras = [
        ("Binocular - Default FOV (degrees)", 70.0),
        ("Binocular - Max FOV (degrees)", 90.0),
        ("Binocular - Min FOV (degrees)", 5.0),
    ];
    let (_temp, mut session) = optic_session("TASKTYPE_BINOCULAR", &extras);
    let default = step_optics(&mut session, optic_input(false, true, false, false));

    assert!((default - 35.0_f64.to_radians().tan()).abs() < 1.0e-6);

    let zoomed = step_optics(&mut session, optic_input(false, false, true, false));

    assert!((zoomed - default * 0.95).abs() < 1.0e-6);

    let restored = step_optics(&mut session, optic_input(false, false, false, true));

    assert!((restored - default).abs() < 1.0e-6);

    let mut minimum = zoomed;

    for _ in 0..80 {
        minimum = step_optics(&mut session, optic_input(false, false, true, false));
    }

    assert!((minimum - 2.5_f64.to_radians().tan()).abs() < 1.0e-6);

    let mut maximum = minimum;

    for _ in 0..80 {
        maximum = step_optics(&mut session, optic_input(false, false, false, true));
    }

    assert!((maximum - 45.0_f64.to_radians().tan()).abs() < 1.0e-6);

    let closed = step_optics(&mut session, optic_input(false, true, false, false));

    assert!((closed - 1.0).abs() < 1.0e-6);
}

#[test]
fn binocular_fov_extras_fail_closed_when_missing() {
    let extras = [
        ("Binocular - Default FOV (degrees)", 70.0),
        ("Binocular - Max FOV (degrees)", 90.0),
    ];
    let reason = binocular_toggle_error(&extras);

    assert!(reason.contains("Binocular - Min FOV (degrees)"));
}

#[test]
fn binocular_fov_extras_reject_inverted_bounds() {
    let extras = [
        ("Binocular - Default FOV (degrees)", 70.0),
        ("Binocular - Max FOV (degrees)", 50.0),
        ("Binocular - Min FOV (degrees)", 5.0),
    ];
    let reason = binocular_toggle_error(&extras);

    assert!(reason.contains("ordered"));
}

/// Configurable loaded M203 TagItem extras for synthetic sessions.
struct M203Extras<'a> {
    /// Loaded `M203 - Muzzle velocity (km/h)` value.
    muzzle: Option<f32>,

    /// Loaded `M203 - Explosion radius (meters)` value.
    blast_radius: Option<f32>,

    /// Loaded `M203 - Activate radius (meters)` value.
    activate_radius: Option<f32>,

    /// Loaded `M203 - Model` text value.
    model: Option<&'a str>,
}

impl Default for M203Extras<'static> {
    fn default() -> Self {
        Self {
            muzzle: Some(360.0),
            blast_radius: Some(3.0),
            activate_radius: Some(0.5),
            model: Some("108_05_1"),
        }
    }
}

/// Appends one optional real TagItem callback to a weapon config argument list.
fn push_real_tag(tag: &mut Vec<ScriptCall>, index: usize, name: &str, value: Option<f32>) {
    if let Some(value) = value {
        tag.push(flat_call(
            "Task_New",
            vec![
                int(20 + index as i32),
                text("TagItemReal32"),
                text("tag"),
                text(name),
                float(value),
            ],
        ));
    }
}

/// Builds one real or text TagItem callback list from M203 extra values.
fn m203_tag_calls(extras: &M203Extras<'_>) -> Vec<ScriptCall> {
    let mut calls = Vec::new();

    push_real_tag(
        &mut calls,
        0,
        "M203 - Muzzle velocity (km/h)",
        extras.muzzle,
    );
    push_real_tag(
        &mut calls,
        1,
        "M203 - Explosion radius (meters)",
        extras.blast_radius,
    );
    push_real_tag(
        &mut calls,
        2,
        "M203 - Activate radius (meters)",
        extras.activate_radius,
    );

    if let Some(model) = extras.model {
        calls.push(flat_call(
            "Task_New",
            vec![
                int(23),
                text("TagItemString16"),
                text("tag"),
                text("M203 - Model"),
                text(model),
            ],
        ));
    }

    calls
}

/// Builds one `WeaponConfig` script for a M16A2 M203 test weapon.
fn m203_weapon_config(extras: &M203Extras<'_>) -> Vec<u8> {
    weapon_config_with_tags("TASKTYPE_GUNM16A2", m203_tag_calls(extras))
}

/// Builds synthetic objects with a HumanPlayer owning M203 reserve ammunition.
fn m203_objects_script(ammo_amount: i32) -> Vec<u8> {
    m203_objects_script_with_agent(ammo_amount, false)
}

/// Builds synthetic M203 objects with an optional paired soldier and AI agent.
fn m203_objects_script_with_agent(ammo_amount: i32, with_agent: bool) -> Vec<u8> {
    let add_ammo = flat_call(
        "Task_New",
        task_new_args(-1, "AddAmmo", &[text("AMMO_ID_M203"), int(ammo_amount)]),
    );
    let player_fields = [
        float(1.0),
        float(1.0),
        float(1.0),
        float(1.0),
        text("000_01_1"),
        int(0),
        nested(vec![add_ammo]),
    ];
    let player = flat_call("Task_New", task_new_args(0, "HumanPlayer", &player_fields));

    if !with_agent {
        return build_script(&[player]);
    }

    build_script(&[player, soldier_agent_call(0.0)])
}

/// Builds the synthetic M203 ammunition definition file.
fn m203_ammo_script() -> Vec<u8> {
    build_script(&[flat_call(
        "DefineAmmoType",
        ammo_args(13, "AMMO_ID_M203", 10002),
    )])
}

/// Loads one synthetic M16A2 session with configured M203 extras and reserve ammo.
fn m203_session(extras: &M203Extras<'_>, ammo_amount: i32) -> (TempDir, GameplaySession) {
    weapon_session(
        m203_weapon_config(extras),
        m203_objects_script(ammo_amount),
        vec![("ammo/m203/ammo.qvm", m203_ammo_script())],
    )
}

/// Loads one synthetic M203 session containing a paired living AI soldier.
fn m203_session_with_agent(
    extras: &M203Extras<'_>,
    ammo_amount: i32,
) -> (TempDir, GameplaySession) {
    weapon_session(
        m203_weapon_config(extras),
        m203_objects_script_with_agent(ammo_amount, true),
        vec![("ammo/m203/ammo.qvm", m203_ammo_script())],
    )
}

/// Returns the M203 reserve count for one synthetic session.
fn m203_reserve(session: &GameplaySession) -> i32 {
    session
        .player_inventory()
        .ammo
        .get(&13)
        .copied()
        .unwrap_or(0)
}

/// Steps one alternate-fire input tick.
fn step_alternate_fire(
    session: &mut GameplaySession,
    world: &CollisionWorld,
) -> Result<(), crate::GameplayError> {
    session
        .step(
            &PlayerInput {
                weapon: crate::player::PlayerWeaponInput {
                    alternate_fire: true,
                    ..Default::default()
                },
                ..PlayerInput::default()
            },
            &[],
            world,
        )
        .map(|_| ())
}

/// Steps one neutral input tick against the supplied world.
fn step_neutral(session: &mut GameplaySession, world: &CollisionWorld) {
    session
        .step(&PlayerInput::default(), &[], world)
        .expect("neutral step");
}

/// Builds a collision world with one wall box ahead of the player camera.
fn wall_ahead_world(session: &GameplaySession, distance: f64) -> CollisionWorld {
    let pose = session.camera_pose();
    let ahead = pose
        .position
        .offset_by(pose.direction.normalized().scale(distance));
    let half = WorldVector::new(1.0, 1.0, 1.0);
    let wall = CollisionBox {
        min: ahead.minus(half),
        max: ahead.offset_by(half),
    };

    CollisionWorld::from_boxes(&[wall])
}

/// Builds flat wall triangles ahead of the player camera carrying one material id.
fn material_wall_triangles(
    session: &GameplaySession,
    distances: &[f64],
    material: i16,
) -> Vec<CollisionTriangle> {
    let pose = session.camera_pose();
    let forward = pose.direction.normalized();
    let right = side_direction(forward);
    let up = WorldVector::vertical(1.0);
    let extent = 4.0;
    let mut triangles = Vec::with_capacity(distances.len() * 2);

    for distance in distances {
        let center = pose.position.offset_by(forward.scale(*distance));
        let corner = |side: f64, rise: f64| {
            center
                .offset_by(right.scale(side * extent))
                .offset_by(up.scale(rise * extent))
        };

        triangles.push(CollisionTriangle {
            first: corner(-1.0, -1.0),
            second: corner(1.0, -1.0),
            third: corner(1.0, 1.0),
            material,
        });
        triangles.push(CollisionTriangle {
            first: corner(-1.0, -1.0),
            second: corner(1.0, 1.0),
            third: corner(-1.0, 1.0),
            material,
        });
    }

    triangles
}

/// Builds one synthetic session with guaranteed penetration through wood.
fn penetration_test_session(with_agent: bool) -> (TempDir, GameplaySession) {
    let options = TestWeapon {
        penetration_power: 2.0,
        ..TestWeapon::default()
    };

    test_session(&options, true, &[], with_agent)
}

/// Builds flat walls ahead of the player camera carrying one material id.
fn material_walls_ahead_world(
    session: &GameplaySession,
    distances: &[f64],
    material: i16,
) -> CollisionWorld {
    CollisionWorld::from_triangles(material_wall_triangles(session, distances, material))
}

/// Builds one flat wall ahead of the player camera carrying one material id.
fn material_wall_ahead_world(
    session: &GameplaySession,
    distance: f64,
    material: i16,
) -> CollisionWorld {
    material_walls_ahead_world(session, &[distance], material)
}

/// Steps neutral ticks until an explosion with the expected radius and peak appears.
fn wait_for_m203_blast(
    session: &mut GameplaySession,
    world: &CollisionWorld,
    radius: f32,
    damage_scale: f32,
) -> bool {
    for _ in 0..8 {
        step_neutral(session, world);

        let matched = session.effect_descriptors().iter().any(|descriptor| {
            matches!(
                descriptor,
                EffectDescriptor::Explosion {
                    radius: found_radius,
                    damage_scale: found_scale,
                    ..
                } if (*found_radius - radius).abs() < 0.01
                    && (*found_scale - damage_scale).abs() < 0.01
            )
        });

        if matched {
            return true;
        }
    }

    false
}

/// Steps one invalid M203 secondary fire and asserts its ammo stays reserved.
fn m203_error(extras: &M203Extras<'_>) -> crate::GameplayError {
    let (_temp, mut session) = m203_session(extras, 5);
    let error = step_alternate_fire(&mut session, &CollisionWorld::default())
        .expect_err("invalid M203 extras must fail closed");

    assert_eq!(m203_reserve(&session), 5);

    error
}

#[test]
fn loaded_m203_extras_drive_secondary_projectile_blast_and_ammo() {
    let (_temp, mut session) = m203_session(&M203Extras::default(), 5);
    let world = wall_ahead_world(&session, 5.0);

    assert_eq!(m203_reserve(&session), 5);
    step_alternate_fire(&mut session, &world).expect("secondary fire");
    assert_eq!(m203_reserve(&session), 4);
    assert!(
        session
            .effect_model_descriptors()
            .iter()
            .any(|descriptor| descriptor.model_name == "108_05_1"),
        "loaded M203 - Model must drive the projectile model descriptor"
    );

    step_alternate_fire(&mut session, &world).expect("held secondary fire");
    assert_eq!(m203_reserve(&session), 4);

    assert!(
        wait_for_m203_blast(&mut session, &world, 3.0, 0.5),
        "loaded M203 blast radius and peak must drive explosion"
    );
}

/// Loads a synthetic M16A2 session with default loaded M203 extras.
fn default_m203_fire_session() -> (TempDir, GameplaySession) {
    m203_session(&M203Extras::default(), 5)
}

#[test]
fn loaded_m203_secondary_fire_spawns_recovered_smoke_trail() {
    let (_temp, mut session) = default_m203_fire_session();
    let empty_world = CollisionWorld::default();

    step_alternate_fire(&mut session, &empty_world).expect("secondary fire");

    let trail = session.effect_descriptors().into_iter().find(|descriptor| {
        matches!(
            descriptor,
            crate::systems::EffectDescriptor::Sprite {
                sprite: crate::systems::EffectSprite::SmokeSpriteOne,
                fade_mode: crate::systems::SmokeFadeMode::Additive,
                min_screen_half_pixels: Some(pixels),
                ..
            } if (*pixels - 0.5).abs() < 1.0e-6
        )
    });

    assert!(
        trail.is_some(),
        "M203 projectile must emit the recovered smoke1 trail particle"
    );
}

#[test]
fn loaded_m203_model_uses_configured_extra_value() {
    let (_temp, mut session) = m203_session(
        &M203Extras {
            model: Some("999_05_1"),
            ..M203Extras::default()
        },
        5,
    );

    step_alternate_fire(&mut session, &CollisionWorld::default()).expect("secondary fire");
    assert!(
        session
            .effect_model_descriptors()
            .iter()
            .any(|descriptor| descriptor.model_name == "999_05_1"),
        "configured M203 model value must reach transient model descriptors"
    );
}

#[test]
fn loaded_casing_model_spawns_transient_model_and_expires() {
    let (_temp, mut session) = casing_session("999_01_1");

    fire_once(&mut session);

    let descriptors = session.effect_model_descriptors();
    assert_eq!(descriptors.len(), 1);
    assert_eq!(descriptors[0].model_name, "999_01_1");

    let first_position = descriptors[0].position;
    let first_basis = descriptors[0].basis;

    release_trigger(&mut session);

    let moved = session.effect_model_descriptors();
    assert_eq!(moved.len(), 1);
    assert_ne!(moved[0].position, first_position);
    assert_ne!(moved[0].basis, first_basis);

    for _ in 0..18 {
        release_trigger(&mut session);
    }

    assert!(session.effect_model_descriptors().is_empty());
}

#[test]
fn loaded_empty_casing_model_emits_no_casing_instance() {
    let (_temp, mut session) = casing_session("");

    fire_once(&mut session);

    assert!(session.effect_model_descriptors().is_empty());
}

#[test]
fn casing_fails_closed_without_loaded_weapon_model_point() {
    let (_temp, mut session) = casing_session("113_01_1");

    session.set_weapon_model_points(std::collections::BTreeMap::new());

    let error = assert_fire_error(&mut session, "Casing Model");

    assert!(error.reason().contains("point 3"), "{}", error.reason());
}

#[test]
fn m203_secondary_fire_fails_closed_without_loaded_model() {
    let error = m203_error(&M203Extras {
        model: None,
        ..M203Extras::default()
    });

    assert_invalid_value_error(&error, "M203 - Model");
}

#[test]
fn m203_secondary_fire_rejects_non_positive_loaded_radius() {
    let error = m203_error(&M203Extras {
        blast_radius: Some(0.0),
        ..M203Extras::default()
    });

    assert_invalid_value_error(&error, "M203 - Explosion radius (meters)");
}

/// Returns one side vector perpendicular to a camera-facing horizontal ray.
fn side_direction(forward: WorldVector) -> WorldVector {
    let side = forward.cross(WorldVector::Y_AXIS);

    if side.length() <= 1.0e-6 {
        WorldVector::X_AXIS
    } else {
        side.normalized()
    }
}

/// Builds one actor collision bounds map placing a sphere relative to a ray target.
fn actor_bounds_for_ray(
    session: &GameplaySession,
    distance: f64,
    side_offset: f64,
    radius: f64,
) -> std::collections::BTreeMap<usize, ActorCollisionBounds> {
    let agent = session.ai_agent(0).expect("agent");
    let raw_task_index = agent
        .target
        .soldier_raw_task_index
        .expect("agent raw task index");
    let pose = session.camera_pose();
    let forward = pose.direction.normalized();
    let target = pose
        .position
        .offset_by(forward.scale(distance))
        .offset_by(side_direction(forward).scale(side_offset));
    let bounds = ActorCollisionBounds {
        center_offset: target.minus(agent.position),
        radius,
    };

    std::collections::BTreeMap::from([(raw_task_index, bounds)])
}

/// Returns the first AI agent's current health in one synthetic session.
fn agent_health(session: &GameplaySession) -> f32 {
    session.ai_agent(0).expect("agent").core.health
}

#[test]
fn loaded_actor_collision_bounds_drive_hitscan_hit_and_miss() {
    let (_hit_temp, mut hit_session) = actor_fire_session();
    let hit_before = agent_health(&hit_session);

    hit_session.set_actor_collision_bounds(actor_bounds_for_ray(&hit_session, 5.0, 0.4, 0.5));
    fire_once(&mut hit_session);

    assert!(
        agent_health(&hit_session) < hit_before,
        "loaded actor model bounds must drive hitscan hits"
    );

    let (_miss_temp, mut miss_session) = actor_fire_session();
    let miss_before = agent_health(&miss_session);

    miss_session.set_actor_collision_bounds(actor_bounds_for_ray(&miss_session, 5.0, 0.4, 0.2));
    fire_once(&mut miss_session);

    assert_eq!(
        agent_health(&miss_session),
        miss_before,
        "smaller loaded model bounds must miss the same ray"
    );
}

#[test]
fn player_hitscan_skips_agents_without_loaded_bounds_and_emits_effects() {
    let (_temp, mut session) = actor_fire_session();
    let world = material_wall_ahead_world(&session, 5.0, 0);

    session.set_actor_collision_bounds(std::collections::BTreeMap::new());

    let effects = fire_into_world(&mut session, &world);

    assert_eq!(tracer_count(&effects), 1);
    assert!(
        effects
            .iter()
            .any(|descriptor| matches!(descriptor, EffectDescriptor::Decal { texture, .. } if !texture.is_empty())),
        "{effects:?}"
    );
}

#[test]
fn player_hitscan_penetrates_walls_and_damages_actor_behind() {
    let (_temp, mut session) = penetration_test_session(true);

    session.set_actor_collision_bounds(actor_bounds_for_ray(&session, 5.0, 0.0, 0.5));

    let before = agent_health(&session);

    let world = material_walls_ahead_world(&session, &[3.0, 4.0], 0);
    let effects = fire_into_world(&mut session, &world);

    assert!(agent_health(&session) < before);

    let decals = effects
        .iter()
        .filter(|descriptor| matches!(descriptor, EffectDescriptor::Decal { .. }))
        .count();

    assert_eq!(decals, 2, "{effects:?}");
}

/// Builds one tagged glass placement matching the synthetic glass test wall.
fn breakable_glass(position: WorldVector) -> BreakableObject {
    let source = BreakableSource {
        raw_task_index: 99,
        model_instance_index: 0,
        attachment_path: vec![0],
        shards: vec![BreakableShard {
            model_name: "glass_shard_test".to_owned(),
            local_offset: igix_core::RenderPosition::new(0.0, 0.0, 0.0),
        }],
    };

    BreakableObject {
        placement_tag: 7,
        kind: BreakableKind::Glass,
        position,
        basis: ModelEffectBasis::identity(),
        source,
    }
}

/// Asserts one effect snapshot contains no material decal.
fn assert_no_impact_decal(effects: &[EffectDescriptor]) {
    assert!(
        !effects
            .iter()
            .any(|descriptor| matches!(descriptor, EffectDescriptor::Decal { .. })),
        "{effects:?}"
    );
}

/// Asserts one glass shot accumulated damage without breaking or leaving a decal.
fn assert_glass_hit_below_threshold(
    session: &GameplaySession,
    effects: &[EffectDescriptor],
    hit: usize,
) {
    assert!(
        session.broken_world_object_tags().is_empty(),
        "hit {hit} must accumulate below threshold"
    );
    assert!(!session.world_object_destroyed(99, 0, &[0]));
    assert!(
        session
            .effect_model_descriptors()
            .iter()
            .all(|descriptor| descriptor.model_name != "glass_shard_test")
    );
    assert_no_impact_decal(effects);
}

#[test]
fn player_hitscan_accumulates_glass_damage_until_threshold() {
    let options = TestWeapon {
        damage_factor: 0.5,
        max_rounds_per_burst: 4,
        fixed_view_change_x: 0.0,
        fixed_view_change_z: 0.0,
        random_view_change_x: 0.0,
        random_view_change_z: 0.0,
        ..TestWeapon::default()
    };
    let (_temp, mut session) = test_session(&options, true, &[], false);
    let pose = session.camera_pose();

    session.set_breakable_objects(vec![breakable_glass(pose.position)]);

    let mut world = CollisionWorld::new();

    world.add_triangles_tagged(material_wall_triangles(&session, &[3.0], 0), 7);

    for hit in 1..=2 {
        let effects = fire_into_world(&mut session, &world);

        assert_glass_hit_below_threshold(&session, &effects, hit);
    }

    let effects = fire_into_world(&mut session, &world);

    assert_eq!(session.broken_world_object_tags(), vec![7]);
    assert!(session.world_object_destroyed(99, 0, &[0]));
    assert!(
        session
            .effect_model_descriptors()
            .iter()
            .any(|descriptor| descriptor.model_name == "glass_shard_test")
    );
    assert_no_impact_decal(&effects);
}

#[test]
fn player_hitscan_rejects_malformed_loaded_actor_bounds() {
    let (_temp, mut session) = actor_fire_session();
    let raw_task_index = session
        .ai_agent(0)
        .expect("agent")
        .target
        .soldier_raw_task_index
        .expect("raw task index");

    session.set_actor_collision_bounds(std::collections::BTreeMap::from([(
        raw_task_index,
        ActorCollisionBounds {
            center_offset: WorldVector::ZERO,
            radius: 0.0,
        },
    )]));

    let error = fire_error(&mut session);

    assert_invalid_value_error(&error, "malformed loaded model bounds");
}

#[test]
fn m203_detonates_on_loaded_actor_collision_bounds() {
    let (_temp, mut session) = m203_session_with_agent(&M203Extras::default(), 5);
    let world = CollisionWorld::default();
    let before = agent_health(&session);

    session.set_actor_collision_bounds(actor_bounds_for_ray(&session, 2.0, 0.0, 0.25));
    step_alternate_fire(&mut session, &world).expect("secondary fire");

    assert!(
        wait_for_m203_blast(&mut session, &world, 3.0, 0.5),
        "M203 must detonate when its step overlaps loaded actor bounds"
    );
    assert!(
        agent_health(&session) < before,
        "actor-overlap detonation must apply loaded blast damage"
    );
}

#[test]
fn m203_ignores_agents_without_loaded_bounds() {
    let (_temp, mut session) = m203_session_with_agent(&M203Extras::default(), 5);
    let world = CollisionWorld::default();

    session.set_actor_collision_bounds(std::collections::BTreeMap::new());

    step_alternate_fire(&mut session, &world).expect("secondary fire");
    session
        .step(&PlayerInput::default(), &[], &world)
        .expect("step without actor bounds");
}
