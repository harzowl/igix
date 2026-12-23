//! Native definition binding tests through synthetic QVM callbacks.

use crate::DataValue;
use crate::GameplayErrorKind;
use crate::definitions::{
    DefinitionRuntime, PlayerActionAnimation, PlayerAnimationClips, WeaponAnimations,
    WeaponDefinition, definition_runtime, load_sound_definitions,
};
use crate::definitions::{PhysicsEffectPayload, PhysicsObjectDefinition};
use crate::tests::fixtures::{
    ScriptCall, ammo_args, build_script, float, graph_args, int, material_game_args, nested,
    player_general_args, sound_definition_args, symbol, text, weapon_config_fields,
    weapon_seed_args, write_root,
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

/// Seeds one synthetic Glock weapon and returns its decoded animations.
fn seeded_weapon_animations(args: Vec<crate::tests::fixtures::FixtureArg>) -> WeaponAnimations {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(
        &mut runtime,
        "test/weapon.qvm",
        &[call("DefineWeaponType", args)],
    )
    .expect("seed");

    runtime.state().core_state.weapon_seeds[0]
        .animations
        .clone()
}

/// Asserts one recovered action state resolves the supplied loaded clip pair.
fn assert_action_clip_pair(
    animations: &WeaponAnimations,
    state: PlayerActionAnimation,
    weapon_clip: i32,
    upper_body_clip: i32,
) {
    assert_eq!(
        animations.action_clips(state),
        PlayerAnimationClips {
            weapon_clip: Some(weapon_clip),
            weapon_clip_loops: state.loops_weapon_clip(),
            upper_body_clip: Some(upper_body_clip),
        }
    );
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

    let seed = runtime.state().core_state.weapon_seeds[0].clone();

    assert_eq!(seed.identity.weapon_id, 1);
    assert_eq!(seed.identity.damage_factor, 0.25);
    assert_eq!(seed.ballistics.rounds_per_minute, 400);
    assert_eq!(seed.identity.script_constant, "WEAPON_ID_GLOCK");
    assert_eq!(seed.projectile_task_type.name(), Some("TASKTYPE_GUNSHOT"));

    run_calls(
        &mut runtime,
        "test/weaponconfig.qvm",
        &[configured_weapon_call()],
    )
    .expect("config");

    let configs = std::mem::take(&mut runtime.state_mut().core_state.weapon_config).records;
    let final_weapons = WeaponDefinition::apply_configs(
        std::slice::from_ref(&seed),
        configs,
        "test/weaponconfig.qvm",
    )
    .expect("apply");

    assert_eq!(final_weapons.len(), 1);
    assert_eq!(final_weapons[0].identity.damage_factor, 0.2);
    assert_eq!(final_weapons[0].presentation.extras.len(), 1);
    assert_eq!(
        final_weapons[0].presentation.extras[0],
        crate::definitions::WeaponExtra::Real {
            name: "Zoom - Min FOV (degrees)".to_owned(),
            value: 60.0,
        }
    );
    assert_eq!(seed.identity.damage_factor, 0.25);
}

#[test]
fn weapon_animation_clip_fields_follow_script_token_order() {
    let animations = seeded_weapon_animations(weapon_seed_args(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        0.25,
        400,
    ));

    assert_eq!(animations.core.stand, 10);
    assert_eq!(animations.core.moving, 11);
    assert_eq!(animations.fire.fire_primary, 12);
    assert_eq!(animations.fire.fire_secondary, 13);
    assert_eq!(animations.fire.fire_tertiary, 14);
    assert_eq!(animations.core.reload, 15);
    assert_eq!(animations.upper.upper_stand, 16);
    assert_eq!(animations.upper.upper_walk, 17);
    assert_eq!(animations.upper.upper_crouch, 18);
    assert_eq!(animations.upper.upper_crouch_run, 19);
    assert_eq!(animations.upper.upper_run, 20);
    assert_eq!(animations.upper.upper_fire, 21);
    assert_eq!(animations.upper.upper_reload, 22);
}

#[test]
fn weapon_action_animation_selection_uses_loaded_clips() {
    let animations = seeded_weapon_animations(weapon_seed_args(
        1,
        "WEAPON_ID_GLOCK",
        "Glock 17",
        0.25,
        400,
    ));

    assert_action_clip_pair(&animations, PlayerActionAnimation::Stand, 10, 16);
    assert_action_clip_pair(&animations, PlayerActionAnimation::Walk, 11, 17);
    assert_action_clip_pair(&animations, PlayerActionAnimation::Run, 11, 20);
    assert_action_clip_pair(&animations, PlayerActionAnimation::Crouch, 10, 18);
    assert_action_clip_pair(&animations, PlayerActionAnimation::CrouchRun, 10, 19);
    assert_action_clip_pair(&animations, PlayerActionAnimation::Fire, 12, 21);
    assert_action_clip_pair(&animations, PlayerActionAnimation::Reload, 15, 22);
    assert_action_clip_pair(
        &animations,
        PlayerActionAnimation::Variant { index: 0 },
        12,
        21,
    );
    assert_action_clip_pair(
        &animations,
        PlayerActionAnimation::Variant { index: 1 },
        13,
        21,
    );
    assert_action_clip_pair(
        &animations,
        PlayerActionAnimation::Variant { index: 2 },
        14,
        21,
    );
    assert_eq!(animations.alternate_fire_clip(), Some(13));
}

#[test]
fn weapon_animation_clip_below_unset_sentinel_fails_closed() {
    let mut runtime = definition_runtime().expect("runtime");
    let mut args = weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400);

    args[31] = int(-2);

    let error = run_calls(
        &mut runtime,
        "test/weapon.qvm",
        &[call("DefineWeaponType", args)],
    )
    .expect_err("invalid clip id must fail closed");

    assert_eq!(error.kind(), GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("StandAnim"));
}

#[test]
fn weapon_detection_event_range_parses_loaded_symbols() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(
        &mut runtime,
        "test/detection.qvm",
        &[call(
            "DefineWeaponType",
            weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400),
        )],
    )
    .expect("seed");

    let seed = runtime.state().core_state.weapon_seeds[0].clone();

    assert!(
        (seed
            .ai_detection_event_range_metres()
            .expect("normal range")
            - 30.0)
            .abs()
            < 1e-9
    );

    let mut silenced = seed.clone();
    silenced.ai_detection_event_range = DataValue::Symbol {
        name: "HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE".to_owned(),
    };
    assert!(
        (silenced
            .ai_detection_event_range_metres()
            .expect("silenced range")
            - 1.0)
            .abs()
            < 1e-9
    );

    let mut unknown = seed;
    unknown.ai_detection_event_range = DataValue::Symbol {
        name: "HUMANAI_DETECTIONEVENT_UNKNOWN_RANGE".to_owned(),
    };

    let error = unknown
        .ai_detection_event_range_metres()
        .expect_err("unknown range symbol");

    assert_eq!(error.kind(), GameplayErrorKind::InvalidValue);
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

mod materials;

use materials::assert_material_resolution;

#[test]
fn material_callbacks_project_q_and_game_values() {
    let mut runtime = definition_runtime().expect("runtime");

    run_calls(&mut runtime, "test/material.qvm", &material_calls()).expect("materials");

    let materials = std::mem::take(&mut runtime.state_mut().core_state.materials)
        .finish()
        .expect("materials");

    assert_eq!(materials.len(), 1);
    assert_eq!(materials[0].index, 0);
    assert_eq!(materials[0].q_material.primary.scaled, 1.0);
    assert_eq!(materials[0].q_material.secondary.real, 2.0);
    assert_eq!(materials[0].game_material.spec.name, "Concrete");
    assert_eq!(materials[0].game_material.spec.impact_sounds[0], "impact_0");
    assert_eq!(materials[0].game_material.primary_impact.decal_scale, 0.05);
    assert_material_resolution(&materials[0]);
}

#[test]
fn physics_effect_payload_reads_authored_missile_symbols_sprite_and_sound() {
    let definition = missile_definition(vec![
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
    ]);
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
    assert_eq!(definition.grenade_fuse_seconds(), Some(4.0));
}

/// Builds one recovered missile vehicle-physics prefix with four force records.
fn missile_payload_prefix() -> Vec<DataValue> {
    let mut payload = vec![DataValue::Int { value: 200 }];

    for _ in 0..3 {
        payload.push(DataValue::Float { value: 5.0 });
        payload.push(DataValue::Float { value: 0.8 });
    }

    payload.extend([
        DataValue::Int { value: 200 },
        DataValue::Float { value: 0.027 },
        DataValue::Float { value: 0.003 },
        DataValue::Int { value: 4 },
    ]);

    payload.resize(payload.len() + (4 * 7) + 3, DataValue::Int { value: 0 });

    payload
}

/// Appends the recovered direct-missile trailing fields to one prefix.
fn append_missile_fields(payload: &mut Vec<DataValue>) {
    payload.extend([
        DataValue::Symbol {
            name: "MISSILE_SMOKE_NORMAL".to_owned(),
        },
        DataValue::Symbol {
            name: "MISSILE_TYPE_MISSILE_DIRECT".to_owned(),
        },
        DataValue::Int { value: 4 },
        DataValue::Int { value: 1 },
        DataValue::Int { value: 50 },
        DataValue::Float { value: 0.25 },
        DataValue::Float { value: 0.5 },
        DataValue::Int { value: 1 },
        DataValue::Int { value: 1 },
        DataValue::Text {
            value: "smoke2.spr".to_owned(),
        },
        DataValue::Text {
            value: "radarwind_1".to_owned(),
        },
    ]);
}

/// Wraps one raw physics payload in a missile definition.
fn missile_definition(payload: Vec<DataValue>) -> PhysicsObjectDefinition {
    PhysicsObjectDefinition {
        task_type: DataValue::Symbol {
            name: "TASKTYPE_MISSILE".to_owned(),
        },
        spec: crate::definitions::physics::PhysicsObjectSpec {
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
            payload,
        },
    }
}

#[test]
fn physics_missile_payload_parses_positional_trail_fields() {
    let mut payload = missile_payload_prefix();

    append_missile_fields(&mut payload);

    let parsed = missile_definition(payload)
        .missile_payload()
        .expect("valid missile payload");

    assert_eq!(
        parsed.smoke_mode,
        crate::definitions::MissileSmokeMode::Normal
    );
    assert_eq!(parsed.missile_type, crate::definitions::MissileType::Direct);
    assert_eq!(parsed.emission_ticks, 4.0);
    assert!((parsed.angular_scale - 0.008_726_646).abs() < 1.0e-9);
    assert_eq!(parsed.unused_flight_scalar, 50.0);
    assert_eq!(parsed.smoke_size_metres, 0.25);
    assert_eq!(parsed.max_smoke_size_metres, 0.5);
    assert_eq!(parsed.emit_threshold, 1.0);
    assert_eq!(parsed.trail_duration_seconds, 1.0);
    assert_eq!(parsed.smoke_sprite, "smoke2.spr");
    assert_eq!(parsed.sound_name, "radarwind_1");
}

#[test]
fn physics_missile_payload_fails_closed_on_malformed_fields() {
    let mut truncated = missile_payload_prefix();

    append_missile_fields(&mut truncated);
    truncated.pop();

    let error = missile_definition(truncated)
        .missile_payload()
        .expect_err("missing sound payload");

    assert!(
        error.contains("truncated before missile sound name"),
        "{error}"
    );

    let mut negative_size = missile_payload_prefix();

    append_missile_fields(&mut negative_size);
    negative_size[47] = DataValue::Float { value: -0.25 };

    let error = missile_definition(negative_size)
        .missile_payload()
        .expect_err("negative smoke size");

    assert!(
        error.contains("missile smoke base size is not positive"),
        "{error}"
    );

    let mut unknown_mode = missile_payload_prefix();

    append_missile_fields(&mut unknown_mode);
    unknown_mode[42] = DataValue::Symbol {
        name: "MISSILE_SMOKE_UNKNOWN".to_owned(),
    };

    let error = missile_definition(unknown_mode)
        .missile_payload()
        .expect_err("unknown smoke mode");

    assert!(error.contains("unknown smoke mode"), "{error}");
}

#[test]
fn physics_effect_modes_validate_and_reject_unknown_symbols() {
    use crate::definitions::physics::{GrenadeExplosionMode, MissileSmokeMode};

    let payload = PhysicsEffectPayload {
        smoke_mode: Some("MISSILE_SMOKE_NONE".to_owned()),
        missile_type: None,
        explosion_mode: Some("GRENADE_EXPLOSIONTYPE_FLASHBANG".to_owned()),
        smoke_sprite: None,
        sound_name: None,
    };

    assert_eq!(payload.missile_smoke_mode(), Some(MissileSmokeMode::None));
    assert_eq!(
        payload.grenade_explosion_mode(),
        Some(GrenadeExplosionMode::Flashbang)
    );

    let unknown = PhysicsEffectPayload {
        smoke_mode: Some("MISSILE_SMOKE_UNKNOWN".to_owned()),
        missile_type: None,
        explosion_mode: Some("GRENADE_EXPLOSIONTYPE_UNKNOWN".to_owned()),
        smoke_sprite: None,
        sound_name: None,
    };

    assert_eq!(unknown.missile_smoke_mode(), None);
    assert_eq!(unknown.grenade_explosion_mode(), None);
}

fn sound_leaf(name: &str, sample: &str, looping: bool) -> ScriptCall {
    call("DefineSound", sound_definition_args(name, sample, looping))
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
    assert_eq!(catalog.playback_specs("door_open").len(), 1);
    assert!(!catalog.playback_specs("door_open")[0].offset_is_group_local);
    assert!(catalog.playback_specs("vehicles")[0].offset_is_group_local);
    assert!(catalog.playback_specs("DOOR_OPEN").is_empty());
    assert_eq!(
        catalog.playback_specs_ignore_ascii_case("DOOR_OPEN").len(),
        1
    );
    assert_eq!(
        catalog.playback_specs_ignore_ascii_case("Vehicles").len(),
        1
    );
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

    let player = std::mem::take(&mut runtime.state_mut().core_state.player)
        .finish()
        .expect("player definition");

    assert_eq!(player.weapon_cycle, vec![1, 1]);
    assert_eq!(player.categories[0].weapon_ids, vec![1, 1]);
    assert_eq!(player.ammo_limits[0].key, 4);
    assert_eq!(player.ammo_limits[0].limit, 196);
    assert_eq!(player.general.movement_tuning[16], 25.5);
}

#[test]
fn unused_weapon_and_ammo_metadata_preserves_authored_values() {
    let mut runtime = definition_runtime().expect("runtime");
    let mut seed = weapon_seed_args(1, "WEAPON_ID_GLOCK", "Glock 17", 0.25, 400);

    seed[27] = int(321);
    seed[28] = int(123);
    run_calls(
        &mut runtime,
        "test/weapon.qvm",
        &[call("DefineWeaponType", seed)],
    )
    .expect("weapon seed");
    run_calls(
        &mut runtime,
        "test/ammo.qvm",
        &[call("DefineAmmoType", ammo_args(4, "AMMO_ID_919", 919))],
    )
    .expect("ammo definition");

    let weapon = &runtime.state().core_state.weapon_seeds[0];
    let ammo = &runtime.state().core_state.ammo[0];

    assert_eq!(weapon.presentation.weapon_length, 321);
    assert_eq!(weapon.presentation.barrel_length, 123);
    assert_eq!(ammo.extra_float, 3.5);
    assert_eq!(ammo.final_token, "Sound0");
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
