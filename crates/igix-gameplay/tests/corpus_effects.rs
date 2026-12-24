//! Opt-in retail corpus checks for authored effect tasks and material data.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::definitions::GameplayDefinitions;
use igix_gameplay::flow::MissionFlowRuntime;
use igix_mission::MissionData;
use igix_test_support::corpus_root;

/// Asserts authored Concrete material response and camera pass-through fields.
fn assert_material_payload(definitions: &GameplayDefinitions) {
    let concrete = definitions
        .material_by_name("Concrete")
        .expect("Concrete material");

    assert_eq!(concrete.index, 11);
    assert_eq!(concrete.penetration_threshold(), 5.0);
    assert_eq!(concrete.game_material.spec.footstep_sounds.len(), 6);
    assert_eq!(concrete.landing_sound().as_deref(), Some("land_ground_3"));
    assert_eq!(concrete.rain_sound().as_deref(), Some("rain_2"));
    assert_eq!(
        concrete.impact_effect(false, 0).decal_texture,
        "bullethole_concrete.tex"
    );
    assert_eq!(
        concrete.impact_effect(true, 0).secondary_texture,
        "bullethole_concrete.tex"
    );
    assert!((concrete.impact_effect(true, 0).decal_scale - 0.06).abs() < 1e-6);
    assert!(!concrete.camera_pass_through());
    assert!(
        definitions
            .material_by_name("Glass")
            .expect("Glass material")
            .camera_pass_through()
    );
    assert!(
        !definitions
            .material_by_name("Wood")
            .expect("Wood material")
            .camera_pass_through()
    );

    let primary = concrete.surface_impact_effect(false, 0);

    assert_eq!(primary.decal_texture, "bullethole_concrete.tex");
    assert_eq!(primary.secondary_texture, "dent_concrete.tex");
    assert_eq!(primary.effect_resource, "1012_01_1");
    assert!(primary.dust_enabled);
    assert!(primary.secondary_explosion_enabled);

    let secondary = concrete.impact_effect(true, 0);

    assert!(!secondary.dust_enabled);
    assert!(!secondary.secondary_explosion_enabled);
}

/// Asserts positional loaded direct-missile trail payload fields.
fn assert_direct_missile_payload(loaded: &igix_gameplay::definitions::MissilePhysicsPayload) {
    assert_eq!(
        loaded.smoke_mode,
        igix_gameplay::definitions::MissileSmokeMode::Normal
    );
    assert_eq!(
        loaded.missile_type,
        igix_gameplay::definitions::MissileType::Direct
    );
    assert_eq!(loaded.emission_ticks, 4.0);
    assert_eq!(loaded.unused_flight_scalar, 50.0);
    assert_eq!(loaded.smoke_size_metres, 0.25);
    assert_eq!(loaded.max_smoke_size_metres, 0.5);
    assert_eq!(loaded.emit_threshold, 1.0);
    assert_eq!(loaded.trail_duration_seconds, 1.0);
    assert_eq!(loaded.smoke_sprite, "smoke2.spr");
    assert_eq!(loaded.sound_name, "radarwind_1");
}

/// Asserts missile physics payload fields.
fn assert_missile_payload(definitions: &GameplayDefinitions) {
    let missile = definitions
        .physics_objects
        .iter()
        .find(|physics| physics.spec.model == "110_02_1")
        .expect("RPG physics definition");
    let payload = missile.effect_payload();

    assert_eq!(payload.smoke_mode.as_deref(), Some("MISSILE_SMOKE_NORMAL"));
    assert_eq!(
        payload.missile_type.as_deref(),
        Some("MISSILE_TYPE_MISSILE_DIRECT")
    );
    assert_eq!(payload.smoke_sprite.as_deref(), Some("smoke2.spr"));
    assert_eq!(payload.sound_name.as_deref(), Some("radarwind_1"));

    let loaded = missile
        .missile_payload()
        .expect("positional missile payload");

    assert_direct_missile_payload(&loaded);

    let hind = definitions
        .physics_objects
        .iter()
        .find(|physics| physics.spec.model == "700_10_1")
        .expect("Hind rocket physics definition")
        .missile_payload()
        .expect("Hind missile payload");

    assert_eq!(
        hind.missile_type,
        igix_gameplay::definitions::MissileType::HindHelicopter
    );
    assert_eq!(hind.emission_ticks, 30.0);
    assert_eq!(hind.smoke_size_metres, 0.1);
    assert_eq!(hind.max_smoke_size_metres, 0.9);
    assert_eq!(hind.trail_duration_seconds, 4.0);
}

/// Loads one retail mission by level number for corpus effect checks.
fn load_level_mission(root: &DataRoot, level: usize) -> MissionData {
    let mission_path = MissionPath::parse(&format!("location0/level{level}")).expect("path");

    MissionData::builder()
        .root(root)
        .mission(&mission_path)
        .build()
        .expect("load mission")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_location_missions_load_authored_effect_tasks_and_material_data() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = GameplayDefinitions::load(&root).expect("load definitions");

    assert_material_payload(&definitions);
    assert_missile_payload(&definitions);

    let mut smoke = 0_usize;
    let mut rain = 0_usize;
    let mut mines = 0_usize;
    let mut explode_objects = 0_usize;

    for level in 1..=14 {
        let mission = load_level_mission(&root, level);
        let mut flow = MissionFlowRuntime::load(&mission).expect("load flow");

        smoke += mission.effect_state.smoke_effects.len();
        rain += mission.effect_state.rain_effects.len();
        mines += mission.effect_state.mine_fields.len();
        explode_objects += mission.effect_state.explode_objects.len();
        flow.step().expect("step flow");

        if !mission.effect_state.rain_effects.is_empty() {
            assert_eq!(
                flow.weather_states().len(),
                mission.effect_state.rain_effects.len()
            );
        }

        if level == 1 {
            assert!(flow.drain_effect_events().iter().any(|event| matches!(
                event,
                igix_gameplay::flow::MissionEffectEvent::SmokeEmission { .. }
            )));
        }
    }

    assert_eq!(smoke, 74);
    assert_eq!(rain, 8);
    assert_eq!(mines, 2);
    assert_eq!(explode_objects, 200);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_hidden_smoke_stops_after_container_disables() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission = load_level_mission(&root, 1);
    let mut flow = MissionFlowRuntime::load(&mission).expect("load flow");

    flow.step().expect("initial flow step");
    flow.drain_effect_events();

    for step in 0..120 {
        flow.step().expect("hidden smoke step");

        let emitted_smoke = flow.drain_effect_events().iter().any(|event| {
            matches!(
                event,
                igix_gameplay::flow::MissionEffectEvent::SmokeEmission { .. }
            )
        });

        assert!(!emitted_smoke, "hidden smoke emitted on step {step}");
    }
}
