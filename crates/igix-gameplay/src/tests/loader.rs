//! Synthetic data-root loader tests for all gameplay definitions.

use crate::GameplaySession;
use crate::definitions::GameplayDefinitions;
use crate::player::{CollisionWorld, PlayerInput, WorldVector};
use crate::systems::ActorCollisionBounds;
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, ammo_args, build_script, declaration_args, float, graph_args, int,
    manifest_args, material_game_args, material_game_args_named, nested, player_general_args,
    sound_definition_args, symbol, task_new_args, text, weapon_config_fields, weapon_seed_args,
    write_root,
};

fn flat_call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

fn player_fixture_script() -> Vec<u8> {
    player_fixture_script_with_general(player_general_args())
}

/// Builds the synthetic player definition script with supplied general tuning.
pub(super) fn player_fixture_script_with_general(general_args: Vec<FixtureArg>) -> Vec<u8> {
    player_fixture_script_from(general_args, &["WEAPON_ID_GLOCK"])
}

/// Builds the synthetic player definition script with a supplied weapon cycle.
pub(super) fn player_fixture_script_with_cycle(cycle_ids: &[&str]) -> Vec<u8> {
    player_fixture_script_from(player_general_args(), cycle_ids)
}

/// Builds the synthetic player definition script from general tuning and cycle ids.
fn player_fixture_script_from(general_args: Vec<FixtureArg>, cycle_ids: &[&str]) -> Vec<u8> {
    let general = flat_call("DefineHumanPlayerGeneral", general_args);
    let cycle = flat_call(
        "DefineHumanPlayerWeaponCycle",
        cycle_ids.iter().map(|id| symbol(id)).collect(),
    );
    let mut category_args = vec![int(cycle_ids.len() as i32)];

    category_args.extend(cycle_ids.iter().map(|id| symbol(id)));

    for _ in 1..9 {
        category_args.push(int(0));
    }

    let categories = flat_call("DefineHumanPlayerWeaponCategory", category_args);
    let limits = flat_call(
        "DefineHumanPlayerAmmoLimit",
        vec![symbol("AMMO_ID_919"), int(196)],
    );

    build_script(&[general, cycle, categories, limits])
}

fn material_fixture_script() -> Vec<u8> {
    let q_material = || {
        flat_call(
            "DefineQMaterial",
            vec![
                float(1.0),
                float(2.0),
                float(3.0),
                int(1_048_576),
                int(1_048_576),
                int(1_048_576),
            ],
        )
    };

    build_script(&[
        flat_call("SetActiveMaterial", vec![int(0)]),
        q_material(),
        flat_call("DefineGameMaterial", material_game_args()),
        flat_call("SetActiveMaterial", vec![int(1)]),
        q_material(),
        flat_call(
            "DefineGameMaterial",
            material_game_args_named(
                "Ground",
                "step_ground_",
                "land_ground",
                "rain_ground",
                "impact_ground_",
                "bullethole_ground.tex",
                "dent_ground.tex",
            ),
        ),
    ])
}

fn config_fixture_script() -> Vec<u8> {
    let mut args = vec![int(10), text("WeaponConfig"), text("glock.config")];

    args.extend(weapon_config_fields(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        0.2,
        400,
    ));

    build_script(&[flat_call("Task_New", args)])
}

fn sound_fixture_script() -> Vec<u8> {
    let mut calls = vec![flat_call(
        "DefineSound",
        sound_definition_args("sound_a", "SOUND_A", false),
    )];

    for prefix in ["step_", "step_ground_", "impact_", "impact_ground_"] {
        for index in 0..6 {
            let name = format!("{prefix}{index}");

            calls.push(flat_call(
                "DefineSound",
                sound_definition_args(&name, &name, false),
            ));
        }
    }

    for name in [
        "land",
        "land_ground",
        "rain",
        "rain_ground",
        "jump_1",
        "elfence_spark1",
        "explo_02_m",
    ] {
        calls.push(flat_call(
            "DefineSound",
            sound_definition_args(name, name, false),
        ));
    }

    for index in 1..=6 {
        let name = format!("walk_rain_{index}");

        calls.push(flat_call(
            "DefineSound",
            sound_definition_args(&name, &name, false),
        ));
    }

    calls.push(flat_call("DefineGraph", graph_args()));

    build_script(&calls)
}

/// Loads a gameplay session over the synthetic level1 fixture root.
pub(super) fn session_from_fixture_root(root: &igix_assets::DataRoot) -> GameplaySession {
    let mission = igix_core::MissionPath::parse("location0/level1").expect("valid mission path");

    let mut session = GameplaySession::builder()
        .root(root)
        .mission_path(&mission)
        .spawn_position(WorldVector::ZERO)
        .spawn_yaw(0.0)
        .build()
        .expect("load gameplay session");

    install_test_weapon_model_points(&mut session);
    install_test_actor_collision_bounds(&mut session);

    session
}

/// Installs synthetic loaded character-model bounds for every fixture AI agent.
pub(crate) fn install_test_actor_collision_bounds(session: &mut GameplaySession) {
    let mut bounds = std::collections::BTreeMap::new();

    for index in 0..session.mission().model_state.human_ai.len() {
        if let Some(agent) = session.ai_agent(index)
            && let Some(raw_task_index) = agent.target.soldier_raw_task_index
        {
            bounds.insert(
                raw_task_index,
                ActorCollisionBounds {
                    center_offset: WorldVector::vertical(1.0),
                    radius: 0.6,
                },
            );
        }
    }

    session.set_actor_collision_bounds(bounds);
}

/// Installs a synthetic loaded gun-model point 3 for every fixture weapon.
pub(crate) fn install_test_weapon_model_points(session: &mut GameplaySession) {
    let points: std::collections::BTreeMap<i32, WorldVector> = session
        .definitions()
        .weapons
        .iter()
        .map(|weapon| (weapon.identity.weapon_id, WorldVector::new(0.2, -0.15, 0.5)))
        .collect();

    session.set_weapon_launch_points(points.clone());
    session.set_weapon_model_points(points);

    let contacts: Vec<WorldVector> = [
        (-0.05, 0.0, 0.0),
        (0.05, 0.0, 0.0),
        (0.0, 0.0, -0.05),
        (0.0, 0.0, 0.05),
        (0.0, -0.08, 0.0),
        (0.0, 0.08, 0.0),
    ]
    .into_iter()
    .map(|(x, y, z)| WorldVector::new(x, y, z))
    .collect();
    let magic = ["135_01_1", "137_01_1"]
        .into_iter()
        .map(|name| (name.to_owned(), contacts.clone()))
        .collect();

    session.set_model_magic_vertices(magic);
}

pub(super) fn root_files() -> Vec<(&'static str, Vec<u8>)> {
    let weapon = build_script(&[flat_call(
        "DefineWeaponType",
        weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400),
    )]);
    let ammo = build_script(&[flat_call(
        "DefineAmmoType",
        ammo_args(4, "AMMO_ID_919", 919),
    )]);

    vec![
        ("weapons/glock/weapon.qvm", weapon),
        ("ammo/919/ammo.qvm", ammo),
        ("humanplayer/humanplayer.qvm", player_fixture_script()),
        ("material/material.qvm", material_fixture_script()),
        ("weapons/weaponconfig.qvm", config_fixture_script()),
        ("common/sounds/sounds.qvm", sound_fixture_script()),
        ("common/anims/000.iff", player_animation_fixture()),
        (
            "missions/location0/level1/mission.qvm",
            build_script(&[flat_call("DefineMission", manifest_args())]),
        ),
        ("missions/location0/level1/objects.qvm", build_script(&[])),
        (
            "missions/location0/level1/terrain/terrain.qvm",
            build_script(&[]),
        ),
    ]
}

/// Loads a session over synthetic objects and returns its fail-closed error.
fn load_error_with_objects(calls: Vec<ScriptCall>) -> crate::GameplayError {
    let (_temp, _root, result) = session_with_objects(calls);

    result.expect_err("unknown binding should fail closed")
}

/// Builds one synthetic session with custom `objects.qvm` callbacks.
pub(super) fn session_with_objects(
    calls: Vec<ScriptCall>,
) -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    Result<GameplaySession, crate::GameplayError>,
) {
    session_with_objects_and_sound_script(calls, None)
}

/// Builds one synthetic session with custom objects and optional common sounds.
pub(super) fn session_with_objects_and_sound_script(
    calls: Vec<ScriptCall>,
    sound_script: Option<Vec<u8>>,
) -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    Result<GameplaySession, crate::GameplayError>,
) {
    let mut files = root_files();

    for (path, bytes) in &mut files {
        if *path == "missions/location0/level1/objects.qvm" {
            *bytes = build_script(&calls);
        }

        if *path == "common/sounds/sounds.qvm"
            && let Some(sound_script) = &sound_script
        {
            *bytes = sound_script.clone();
        }
    }

    let (temp, root) = write_root(&files);
    let mission = igix_core::MissionPath::parse("location0/level1").expect("valid mission path");
    let mut result = GameplaySession::builder()
        .root(&root)
        .mission_path(&mission)
        .spawn_position(WorldVector::ZERO)
        .spawn_yaw(0.0)
        .build();

    if let Ok(session) = &mut result {
        install_test_weapon_model_points(session);
        install_test_actor_collision_bounds(session);
    }

    (temp, root, result)
}

#[test]
fn loader_builds_canonical_definitions_and_applies_weapon_override() {
    let (_temp, root) = write_root(&root_files());
    let definitions = GameplayDefinitions::load(&root).expect("load definitions");

    assert_eq!(definitions.weapon_seeds.len(), 1);
    assert_eq!(definitions.weapon_seeds[0].identity.damage_factor, 0.25);
    assert_eq!(definitions.weapons.len(), 1);
    assert_eq!(definitions.weapons[0].identity.damage_factor, 0.2);
    assert_eq!(
        definitions.weapons[0].projectile_task_type.name(),
        Some("TASKTYPE_GUNSHOT")
    );
    assert_eq!(
        definitions.weapons[0].weapon_task_type.name(),
        Some("TASKTYPE_GUN")
    );
    assert_eq!(definitions.ammo.len(), 1);
    assert_eq!(definitions.ammo[0].calibre_id, 919);
    assert_eq!(definitions.player.weapon_cycle, vec![1]);
    assert_eq!(definitions.player.ammo_limits[0].limit, 196);
    assert_eq!(definitions.materials.len(), 2);
    assert_eq!(definitions.materials[0].game_material.spec.name, "Concrete");
    assert_eq!(definitions.materials[1].index, 1);
    assert_eq!(definitions.materials[1].game_material.spec.name, "Ground");
    assert_eq!(definitions.sounds.count_kind("sound"), 38);
    assert_eq!(definitions.sounds.count_kind("graph"), 1);
}

#[test]
fn gameplay_session_fails_closed_on_unknown_player_add_ammo() {
    let add_ammo = flat_call(
        "Task_New",
        task_new_args(-1, "AddAmmo", &[text("AMMO_ID_MISSING"), int(5)]),
    );
    let player = flat_call(
        "Task_New",
        vec![
            int(0),
            text("HumanPlayer"),
            text("player.instance"),
            float(0.0),
            float(0.0),
            float(0.0),
            float(0.0),
            text("000_01_1"),
            int(0),
            nested(vec![add_ammo]),
        ],
    );
    let error = load_error_with_objects(vec![player]);

    assert_eq!(error.kind(), crate::GameplayErrorKind::UnknownDefinition);
}

#[test]
fn gameplay_session_fails_closed_on_unknown_pickup_constants() {
    let gun = flat_call(
        "Task_New",
        task_new_args(
            -1,
            "GunPickup",
            &[
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                text("WEAPON_ID_MISSING"),
            ],
        ),
    );
    let ammo = flat_call(
        "Task_New",
        task_new_args(
            -1,
            "AmmoPickup",
            &[
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                text("AMMO_ID_MISSING"),
                int(8),
            ],
        ),
    );

    assert_eq!(
        load_error_with_objects(vec![gun]).kind(),
        crate::GameplayErrorKind::UnknownDefinition
    );
    assert_eq!(
        load_error_with_objects(vec![ammo]).kind(),
        crate::GameplayErrorKind::UnknownDefinition
    );
}

#[test]
fn loader_reads_player_root_motion_animation_tracks() {
    let (_temp, root) = write_root(&root_files());
    let locomotion = crate::definitions::PlayerLocomotion::load(&root).expect("load locomotion");
    let expected_forward = 2000.0 / 4096.0;
    let expected_right = 1000.0 / 4096.0;

    assert!((locomotion.run.forward.forward - expected_forward).abs() < 1.0e-9);
    assert!((locomotion.run.right.right - expected_right).abs() < 1.0e-9);
    assert!((locomotion.walk.forward.forward - expected_forward).abs() < 1.0e-9);
    assert!((locomotion.crouch.right.right - expected_right).abs() < 1.0e-9);
}

#[test]
fn loader_reports_missing_definition_scripts_as_asset_errors() {
    let (_temp, root) = write_root(&[]);
    let error = GameplayDefinitions::load(&root).expect_err("missing definitions");

    assert_eq!(error.kind(), crate::GameplayErrorKind::Asset);
}

#[test]
fn unpaired_human_ai_task_fails_closed() {
    let human_ai = flat_call(
        "Task_New",
        task_new_args(11, "HumanAI", &[text("AITYPE_PATROL_AK"), int(0)]),
    );
    let (_temp, _root, result) = session_with_objects(vec![human_ai]);
    let error = result.expect_err("unpaired HumanAI must fail closed");

    assert!(
        error
            .reason()
            .contains("HumanAI task 11 has no authored soldier placement parent")
    );
}

#[test]
fn mission_spawn_preserves_authored_body_origin_and_starts_falling() {
    let player = flat_call(
        "Task_New",
        vec![
            int(0),
            text("HumanPlayer"),
            text("player.instance"),
            float(4096.0),
            float(-8192.0),
            float(12288.0),
            float(0.5),
            text("000_01_1"),
            int(0),
            nested(vec![]),
        ],
    );
    let (_temp, _root, result) = session_with_objects(vec![player]);
    let session = result.expect("synthetic session");
    let spawn = crate::host::MissionSpawn::from_mission(session.mission());

    assert_eq!(spawn.position.x, 0.0);
    assert!(
        (spawn.position.y + igix_core::HUMAN_BODY_ORIGIN_HEIGHT).abs() < 1.0e-9,
        "feet {:?}",
        spawn.position
    );
    assert_eq!(spawn.position.z, 0.0);
    assert!((spawn.yaw - f64::from(0.5_f32 + std::f32::consts::PI).to_degrees()).abs() < 1.0e-9);
    assert_eq!(session.hud().stance, crate::player::PlayerStance::Falling);
}

#[test]
fn gameplay_session_loads_and_steps_synthetic_mission() {
    let (_temp, root) = write_root(&root_files());
    let mut session = session_from_fixture_root(&root);
    let frame = session
        .step(
            &PlayerInput {
                forward: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("step gameplay");

    assert_eq!(session.definitions().weapons.len(), 1);
    assert!(frame.player.camera.position.z > 0.0);
    assert_eq!(frame.flow.tick, 1);

    let revision = session.mission_revision();

    session.retry();
    assert_eq!(session.tick(), 0);
    assert_eq!(session.mission_revision(), revision + 1);
}

/// Builds synthetic `HumanPlayerInput` script calls with the supplied file options.
fn human_input_objects(record: bool, playback: bool, file: &str) -> Vec<ScriptCall> {
    let declaration = flat_call(
        "Task_DeclareParameters",
        declaration_args(
            "HumanPlayerInput",
            &[
                ("Record", "bool8"),
                ("Playback", "bool8"),
                ("File", "String256"),
                ("Mapcomputer on expression", "VarString"),
            ],
        ),
    );
    let task = flat_call(
        "Task_New",
        task_new_args(
            75,
            "HumanPlayerInput",
            &[
                symbol(if record { "TRUE" } else { "FALSE" }),
                symbol(if playback { "TRUE" } else { "FALSE" }),
                text(file),
                text(""),
            ],
        ),
    );

    vec![declaration, task]
}

/// Builds one synthetic fixture root with the supplied object script calls.
fn root_with_objects(calls: Vec<ScriptCall>) -> (tempfile::TempDir, igix_assets::DataRoot) {
    let mut files = root_files();

    for (path, bytes) in &mut files {
        if *path == "missions/location0/level1/objects.qvm" {
            *bytes = build_script(&calls);
        }
    }

    write_root(&files)
}

/// Builds one synthetic session with the supplied object script calls.
fn session_with_root_objects(
    calls: Vec<ScriptCall>,
) -> (tempfile::TempDir, igix_assets::DataRoot, GameplaySession) {
    let (temp, root) = root_with_objects(calls);
    let session = session_from_fixture_root(&root);

    (temp, root, session)
}

#[test]
fn gameplay_session_records_and_replays_human_player_input() {
    let (_temp, root, mut recording) =
        session_with_root_objects(human_input_objects(true, false, "missions/rec/start.bin"));
    let input = PlayerInput {
        forward: true,
        ..PlayerInput::default()
    };

    recording
        .step(&input, &[], &CollisionWorld::default())
        .expect("record step");

    let bytes = root
        .read_relative("missions/rec/start.bin")
        .expect("recorded file");
    let encoded = crate::host::encode_player_inputs(&[input]);

    assert_eq!(bytes.as_ref(), encoded.as_slice());

    let (_play_temp, play_root) =
        root_with_objects(human_input_objects(false, true, "missions/rec/play.bin"));

    play_root
        .write_relative("missions/rec/play.bin", &encoded)
        .expect("write playback file");

    let mut playback = session_from_fixture_root(&play_root);
    let frame = playback
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("playback step");

    assert!(frame.player.camera.position.z > 0.0);
}

#[test]
fn gameplay_session_rejects_malformed_playback_file() {
    let (_temp, root) = root_with_objects(human_input_objects(false, true, "missions/rec/bad.bin"));

    root.write_relative("missions/rec/bad.bin", &[0_u8; 3])
        .expect("write malformed");

    let mission = igix_core::MissionPath::parse("location0/level1").expect("mission path");
    let error = GameplaySession::builder()
        .root(&root)
        .mission_path(&mission)
        .spawn_position(WorldVector::ZERO)
        .spawn_yaw(0.0)
        .build()
        .expect_err("malformed playback");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
}

/// Builds a minimal animation set containing every player locomotion clip.
fn player_animation_fixture() -> Vec<u8> {
    let clip_ids = [
        4, 37, 35, 64, 70, 68, 11, 10, 57, 74, 72, 75, 77, 76, 81, 80, 17, 41, 39, 27, 49, 47, 29,
        28,
    ];
    let mut list_payload = b"BOAL".to_vec();

    for clip_id in clip_ids {
        list_payload.extend(animation_group_fixture(clip_id));
    }

    let mut root_payload = b"BOBJ".to_vec();

    root_payload.extend(iff_chunk(b"FORM", &list_payload));

    iff_chunk(b"FORM", &root_payload)
}

/// Encodes one complete big-endian IFF chunk from tag and payload bytes.
fn iff_chunk(tag: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut chunk = tag.to_vec();

    chunk.extend((payload.len() as u32).to_be_bytes());
    chunk.extend(payload);

    if !chunk.len().is_multiple_of(2) {
        chunk.push(0);
    }

    chunk
}

/// Builds one synthetic `BOAN` group with a two-key root track.
fn animation_group_fixture(clip_id: i32) -> Vec<u8> {
    let mut header = 4800.0_f32.to_le_bytes().to_vec();

    header.extend(0x8000_0000_u32.to_le_bytes());
    header.extend(clip_id.to_le_bytes());

    let mut root_keys = Vec::new();

    for (time, x, y) in [(0.0_f32, 0.0_f32, 0.0_f32), (4800.0, 1000.0, 2000.0)] {
        root_keys.extend(x.to_le_bytes());
        root_keys.extend(y.to_le_bytes());
        root_keys.extend(0.0_f32.to_le_bytes());
        root_keys.extend(time.to_le_bytes());
        root_keys.extend([0_u8; 24]);
    }

    let mut children = iff_chunk(b"BOAH", &header);

    children.extend(iff_chunk(b"BOTH", &2_i32.to_le_bytes()));
    children.extend(iff_chunk(b"BOTD", &root_keys));

    let mut event = Vec::new();

    event.extend(1010_i32.to_le_bytes());
    event.extend(0_u32.to_le_bytes());
    event.extend(320.0_f32.to_le_bytes());
    event.extend([0_u8; 12]);
    children.extend(iff_chunk(b"BOEH", &1_i32.to_le_bytes()));
    children.extend(iff_chunk(b"BOED", &event));

    let mut group = b"BOAN".to_vec();

    group.extend(children);

    iff_chunk(b"FORM", &group)
}
