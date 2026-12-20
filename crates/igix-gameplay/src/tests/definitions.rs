//! Direct extraction tests for gameplay definition parsers.

use std::collections::HashMap;

use igix_qvm::{CallbackKind, RecordedCall, Value};

use crate::GameplayErrorKind;
use crate::definitions::sound::extract_sound_catalog;
use crate::definitions::weapon::{apply_weapon_configs, parse_weapon_config_script};
use crate::definitions::weapon_core::parse_weapon_seed;
use crate::tests::fixtures::{
    FixtureArg, ammo_args, float, graph_args, int, material_game_args, player_general_args,
    recorded, symbol, text, to_value, weapon_config_fields, weapon_seed_args,
};

fn base_symbols() -> HashMap<String, i32> {
    [
        ("WEAPONTYPE_PISTOL", 1),
        ("SIGHTDISPLAYTYPE_CROSSHAIR", 1),
        ("AMMODISPLAYTYPE_CLIP", 2),
        ("WEAPON_ID_GLOCK", 1),
        ("AMMO_ID_919", 4),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

fn with_unit(values: &[FixtureArg], count: usize) -> Vec<Value> {
    let mut raw: Vec<Value> = values.iter().map(to_value).collect();

    raw.extend(std::iter::repeat_n(Value::Unit, count));

    raw
}

fn extra_tag_call() -> RecordedCall {
    RecordedCall {
        script: "test/weaponconfig.qvm".to_owned(),
        pc: 2,
        callback: CallbackKind::TaskNew,
        arguments: vec![
            Value::Int { value: 2 },
            Value::String {
                text: "TagItemReal32".to_owned(),
            },
            Value::String {
                text: "tag".to_owned(),
            },
            Value::String {
                text: "Zoom - Min FOV (degrees)".to_owned(),
            },
            Value::Float { value: 60.0 },
        ],
    }
}

fn configured_weapon_call(damage: f32) -> RecordedCall {
    let mut args = vec![int(1), text("WeaponConfig"), text("glock.config")];

    args.extend(weapon_config_fields(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        damage,
        400,
    ));

    RecordedCall {
        script: "test/weaponconfig.qvm".to_owned(),
        pc: 20,
        callback: CallbackKind::TaskNew,
        arguments: with_unit(&args, 1),
    }
}

#[test]
fn weapon_seed_config_override_and_tag_extras_apply() {
    let symbols = base_symbols();
    let seed_call = recorded(
        CallbackKind::DefineWeaponType,
        &weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400),
    );
    let seed = parse_weapon_seed(&seed_call, &symbols).expect("seed");

    assert_eq!(seed.weapon_id, 1);
    assert_eq!(seed.damage_factor, 0.25);
    assert_eq!(seed.rounds_per_minute, 400);
    assert_eq!(seed.script_constant, "WEAPON_ID_GLOCK");
    assert_eq!(seed.projectile_task_type.name(), Some("TASKTYPE_GUNSHOT"));

    let calls = [extra_tag_call(), configured_weapon_call(0.2)];
    let configs = parse_weapon_config_script(&calls, &symbols).expect("config");
    let final_weapons = apply_weapon_configs(
        std::slice::from_ref(&seed),
        configs,
        "test/weaponconfig.qvm",
    )
    .expect("apply");

    assert_eq!(final_weapons.len(), 1);
    assert_eq!(final_weapons[0].damage_factor, 0.2);
    assert_eq!(final_weapons[0].extras.len(), 1);
    assert_eq!(
        final_weapons[0].extras[0],
        crate::definitions::WeaponExtra::Real {
            name: "Zoom - Min FOV (degrees)".to_owned(),
            value: 60.0,
        }
    );
    assert_eq!(seed.damage_factor, 0.25);
}

fn material_calls() -> Vec<RecordedCall> {
    vec![
        recorded(
            CallbackKind::SetActiveMaterial,
            &[FixtureArg::Int { value: 0 }],
        ),
        recorded(
            CallbackKind::DefineQMaterial,
            &[
                float(1.0),
                float(2.0),
                float(3.0),
                int(1_048_576),
                int(1_048_576),
                int(1_048_576),
            ],
        ),
        recorded(CallbackKind::DefineGameMaterial, &material_game_args()),
    ]
}

fn sound_calls() -> Vec<RecordedCall> {
    let sound = recorded(
        CallbackKind::DefineSound,
        &[
            text("door_open"),
            text("DOOR_01"),
            float(0.0),
            float(1.0),
            float(2.0),
            float(0.7),
            float(0.0),
            float(30.0),
            int(-1),
            int(-1),
            int(-1),
            float(-1.0),
            symbol("FALSE"),
        ],
    );
    let graph = recorded(CallbackKind::DefineGraph, &graph_args());
    let trigger = recorded(
        CallbackKind::DefineTriggerOnce,
        &[
            text("alarm_1"),
            text("ALARM_01"),
            float(0.0),
            float(0.0),
            float(0.0),
            float(1.0),
            float(0.0),
            float(50.0),
            float(-1.0),
            int(0),
            int(-1),
            int(-1),
            int(-1),
            symbol("FALSE"),
            symbol("TRUE"),
        ],
    );
    let group = recorded(
        CallbackKind::DefineGroup,
        &[text("vehicles"), text(""), text("")],
    );

    vec![sound, graph, trigger, group]
}

#[test]
fn material_callbacks_project_q_and_game_values() {
    let materials =
        crate::definitions::material::extract_materials(&material_calls()).expect("materials");

    assert_eq!(materials.len(), 1);
    assert_eq!(materials[0].index, 0);
    assert_eq!(materials[0].q_material.primary.scaled, 1.0);
    assert_eq!(materials[0].q_material.secondary.real, 2.0);
    assert_eq!(materials[0].game_material.name, "Concrete");
    assert_eq!(materials[0].game_material.impact_sounds[0], "impact_0");
    assert_eq!(materials[0].game_material.primary_impact.decal_scale, 0.05);
}

#[test]
fn sound_callbacks_build_kinds_and_lookup_catalog() {
    let catalog = extract_sound_catalog(&sound_calls()).expect("sound catalog");

    assert_eq!(catalog.count_kind("sound"), 1);
    assert_eq!(catalog.count_kind("graph"), 1);
    assert_eq!(catalog.count_kind("trigger_once"), 1);
    assert_eq!(catalog.count_kind("group"), 1);
    assert!(catalog.find("door_open").is_some());
    assert!(catalog.find("missing").is_none());
}

fn player_calls() -> Vec<RecordedCall> {
    let cycle = recorded(
        CallbackKind::DefineHumanPlayerWeaponCycle,
        &[symbol("WEAPON_ID_GLOCK"), symbol("WEAPON_ID_GLOCK")],
    );
    let mut category_args = Vec::new();

    for group in 0..9 {
        let count = if group == 0 { 2 } else { 0 };

        category_args.push(int(count));

        for _ in 0..count {
            category_args.push(symbol("WEAPON_ID_GLOCK"));
        }
    }

    let categories = recorded(
        CallbackKind::DefineHumanPlayerWeaponCategory,
        &category_args,
    );
    let limits = recorded(
        CallbackKind::DefineHumanPlayerAmmoLimit,
        &[int(1), symbol("AMMO_ID_919"), int(196)],
    );
    let general = recorded(
        CallbackKind::DefineHumanPlayerGeneral,
        &player_general_args(),
    );

    vec![general, cycle, categories, limits]
}

#[test]
fn player_definition_resolves_symbols_and_limits() {
    let player =
        crate::definitions::player::extract_player_definition(&player_calls(), &base_symbols())
            .expect("player definition");

    assert_eq!(player.weapon_cycle, vec![1, 1]);
    assert_eq!(player.categories[0].weapon_ids, vec![1, 1]);
    assert_eq!(player.ammo_limits[0].key, 4);
    assert_eq!(player.ammo_limits[0].limit, 196);
    assert_eq!(player.general.movement_tuning[16], 25.5);
}

#[test]
fn malformed_definition_callbacks_fail_closed() {
    let malformed = recorded(
        CallbackKind::DefineAmmoType,
        &ammo_args(4, "AMMO_ID_919", 919)[..14],
    );
    let error = crate::definitions::ammo::parse_ammo_definition(&malformed)
        .expect_err("short ammo callback");

    assert_eq!(error.kind(), GameplayErrorKind::MalformedCallback);

    let mut args = ammo_args(4, "AMMO_ID_919", 919);

    args[6] = int(300);

    let bad_color = recorded(CallbackKind::DefineAmmoType, &args);

    assert_eq!(
        crate::definitions::ammo::parse_ammo_definition(&bad_color)
            .expect_err("bad color")
            .kind(),
        GameplayErrorKind::InvalidValue
    );
}
