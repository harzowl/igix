//! Synthetic data-root loader tests for all gameplay definitions.

use crate::GameplaySession;
use crate::definitions::load_gameplay_definitions;
use crate::player::{PlayerInput, WorldVector};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, ammo_args, build_script, float, graph_args, int, manifest_args,
    material_game_args, player_general_args, symbol, text, weapon_config_fields, weapon_seed_args,
    write_root,
};

fn flat_call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

fn player_fixture_script() -> Vec<u8> {
    let general = flat_call("DefineHumanPlayerGeneral", player_general_args());
    let cycle = flat_call(
        "DefineHumanPlayerWeaponCycle",
        vec![symbol("WEAPON_ID_GLOCK")],
    );
    let mut category_args = vec![int(1), symbol("WEAPON_ID_GLOCK")];

    for _ in 1..9 {
        category_args.push(int(0));
    }

    let categories = flat_call("DefineHumanPlayerWeaponCategory", category_args);
    let limits = flat_call(
        "DefineHumanPlayerAmmoLimit",
        vec![int(1), symbol("AMMO_ID_919"), int(196)],
    );

    build_script(&[general, cycle, categories, limits])
}

fn material_fixture_script() -> Vec<u8> {
    build_script(&[
        flat_call("SetActiveMaterial", vec![int(0)]),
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
        ),
        flat_call("DefineGameMaterial", material_game_args()),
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
    build_script(&[
        flat_call(
            "DefineSound",
            vec![
                text("sound_a"),
                text("SOUND_A"),
                float(0.0),
                float(0.0),
                float(0.0),
                float(1.0),
                float(0.0),
                float(30.0),
                int(-1),
                int(-1),
                int(-1),
                float(-1.0),
                symbol("FALSE"),
            ],
        ),
        flat_call("DefineGraph", graph_args()),
    ])
}

fn root_files() -> Vec<(&'static str, Vec<u8>)> {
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

#[test]
fn loader_builds_canonical_definitions_and_applies_weapon_override() {
    let (_temp, root) = write_root(&root_files());
    let definitions = load_gameplay_definitions(&root).expect("load definitions");

    assert_eq!(definitions.weapon_seeds.len(), 1);
    assert_eq!(definitions.weapon_seeds[0].damage_factor, 0.25);
    assert_eq!(definitions.weapons.len(), 1);
    assert_eq!(definitions.weapons[0].damage_factor, 0.2);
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
    assert_eq!(definitions.materials.len(), 1);
    assert_eq!(definitions.materials[0].game_material.name, "Concrete");
    assert_eq!(definitions.sounds.count_kind("sound"), 1);
    assert_eq!(definitions.sounds.count_kind("graph"), 1);
}

#[test]
fn loader_reports_missing_definition_scripts_as_asset_errors() {
    let (_temp, root) = write_root(&[]);
    let error = load_gameplay_definitions(&root).expect_err("missing definitions");

    assert_eq!(error.kind(), crate::GameplayErrorKind::Asset);
}

#[test]
fn gameplay_session_loads_and_steps_synthetic_mission() {
    let (_temp, root) = write_root(&root_files());
    let mission = igix_core::MissionPath::parse("location0/level1").expect("valid mission path");
    let mut session = GameplaySession::load(&root, &mission, WorldVector::new(0.0, 0.0, 0.0), 0.0)
        .expect("load gameplay session");
    let frame = session
        .step(
            &PlayerInput {
                forward: true,
                ..PlayerInput::default()
            },
            &[],
            &[],
        )
        .expect("step gameplay");

    assert_eq!(session.definitions().weapons.len(), 1);
    assert!(frame.player.camera.position.z > 0.0);
    assert_eq!(frame.flow.tick, 1);
    session.retry();
    assert_eq!(session.tick(), 0);
}
