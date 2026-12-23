//! Opt-in retail level1 mission extraction invariants.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::{MagicObjectDefinition, MissionData, StaticModelKind};
use igix_qvm::Value;
use igix_test_support::corpus_root;

fn level1_data() -> MissionData {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");

    MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level1 bootstrap extraction")
}

fn level8_data() -> MissionData {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level8").expect("valid mission path");

    MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level8 bootstrap extraction")
}

fn level3_data() -> MissionData {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level3").expect("valid mission path");

    MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level3 bootstrap extraction")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_loads_lod_settings_and_global_model_distances() {
    let data = level1_data();
    let lod_settings = data.lod_state.lod_settings.expect("level1 LODSettings");

    assert_eq!(lod_settings.spline_first_switch_scale, 50.0);
    assert_eq!(lod_settings.rigid_first_switch_scale, 65.0);
    assert_eq!(lod_settings.bone_first_switch_scale, 65.0);
    assert_eq!(lod_settings.spline_cutoff_scale, 2450.0);
    assert_eq!(lod_settings.rigid_cutoff_scale, 2450.0);
    assert_eq!(lod_settings.bone_cutoff_scale, 1600.0);
    assert_eq!(lod_settings.radius_influence, 0.25);
    assert_eq!(lod_settings.ideal_radius, 15.0);
    assert_eq!(data.lod_state.model_lod_settings.len(), 462);

    let entry = data
        .lod_state
        .model_lod_settings
        .iter()
        .find(|record| record.model == "300_01_1")
        .expect("300_01_1 model LOD settings");

    assert_eq!(entry.distance_to_lod1, 7.0);
    assert_eq!(entry.distance_to_lod2, 17.0);
    assert_eq!(entry.distance_to_lod3, 30.0);
    assert_eq!(entry.distance_to_lod4, 35.0);
    assert_eq!(entry.distance_to_cutoff, 50.0);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_extracts_manifest_and_placement_counts() {
    let data = level1_data();
    let manifest = &data.world_state.manifest;

    assert_eq!((manifest.mission_id, manifest.next_mission_id), (1, 2));
    assert_eq!(manifest.level_resource_path, "missions/location0/level1");
    assert_eq!(manifest.common_resource_path, "missions/location0/common");
    assert_eq!(manifest.picture_resource, "mission1.spr");
    assert_eq!(
        manifest.pending_field_empty_string,
        Value::String {
            text: String::new()
        }
    );
    assert_eq!(data.world_state.declarations.len(), 56);
    assert_eq!(data.world_state.raw_tasks.len(), 1_360);
    assert_eq!(data.world_state.buildings.len(), 26);
    assert_eq!(data.world_state.rigid_objects.len(), 380);
    assert_eq!(data.world_state.doors.len(), 23);
    assert_eq!(data.world_state.human_players.len(), 1);
    assert_eq!(
        data.world_state.human_players[0].heading_model.model,
        "000_01_1"
    );
    assert_eq!(
        data.world_state.human_players[0].heading_model.gamma,
        3.095987
    );
}

/// Asserts level1 AI graph task, node, link and route invariants.
fn assert_level1_ai_graph(level1: &MissionData) {
    assert_eq!(level1.summary_state.ai_graph_tasks.len(), 11);
    assert_eq!(level1.summary_state.ai_graphs.len(), 11);

    let graph = level1
        .summary_state
        .ai_graphs
        .iter()
        .find(|graph| graph.task_id() == 7)
        .expect("level1 graph 7");
    let task = level1
        .summary_state
        .ai_graph_tasks
        .iter()
        .find(|task| task.header.task_id == 7)
        .expect("level1 graph 7 task");

    assert!(!task.update);
    assert_eq!(task.graph_data_nodes, 11);
    assert_eq!(task.declared_max_nodes, 100);
    assert_eq!(task.graph_data_links, 8);
    assert_eq!(task.params.cover_mid_offset, 1.0);
    assert!((task.params.link_width - 0.3).abs() < 1.0e-6);
    assert!(!task.params.precise_links);
    assert_eq!(graph.nodes().len(), 11);
    assert_eq!(graph.file.links.len(), 8);
    assert_eq!(graph.route_hops(1, 2), Some(vec![6, 2]));
    assert!(
        graph
            .nearest_node(graph.node_world_raw(1).expect("node 1 world"), false)
            .is_some()
    );
}

/// Asserts level8 legacy AI graph task, node, link and route invariants.
fn assert_level8_ai_graph(level8: &MissionData) {
    assert_eq!(
        level8.summary_state.ai_graph_tasks.len(),
        level8.summary_state.ai_graphs.len()
    );

    let legacy = level8
        .summary_state
        .ai_graphs
        .iter()
        .find(|graph| graph.task_id() == 7)
        .expect("level8 legacy graph 7");

    assert_eq!(legacy.nodes().len(), 3);
    assert_eq!(legacy.file.links.len(), 3);
    assert!(legacy.route_hops(1, 3).is_some());
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_and_level8_load_ai_graph_tasks_and_files() {
    let level1 = level1_data();

    assert_level1_ai_graph(&level1);

    let level8 = level8_data();

    assert_level8_ai_graph(&level8);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn every_retail_level_loads_its_ai_graph_files() {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let missions = root.path().join("missions");

    for location in std::fs::read_dir(&missions).expect("missions directory") {
        let location = location.expect("location entry").path();

        if !location.is_dir() {
            continue;
        }

        for level in std::fs::read_dir(&location).expect("location directory") {
            let level = level.expect("level entry").path();
            let name = level
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();

            if !level.is_dir() || name == "common" {
                continue;
            }

            let location_name = location
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let relative = format!("{location_name}/{name}");
            let path = MissionPath::parse(&relative).expect("mission path");
            let data = MissionData::builder()
                .root(&root)
                .mission(&path)
                .build()
                .unwrap_or_else(|error| panic!("{relative} failed to load AI graphs: {error}"));

            assert_eq!(
                data.summary_state.ai_graphs.len(),
                data.summary_state.ai_graph_tasks.len()
            );
            assert!(
                data.summary_state
                    .ai_graphs
                    .iter()
                    .all(|graph| !graph.nodes().is_empty())
            );
        }
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_extracts_terrain_discard_tasks() {
    let data = level3_data();
    let count_name = |name: &str| {
        data.environment_state
            .terrain_discards
            .iter()
            .filter(|discard| discard.header.script_name == name)
            .count()
    };

    assert_eq!(data.environment_state.terrain_discards.len(), 14);
    assert_eq!(count_name("SecurityBuilding"), 1);
    assert_eq!(count_name("Barracks"), 1);
    assert_eq!(count_name("AmmoBuilding"), 10);
    assert_eq!(count_name("PowerBuilding"), 2);
    assert_eq!(data.environment_state.terrain_discards[1].level, 14);
    assert!(
        data.environment_state
            .terrain_discards
            .iter()
            .enumerate()
            .all(|(index, discard)| index == 1 || discard.level == 15)
    );
}

/// Counts static model records matching one kind and model name.
fn count_model_kind(
    records: &[igix_mission::StaticModelRecord],
    kind: StaticModelKind,
    model: &str,
) -> usize {
    records
        .iter()
        .filter(|record| record.kind == kind && record.model == model)
        .count()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_extracts_additional_static_model_task_families() {
    let data = level3_data();
    let records = &data.model_state.static_models;

    assert_eq!(records.len(), 70);
    assert_eq!(
        count_model_kind(records, StaticModelKind::Generator, "201_01_1"),
        2
    );
    assert_eq!(
        count_model_kind(records, StaticModelKind::AlarmControl, "waypoint"),
        2
    );
    assert_eq!(
        count_model_kind(records, StaticModelKind::Elevator, "200_01_1"),
        2
    );
    assert_eq!(
        count_model_kind(records, StaticModelKind::RotatingObject, "436_02_1"),
        1
    );
    assert_eq!(count_kind(records, StaticModelKind::HumanSoldier), 56);
    assert_eq!(count_kind(records, StaticModelKind::Car), 1);
    assert_eq!(count_kind(records, StaticModelKind::Heli), 3);
    assert_eq!(count_kind(records, StaticModelKind::Plane), 3);
    assert!(
        records
            .iter()
            .filter(|record| record.kind == StaticModelKind::HumanSoldier)
            .all(|record| record.rig.is_some())
    );
    assert_eq!(data.model_state.trains.len(), 0);
}

fn count_kind(records: &[igix_mission::StaticModelRecord], kind: StaticModelKind) -> usize {
    records.iter().filter(|record| record.kind == kind).count()
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn global_magic_object_config_matches_attachment_catalog() {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let definitions = MagicObjectDefinition::load_config(&root).expect("magic object config");
    let count_type = |task_type: &str| {
        definitions
            .iter()
            .filter(|definition: &&MagicObjectDefinition| definition.task_type == task_type)
            .count()
    };

    assert_eq!(definitions.len(), 374);
    assert_eq!(count_type("TASKTYPE_LADDER"), 12);
    assert_eq!(count_type("TASKTYPE_GLASS"), 64);
    assert_eq!(count_type("TASKTYPE_MAGICOBJ"), 211);
    assert_eq!(count_type("TASKTYPE_DEATHZONE"), 6);
    assert!(
        definitions
            .iter()
            .all(|definition| !definition.part_name.is_empty()
                && definition.model_name == definition.part_name)
    );
    assert!(definitions.iter().any(|definition| {
        definition.part_name == "400_17_1" && definition.task_type == "TASKTYPE_LADDER"
    }));
    assert_typed_magic_behaviors(&definitions);
}

/// Asserts corpus definitions decode task-specific typed parameter families.
fn assert_typed_magic_behaviors(definitions: &[MagicObjectDefinition]) {
    assert!(definitions.iter().any(|definition| {
        definition.part_name == "300_01_1"
            && definition.task_type == "TASKTYPE_EXPLODEMAGICOBJ"
            && matches!(
                &definition.behavior,
                igix_mission::MagicObjectParameters::ExplodeMagicObj {
                    destroyed_model,
                    sound_name,
                    ..
                } if !destroyed_model.is_empty() && !sound_name.is_empty()
            )
    }));
    assert!(definitions.iter().any(|definition| matches!(
        &definition.behavior,
        igix_mission::MagicObjectParameters::AiStationaryGun {
            child_model,
            yaw_limit_degrees,
            ..
        } if !child_model.is_empty() && *yaw_limit_degrees > 0.0
    )));
    assert!(definitions.iter().any(|definition| matches!(
        &definition.behavior,
        igix_mission::MagicObjectParameters::RadarDish {
            sound_name,
            rate_degrees_per_second,
            acceleration_degrees_per_second_squared,
        } if !sound_name.is_empty()
            && *rate_degrees_per_second > 0.0
            && *acceleration_degrees_per_second_squared >= 0.0
    )));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_extracts_terrain_sky_and_lighting_counts() {
    let data = level1_data();

    assert_eq!(data.world_state.terrain.tile_maps.len(), 8);
    assert_eq!(data.world_state.terrain.materials.len(), 6);
    assert!(
        data.world_state
            .terrain
            .tile_maps
            .iter()
            .all(|tile_map| tile_map.tiles.len() == 64)
    );
    assert!(
        data.world_state
            .terrain
            .materials
            .iter()
            .all(|material| material.levels.len() == 32)
    );
    assert_eq!(data.world_state.flat_skies.len(), 1);
    assert_eq!(data.environment_state.flat_sky_layers.len(), 2);
    assert!(data.environment_state.flat_sky_layers.iter().all(
        |layer| layer.texture_file_name == "missions/location0/common/textures/sky_layer1.tex"
    ));
    assert_eq!(data.environment_state.texture_modifiers.len(), 9);
    assert_eq!(data.environment_state.height_maps.len(), 3);
    assert_eq!(data.environment_state.terrain_light_maps.len(), 268);
    assert_eq!(data.environment_state.global_lights.len(), 1);
    assert_eq!(data.environment_state.dir_lights.len(), 1);
    assert_eq!(data.static_state.global_light_keyframes.len(), 2);
    assert_eq!(data.static_state.dir_light_keyframes.len(), 2);
    assert_eq!(data.static_state.lightmap_infos.len(), 22);
    assert_eq!(
        data.environment_state
            .mipmap_control
            .as_ref()
            .expect("mipmap control")
            .standard_lod_bias,
        -0.4
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_raw_tasks_preserve_unknown_types_and_trailing_units() {
    let data = level1_data();
    let soldiers = data
        .world_state
        .raw_tasks
        .iter()
        .filter(|task| task.type_name == "HumanSoldier")
        .count();

    assert_eq!(soldiers, 29);

    let player = data
        .world_state
        .raw_tasks
        .iter()
        .find(|task| task.type_name == "HumanPlayer")
        .expect("human player raw task");

    assert_eq!(player.arguments.len(), 15);
    assert!(
        player.arguments[9..]
            .iter()
            .all(|value| *value == Value::Unit)
    );
    assert_eq!(player.arguments[3], Value::Float { value: 24578514.0 });
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn corpus_task_types_resolve_or_are_reported() {
    let data = level1_data();
    let mut observed = std::collections::BTreeSet::new();
    let mut unresolved = Vec::new();

    for task in &data.world_state.raw_tasks {
        observed.insert(task.type_name.clone());

        if igix_mission::TaskType::from_name(&task.type_name).is_none() {
            unresolved.push(format!("{} at {}:{}", task.type_name, task.script, task.pc));
        }
    }

    assert!(
        unresolved.is_empty(),
        "unresolved Task_New types: {}",
        unresolved.join(", ")
    );
    assert!(data.summary_state.unknown_task_types.is_empty());
    assert!(!observed.is_empty());
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn sound_def_sound_edit_declaration_is_editor_only_not_a_runtime_task() {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let path = MissionPath::parse("location0/level5").expect("mission path");
    let data = MissionData::builder()
        .root(&root)
        .mission(&path)
        .build()
        .expect("level5 extraction");
    let declaration = data
        .world_state
        .declarations
        .iter()
        .find(|declaration| declaration.type_name == "SoundDefSoundEdit")
        .expect("SoundDefSoundEdit declaration");
    let names: Vec<&str> = declaration
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();

    assert_eq!(names.len(), 11);
    assert!(names.contains(&"Falloff Begin"));
    assert!(names.contains(&"MinPlayLength"));
    assert!(
        data.world_state
            .raw_tasks
            .iter()
            .all(|task| task.type_name != "SoundDefSoundEdit"),
        "SoundDefSoundEdit must remain editor declaration metadata only"
    );
}
