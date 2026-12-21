//! Native definition binding tests through synthetic QVM callbacks.

use crate::DataValue;
use crate::GameplayErrorKind;
use crate::definitions::weapon::apply_weapon_configs;
use crate::definitions::{DefinitionRuntime, definition_runtime, load_sound_definitions};
use crate::definitions::{PhysicsEffectPayload, PhysicsObjectDefinition};
use crate::tests::fixtures::{
    ScriptCall, ammo_args, build_script, float, graph_args, int, material_game_args, nested,
    player_general_args, symbol, text, weapon_config_fields, weapon_seed_args, write_root,
};
use crate::tests::script_helpers::{call, run_calls};

fn register_weapon_and_ammo(runtime: &mut DefinitionRuntime) {
    run_calls(
        runtime,
        "test/registrations.qvm",
        &[
            call(
                "DefineWeaponType",
                weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400),
            ),
            call("DefineAmmoType", ammo_args(4, "AMMO_ID_919", 919)),
        ],
    )
    .expect("register weapon and ammo constants");
}

fn configured_weapon_call() -> ScriptCall {
    let mut parent = vec![int(1), text("WeaponConfig"), text("glock.config")];

    parent.extend(weapon_config_fields(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        0.2,
        400,
    ));
    parent.push(nested(vec![call(
        "Task_New",
        vec![
            int(2),
            text("TagItemReal32"),
            text("tag"),
            text("Zoom - Min FOV (degrees)"),
            float(60.0),
        ],
    )]));

    call("Task_New", parent)
}

#[test]
fn weapon_seed_config_override_and_tag_extras_apply() {
    let mut runtime = definition_runtime().expect("runtime");
    let seed_call = call(
        "DefineWeaponType",
        weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400),
    );

    run_calls(&mut runtime, "test/weapon.qvm", &[seed_call]).expect("seed");

    let seed = runtime.state().weapon_seeds[0].clone();

    assert_eq!(seed.weapon_id, 1);
    assert_eq!(seed.damage_factor, 0.25);
    assert_eq!(seed.rounds_per_minute, 400);
    assert_eq!(seed.script_constant, "WEAPON_ID_GLOCK");
    assert_eq!(seed.projectile_task_type.name(), Some("TASKTYPE_GUNSHOT"));

    run_calls(
        &mut runtime,
        "test/weaponconfig.qvm",
        &[configured_weapon_call()],
    )
    .expect("config");

    let configs = std::mem::take(&mut runtime.state_mut().weapon_config).records;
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

fn material_calls() -> Vec<ScriptCall> {
    vec![
        call("SetActiveMaterial", vec![int(0)]),
        call(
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
        call("DefineGameMaterial", material_game_args()),
    ]
}

/// Asserts loaded material response, audio and impact-effect helpers.
fn assert_material_resolution(material: &crate::definitions::MaterialDefinition) {
    assert_eq!(
        material.q_material.display_colour(),
        igix_mission::ColorRgb {
            red: 1.0,
            green: 1.0,
            blue: 1.0
        }
    );
    assert_eq!(material.penetration_threshold(), 1.0);
    assert!(material.penetrated_by(1.0));
    assert!(!material.penetrated_by(0.5));
    assert!((material.damage_response_scale() - 1.0 / 9.0).abs() < 1.0e-6);
    assert_eq!(material.impact_sound(0).as_deref(), Some("impact_0"));
    assert_eq!(material.impact_sound(1).as_deref(), Some("impact_1"));
    assert_eq!(material.impact_sound(7).as_deref(), Some("impact_1"));
    assert_eq!(material.footstep_sound(0).as_deref(), Some("step_0"));
    assert_eq!(material.footstep_sound(5).as_deref(), Some("step_5"));
    assert_eq!(material.footstep_sound(6).as_deref(), Some("step_3"));
    assert_eq!(material.landing_sound().as_deref(), Some("land"));
    assert_eq!(material.rain_sound().as_deref(), Some("rain"));

    let primary = material.impact_effect(false, 0);

    assert_eq!(primary.material_index, 0);
    assert_eq!(primary.material_name, "Concrete");
    assert_eq!(
        primary.colour,
        igix_mission::ColorRgb {
            red: 1.0,
            green: 1.0,
            blue: 1.0
        }
    );
    assert_eq!(primary.decal_texture, "bullethole_concrete.tex");
    assert_eq!(primary.secondary_texture, "dent_concrete.tex");
    assert_eq!(primary.decal_scale, 0.05);
    assert_eq!(primary.effect_resource, "1012_01_1");
    assert_eq!(primary.impact_sound.as_deref(), Some("impact_0"));
    assert!(!primary.passed_through);

    let secondary = material.impact_effect(true, 1);

    assert_eq!(secondary.decal_texture, "bullet2.tex");
    assert_eq!(secondary.decal_scale, 0.06);
    assert_eq!(secondary.effect_resource, "1013_01_1");
    assert_eq!(secondary.impact_sound.as_deref(), Some("impact_1"));
    assert!(secondary.passed_through);
}

#[test]
fn material_callbacks_project_q_and_game_values() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(&mut runtime, "test/material.qvm", &material_calls()).expect("materials");

    let materials = std::mem::take(&mut runtime.state_mut().materials)
        .finish()
        .expect("materials");

    assert_eq!(materials.len(), 1);
    assert_eq!(materials[0].index, 0);
    assert_eq!(materials[0].q_material.primary.scaled, 1.0);
    assert_eq!(materials[0].q_material.secondary.real, 2.0);
    assert_eq!(materials[0].game_material.name, "Concrete");
    assert_eq!(materials[0].game_material.impact_sounds[0], "impact_0");
    assert_eq!(materials[0].game_material.primary_impact.decal_scale, 0.05);
    assert_material_resolution(&materials[0]);
}

#[test]
fn physics_effect_payload_reads_authored_missile_symbols_sprite_and_sound() {
    let definition = PhysicsObjectDefinition {
        task_type: DataValue::Symbol {
            name: "TASKTYPE_MISSILE".to_owned(),
        },
        variant: 1,
        primary_tuning: 10.0,
        secondary_tuning: 0.4,
        tertiary_tuning: 5.0,
        quaternary_tuning: 0.4,
        name: "SAM".to_owned(),
        description: "Missile".to_owned(),
        model: "110_02_1".to_owned(),
        bones: Vec::new(),
        penultimate_tuning: 0.0,
        final_tuning: 0.0,
        payload: vec![
            DataValue::Int { value: 4 },
            DataValue::Symbol {
                name: "MISSILE_SMOKE_NORMAL".to_owned(),
            },
            DataValue::Symbol {
                name: "MISSILE_TYPE_MISSILE_DIRECT".to_owned(),
            },
            DataValue::Text {
                value: "smoke2.spr".to_owned(),
            },
            DataValue::Text {
                value: "radarwind_1".to_owned(),
            },
        ],
    };

    assert_eq!(
        definition.effect_payload(),
        PhysicsEffectPayload {
            smoke_mode: Some("MISSILE_SMOKE_NORMAL".to_owned()),
            missile_type: Some("MISSILE_TYPE_MISSILE_DIRECT".to_owned()),
            explosion_mode: None,
            smoke_sprite: Some("smoke2.spr".to_owned()),
            sound_name: Some("radarwind_1".to_owned()),
        }
    );
    assert_eq!(definition.first_positive_count(), Some(4));
}

fn sound_leaf(name: &str, sample: &str, looping: bool) -> ScriptCall {
    call(
        "DefineSound",
        vec![
            text(name),
            text(sample),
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
            symbol(if looping { "TRUE" } else { "FALSE" }),
        ],
    )
}

fn sound_calls() -> Vec<ScriptCall> {
    let trigger = call(
        "DefineTriggerOnce",
        vec![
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
    let child = sound_leaf("vehicle_hum", "VEHICLE_01", true);
    let group = call("DefineGroup", vec![text("vehicles"), nested(vec![child])]);

    vec![
        sound_leaf("door_open", "DOOR_01", false),
        call("DefineGraph", graph_args()),
        trigger,
        group,
    ]
}

#[test]
fn sound_callbacks_build_kinds_and_lookup_catalog() {
    let (_temp, root) = write_root(&[("common/sounds/sounds.qvm", build_script(&sound_calls()))]);

    let catalog = load_sound_definitions(&root, "common/sounds/sounds.qvm").expect("sound catalog");

    assert_eq!(catalog.count_kind("sound"), 2);
    assert_eq!(catalog.count_kind("graph"), 1);
    assert_eq!(catalog.count_kind("trigger_once"), 1);
    assert_eq!(catalog.count_kind("group"), 1);
    assert!(catalog.find("door_open").is_some());
    assert!(catalog.find("missing").is_none());
    assert_eq!(catalog.find("vehicles").expect("group").children.len(), 1);
    assert!(catalog.find("vehicle_hum").is_some());
}

fn player_calls() -> Vec<ScriptCall> {
    let cycle = call(
        "DefineHumanPlayerWeaponCycle",
        vec![symbol("WEAPON_ID_GLOCK"), symbol("WEAPON_ID_GLOCK")],
    );
    let mut category_args = Vec::new();

    for group in 0..9 {
        let count = if group == 0 { 2 } else { 0 };

        category_args.push(int(count));

        for _ in 0..count {
            category_args.push(symbol("WEAPON_ID_GLOCK"));
        }
    }

    vec![
        call("DefineHumanPlayerGeneral", player_general_args()),
        cycle,
        call("DefineHumanPlayerWeaponCategory", category_args),
        call(
            "DefineHumanPlayerAmmoLimit",
            vec![symbol("AMMO_ID_919"), int(196)],
        ),
    ]
}

#[test]
fn player_definition_resolves_symbols_and_limits() {
    let mut runtime = definition_runtime().expect("runtime");

    register_weapon_and_ammo(&mut runtime);

    run_calls(&mut runtime, "humanplayer/humanplayer.qvm", &player_calls())
        .expect("player definition");

    let player = std::mem::take(&mut runtime.state_mut().player)
        .finish()
        .expect("player definition");

    assert_eq!(player.weapon_cycle, vec![1, 1]);
    assert_eq!(player.categories[0].weapon_ids, vec![1, 1]);
    assert_eq!(player.ammo_limits[0].key, 4);
    assert_eq!(player.ammo_limits[0].limit, 196);
    assert_eq!(player.general.movement_tuning[16], 25.5);
}

#[test]
fn malformed_definition_callbacks_fail_closed() {
    let mut runtime = definition_runtime().expect("runtime");
    let malformed = call(
        "DefineAmmoType",
        ammo_args(4, "AMMO_ID_919", 919)[..14].to_vec(),
    );
    let error =
        run_calls(&mut runtime, "test/ammo.qvm", &[malformed]).expect_err("short ammo callback");

    assert_eq!(error.kind(), GameplayErrorKind::MalformedCallback);

    let mut args = ammo_args(4, "AMMO_ID_919", 919);

    args[6] = int(300);

    let error = run_calls(
        &mut runtime,
        "test/ammo.qvm",
        &[call("DefineAmmoType", args)],
    )
    .expect_err("bad color");

    assert_eq!(error.kind(), GameplayErrorKind::InvalidValue);
}
