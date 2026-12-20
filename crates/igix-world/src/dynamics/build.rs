//! Builds dynamic placement descriptors from extracted mission records.

use std::collections::HashMap;
use std::sync::Arc;

use igix_core::EnginePosition;
use igix_mission::{MissionData, StaticModelRecord};

use crate::model::{ModelLoad, ModelPlacement};

use super::motion::{append_static_motion, append_trains};
use super::patrol::PatrolLookup;
use super::{CharacterBehavior, DynamicPlacement, PlacementBehavior, SceneDynamics};

/// Builds all runtime dynamics for one assembled world.
pub(crate) fn build_dynamics(
    mission: &MissionData,
    models: &ModelLoad,
    placements: &[ModelPlacement],
    origin_engine: EnginePosition,
) -> SceneDynamics {
    let patrols = PatrolLookup::new(mission, origin_engine);
    let skeleton_indices = skeleton_indices(models);
    let skins = models
        .skins
        .iter()
        .map(|skin| skin.as_ref().map(|skin| Arc::new(skin.clone())))
        .collect();
    let mut dynamic = Vec::new();

    append_static_models(
        &mut dynamic,
        mission,
        models,
        placements,
        &patrols,
        &skeleton_indices,
    );

    let trains = append_trains(&mut dynamic, models, placements);

    dynamic.sort_by_key(|placement| placement.placement_index);

    SceneDynamics {
        animation_sets: models.animation_sets.clone(),
        skins,
        placements: dynamic,
        trains,
    }
}

/// Appends character, vehicle, rotating-object and turret placements.
fn append_static_models(
    dynamic: &mut Vec<DynamicPlacement>,
    mission: &MissionData,
    models: &ModelLoad,
    placements: &[ModelPlacement],
    patrols: &PatrolLookup<'_>,
    skeleton_indices: &HashMap<i32, usize>,
) {
    for record in &mission.static_models {
        let Some(placement_index) = find_placement(placements, record) else {
            continue;
        };
        let initial = placements[placement_index].transform;

        if record.rig.is_some() {
            let placement = &placements[placement_index];

            append_character(
                dynamic,
                record,
                placement_index,
                placement,
                models,
                skeleton_indices,
                patrols.patrol_for(record.header.raw_task_index),
            );
            continue;
        }

        append_static_motion(
            dynamic,
            placement_index,
            initial,
            record.kind,
            &record.motion,
        );
    }
}

/// Appends one skinned character placement when its skeleton set resolves.
fn append_character(
    dynamic: &mut Vec<DynamicPlacement>,
    record: &StaticModelRecord,
    placement_index: usize,
    placement: &ModelPlacement,
    models: &ModelLoad,
    skeleton_indices: &HashMap<i32, usize>,
    patrol: Option<super::PatrolBehavior>,
) {
    let Some(rig) = record.rig else {
        return;
    };
    let Some(&skeleton_index) = skeleton_indices.get(&rig.skeleton_id) else {
        return;
    };
    let Some(set) = models.animation_sets.get(skeleton_index) else {
        return;
    };
    let clip_id = set.resolved_clip_id(rig.stand_animation).unwrap_or(0);
    let look_aim = patrol.is_none();

    dynamic.push(DynamicPlacement {
        placement_index,
        initial: placement.transform,
        behavior: PlacementBehavior::Character {
            behavior: CharacterBehavior {
                mesh_index: placement.mesh_index,
                skeleton_index,
                clip_id,
                phase: (record.header.raw_task_index as f32 * 0.173) % 12.0,
                patrol,
                look_aim,
            },
        },
    });
}

/// Maps skeleton identifiers to their sorted animation-set indices.
fn skeleton_indices(models: &ModelLoad) -> HashMap<i32, usize> {
    models
        .animation_sets
        .iter()
        .enumerate()
        .map(|(index, set)| (set.skeleton_id, index))
        .collect()
}

/// Resolves one motion-bearing static model placement by task and model stem.
fn find_placement(placements: &[ModelPlacement], record: &StaticModelRecord) -> Option<usize> {
    let expected_kind = crate::static_objects::static_model_kind(record.kind);

    placements.iter().position(|placement| {
        placement.raw_task_index == record.header.raw_task_index
            && placement.kind == expected_kind
            && placement.model_name.eq_ignore_ascii_case(&record.model)
            && placement.attachment_path.is_empty()
    })
}
