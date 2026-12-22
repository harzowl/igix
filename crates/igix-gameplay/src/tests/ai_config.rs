//! Authored AI configuration table loading tests.

use crate::definitions::{AiConfigCatalog, AiConfigProfile};
use crate::tests::fixtures::{
    FixtureArg, ScriptCall, build_script, declaration_args, float, int, task_new_args, text,
    write_root,
};

/// Declared field names and types for `HumanAIConfigItem`.
const AI_CONFIG_FIELDS: [(&str, &str); 34] = [
    ("AI Type", "String256"),
    ("Difficulty", "String256"),
    ("Damage scale", "Real32"),
    ("Recoil threshold", "Real32"),
    ("Combat initial movement delay (in seconds)", "Real32"),
    ("Combat movement delay (in seconds)", "Real32"),
    ("Combat targeting timeout (in seconds)", "Real32"),
    ("Combat tracking distance (in meters)", "Real32"),
    ("Combat liedown mim distance (in meters)", "Real32"),
    ("Combat evasive action probability", "Real32"),
    ("Combat evasive stand roll / liedown probability", "Real32"),
    ("Combat evasive kneel roll / liedown probability", "Real32"),
    ("Combat evasive stand roll side probability", "Real32"),
    ("Combat evasive kneel roll side probability", "Real32"),
    ("Combat firing hit probability at minimum range", "Real32"),
    ("Combat firing hit probability at maximum range", "Real32"),
    ("Combat Firing Max Number Of Rounds per sequence", "Int32"),
    ("Combat firing Aim precision", "Real32"),
    ("Combat firing minimum clip percentage", "Real32"),
    ("Combat firing random clip percentage", "Real32"),
    ("Combat firing minimum delay (in seconds)", "Real32"),
    ("Combat firing random delay (in seconds)", "Real32"),
    ("Combat firing minimum shot delay (in seconds)", "Real32"),
    ("Combat firing random shot delay (in seconds)", "Real32"),
    ("Combat grenade throw probability", "Real32"),
    ("Combat grenade throw when reload probability", "Real32"),
    ("Combat grenade minimum distance (in meters)", "Real32"),
    ("Combat grenade maximum distance (in meters)", "Real32"),
    ("Combat grenade minimum fly time (in seconds)", "Real32"),
    ("Combat grenade random fly time (in seconds)", "Real32"),
    ("Combat grenade minimum explode time (in seconds)", "Real32"),
    ("Combat grenade random explode time (in seconds)", "Real32"),
    ("Close Combat hit probability", "Real32"),
    ("Close Combat damage", "Real32"),
];

/// Builds one synthetic `HumanAIConfigItem` field value list.
fn profile_values(max_rounds: FixtureArg) -> Vec<FixtureArg> {
    let mut values = vec![
        text("AITYPE_PATROL_AK"),
        text("GD_2"),
        float(0.5),
        float(0.25),
        float(0.5),
        float(0.75),
        float(10.0),
        float(15.0),
        float(15.0),
    ];

    for _ in 0..5 {
        values.push(float(0.5));
    }

    values.extend([
        float(1.0),
        float(0.3),
        max_rounds,
        float(0.2),
        float(0.1),
        float(0.2),
        float(0.5),
        float(0.25),
        float(0.1),
        float(0.05),
        float(0.33),
        float(0.1),
        float(10.0),
        float(60.0),
        float(0.5),
        float(0.5),
        float(0.3),
        float(0.7),
        float(0.4),
        float(0.5),
    ]);

    values
}

/// Builds a synthetic settings script containing one AI config profile.
fn settings_script(max_rounds: FixtureArg) -> Vec<u8> {
    build_script(&[
        ScriptCall {
            name: "Task_DeclareParameters",
            args: declaration_args("HumanAIConfigItem", &AI_CONFIG_FIELDS),
        },
        ScriptCall {
            name: "Task_New",
            args: task_new_args(-1, "HumanAIConfigItem", &profile_values(max_rounds)),
        },
    ])
}

/// Asserts every parsed profile field from the synthetic profile values.
fn assert_profile(profile: &AiConfigProfile) {
    assert_eq!(profile.ai_type, "AITYPE_PATROL_AK");
    assert_eq!(profile.difficulty, "GD_2");
    assert_eq!(profile.combat.ai_combat_core.damage_scale, 0.5);
    assert_eq!(profile.combat.ai_combat_core.recoil_threshold, 0.25);
    assert_profile_combat_movement(profile);
    assert_profile_firing_and_close(profile);
}

/// Asserts authored combat movement delays and tracking distance.
fn assert_profile_combat_movement(profile: &AiConfigProfile) {
    let combat = &profile.combat.ai_combat_combat;

    assert_eq!(combat.combat_initial_movement_delay_seconds, 0.5);
    assert_eq!(combat.combat_movement_delay_seconds, 0.75);
    assert_eq!(combat.combat_targeting_timeout_seconds, 10.0);
    assert_eq!(combat.combat_tracking_distance_metres, 15.0);
}

/// Asserts authored firing probabilities, delays and close-combat damage.
fn assert_profile_firing_and_close(profile: &AiConfigProfile) {
    let firing = &profile.combat.ai_combat_firing;
    let close = &profile.combat.ai_combat_close;

    assert_eq!(firing.firing_hit_probability_min_range, 1.0);
    assert_eq!(firing.firing_hit_probability_max_range, 0.3);
    assert_eq!(firing.firing_max_rounds_per_sequence, 30);
    assert_eq!(firing.firing_min_clip_percentage, 0.1);
    assert_eq!(firing.firing_random_clip_percentage, 0.2);
    assert_eq!(firing.firing_minimum_delay_seconds, 0.5);
    assert_eq!(firing.firing_random_delay_seconds, 0.25);
    assert_eq!(firing.firing_minimum_shot_delay_seconds, 0.1);
    assert_eq!(close.close_combat_hit_probability, 0.4);
    assert_eq!(close.close_combat_damage, 0.5);
}

#[test]
fn ai_config_loader_reads_typed_profiles_from_settings_script() {
    let (_temp, root) = write_root(&[("common/ai/settings.qvm", settings_script(int(30)))]);
    let catalog = AiConfigCatalog::load(&root).expect("load AI configs");

    assert_eq!(catalog.profiles.len(), 1);
    assert_profile(&catalog.profiles[0]);

    let combat = crate::systems::AiCombatConfig::from_profile(&catalog.profiles[0]);
    assert_eq!(combat.ai_combat_firing.firing_min_clip_percentage, 0.1);
    assert_eq!(combat.ai_combat_firing.firing_random_clip_percentage, 0.2);
    assert_eq!(
        catalog
            .profile("aitype_patrol_ak", "gd_2")
            .map(|profile| profile.combat.ai_combat_core.damage_scale),
        Some(0.5)
    );
}

#[test]
fn ai_config_loader_rejects_invalid_field_types_and_absent_files() {
    let (_temp, root) = write_root(&[("common/ai/settings.qvm", settings_script(text("bad")))]);
    let error = AiConfigCatalog::load(&root).expect_err("invalid max rounds");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);

    let (_missing_temp, missing_root) = write_root(&[]);
    let catalog = AiConfigCatalog::load(&missing_root).expect("missing optional settings");

    assert!(catalog.profiles.is_empty());
}
