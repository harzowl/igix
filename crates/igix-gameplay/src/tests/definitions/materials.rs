//! Material callback assertion helpers.

/// Asserts loaded material response, audio and impact-effect helpers.
pub(super) fn assert_material_resolution(material: &crate::definitions::MaterialDefinition) {
    assert_material_scalar_responses(material);
    assert_material_sound_slots(material);
    assert_material_primary_impact(material);
    assert_material_secondary_impact(material);
}

/// Asserts material penetration and damage response values.
pub(super) fn assert_material_scalar_responses(material: &crate::definitions::MaterialDefinition) {
    assert_eq!(material.penetration_threshold(), 1.0);
    assert!(!material.penetrated_by(1.0));
    assert!(material.penetrated_by(2.0));
    assert!(material.penetrated_with_roll(1.0, 0.59));
    assert!(!material.penetrated_with_roll(1.0, 0.6));
    assert!(!material.penetrated_by(0.5));
    assert!(material.camera_pass_through());

    let mut solid = material.clone();

    solid.q_material.primary.real = 0.0;
    assert!(!solid.camera_pass_through());
    assert_eq!(material.ricochet_angle_degrees(), 2.0);
    assert!(material.ricochet_chance(std::f32::consts::FRAC_PI_2, false) > 0.0);
    assert_eq!(material.ricochet_chance(0.0, true), 0.0);
    assert_eq!(material.game_material.spec.response_tertiary, 3.0);
    assert!(!material.game_material.spec.flag);
    assert_eq!(material.game_material.spec.tuning_value, 4.0);
    assert_eq!(material.game_material.spec.hit_sound_a, "Hit0");
    assert_eq!(material.game_material.spec.hit_sound_b, "Hit1");
    assert_eq!(
        material.game_material.primary_task_type.name(),
        Some("TASKTYPE_GUNSHOTEFFECT")
    );
    assert_eq!(
        material.game_material.secondary_task_type.name(),
        Some("TASKTYPE_GUNSHOTEFFECT")
    );
}

/// Asserts material impact, footstep, landing and rain sound slots.
pub(super) fn assert_material_sound_slots(material: &crate::definitions::MaterialDefinition) {
    assert_eq!(material.impact_sound(0).as_deref(), Some("impact_0"));
    assert_eq!(material.impact_sound(1).as_deref(), Some("impact_1"));
    assert_eq!(material.impact_sound(7).as_deref(), Some("impact_1"));
    assert_eq!(material.footstep_sound(0).as_deref(), Some("step_0"));
    assert_eq!(material.footstep_sound(5).as_deref(), Some("step_5"));
    assert_eq!(material.footstep_sound(6).as_deref(), Some("step_3"));
    assert_eq!(material.landing_sound().as_deref(), Some("land"));
    assert_eq!(material.rain_sound().as_deref(), Some("rain"));
}

/// Asserts the primary concrete impact response and decal.
pub(super) fn assert_material_primary_impact(material: &crate::definitions::MaterialDefinition) {
    let primary = material.impact_effect(false, 0);

    assert_eq!(primary.material_index, 0);
    assert_eq!(primary.material_name, "Concrete");
    assert_eq!(primary.decal_texture, "bullethole_concrete.tex");
    assert_eq!(primary.secondary_texture, "dent_concrete.tex");
    assert_eq!(primary.decal_scale, 0.05);
    assert_eq!(primary.effect_resource, "1012_01_1");
    assert_eq!(primary.impact_sound.as_deref(), Some("impact_0"));
    assert!(!primary.passed_through);
    assert!(primary.dust_enabled);
    assert!(!primary.secondary_explosion_enabled);
    assert_eq!(
        material.surface_impact_effect(false, 0),
        material.impact_effect(false, 0)
    );
}

/// Asserts the secondary bullet impact response and decal.
pub(super) fn assert_material_secondary_impact(material: &crate::definitions::MaterialDefinition) {
    let secondary = material.impact_effect(true, 1);

    assert_eq!(secondary.decal_texture, "bullet2.tex");
    assert_eq!(secondary.decal_scale, 0.06);
    assert_eq!(secondary.effect_resource, "1013_01_1");
    assert_eq!(secondary.impact_sound.as_deref(), Some("impact_1"));
    assert!(secondary.passed_through);
    assert!(secondary.dust_enabled);
    assert!(!secondary.secondary_explosion_enabled);

    let back_face = material.surface_impact_effect(true, 1);

    assert_eq!(back_face.decal_texture, "bullet2.tex");
    assert_eq!(back_face.effect_resource, "1013_01_1");
    assert_eq!(back_face.impact_sound.as_deref(), Some("impact_1"));
    assert!(back_face.dust_enabled);
}
