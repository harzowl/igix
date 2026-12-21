//! Builds dynamic placement descriptors from extracted mission records.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use igix_core::EnginePosition;
use igix_mission::{MissionData, StaticModelRecord, TaskTree, TaskType};

use crate::geometry::{SceneRotation, SceneTransform};
use crate::model::{ModelLoad, ModelPlacement, PlacementKind, weapon_hand_bone};

use super::motion::append_static_motion;
use super::patrol::{PatrolLookup, PatrolSpeeds};
use super::{CharacterBehavior, DynamicPlacement, PlacementBehavior, SceneDynamics, TrainBinding};

impl SceneDynamics {
    /// Builds all runtime dynamics for one assembled world.
    pub(crate) fn build(
        mission: &MissionData,
        models: &ModelLoad,
        placements: &[ModelPlacement],
        origin_engine: EnginePosition,
        definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
    ) -> Self {
        let patrol_speeds = definitions.map(|definitions| PatrolSpeeds {
            walk: definitions.locomotion.walk.forward.forward as f32,
            run: definitions.locomotion.run.forward.forward as f32,
        });
        let patrols = PatrolLookup::new(mission, origin_engine, patrol_speeds);
        let skeleton_indices = skeleton_indices(models);
        let skins = models
            .skins
            .iter()
            .map(|skin| skin.as_ref().map(|skin| Arc::new(skin.clone())))
            .collect();
        let mut dynamic = Vec::new();
        let container_controlled = conditional_container_descendants(mission);
        let presentation_tasks: HashSet<usize> = models
            .presentation_objects
            .iter()
            .map(|object| object.raw_task_index)
            .collect();

        append_static_models(
            &mut dynamic,
            mission,
            models,
            placements,
            &patrols,
            &skeleton_indices,
        );

        let trains = append_trains(&mut dynamic, models, placements);

        append_scripted_objects(
            &mut dynamic,
            placements,
            &container_controlled,
            &presentation_tasks,
        );

        append_dynamic_attachments(&mut dynamic, placements);
        append_character_weapons(&mut dynamic, models, placements);

        dynamic.sort_by_key(|placement| placement.placement_index);

        Self {
            animation_sets: models.animation_sets.clone(),
            skins,
            placements: dynamic,
            trains,
        }
    }
}

/// Returns raw task indices nested under any `ConditionalContainer`.
pub(super) fn conditional_container_descendants(mission: &MissionData) -> HashSet<usize> {
    let tree = TaskTree::build(&mission.raw_tasks);

    (0..mission.raw_tasks.len())
        .filter(|&raw_task_index| {
            tree.ancestors(raw_task_index).into_iter().any(|parent| {
                mission.raw_tasks.get(parent).is_some_and(|task| {
                    TaskType::from_name(&task.type_name) == Some(TaskType::ConditionalContainer)
                })
            })
        })
        .collect()
}

/// Appends scripted and conditional-container-controlled placements as separate entities.
fn append_scripted_objects(
    dynamic: &mut Vec<DynamicPlacement>,
    placements: &[ModelPlacement],
    container_controlled: &HashSet<usize>,
    presentation_tasks: &HashSet<usize>,
) {
    let mut existing: HashSet<usize> = dynamic
        .iter()
        .map(|placement| placement.placement_index)
        .collect();

    for (placement_index, placement) in placements.iter().enumerate() {
        let container_visible = container_controlled.contains(&placement.raw_task_index)
            && !presentation_tasks.contains(&placement.raw_task_index);
        let scripted = placement.attachment_path.is_empty()
            && (matches!(
                placement.kind,
                PlacementKind::Door
                    | PlacementKind::Elevator
                    | PlacementKind::AiStationaryGunHolder
            ) || container_visible);

        if !scripted || existing.contains(&placement_index) {
            continue;
        }

        existing.insert(placement_index);
        dynamic.push(DynamicPlacement {
            placement_index,
            raw_task_index: placement.raw_task_index,
            kind: placement.kind,
            initial: placement.transform,
            behavior: PlacementBehavior::Scripted,
        });
    }
}

/// Appends attachments owned by dynamic roots so parts follow parent motion.
fn append_dynamic_attachments(dynamic: &mut Vec<DynamicPlacement>, placements: &[ModelPlacement]) {
    let roots: Vec<(usize, SceneTransform)> = dynamic
        .iter()
        .map(|placement| (placement.placement_index, placement.initial))
        .collect();
    let mut claimed: HashSet<usize> = dynamic
        .iter()
        .map(|placement| placement.placement_index)
        .collect();

    for (root_index, root_initial) in roots {
        append_root_attachments(dynamic, placements, root_index, root_initial, &mut claimed);
    }
}

/// Appends all attachments owned by one dynamic root placement.
fn append_root_attachments(
    dynamic: &mut Vec<DynamicPlacement>,
    placements: &[ModelPlacement],
    root_index: usize,
    root_initial: SceneTransform,
    claimed: &mut HashSet<usize>,
) {
    let root = &placements[root_index];

    for (attachment_index, attachment) in placements.iter().enumerate() {
        if attachment.attachment_path.is_empty()
            || claimed.contains(&attachment_index)
            || attachment.kind == PlacementKind::EnemyWeapon
            || attachment.raw_task_index != root.raw_task_index
            || attachment.model_instance_index != root.model_instance_index
        {
            continue;
        }

        let local = relative_child_transform(root_initial, attachment.transform);

        claimed.insert(attachment_index);
        dynamic.push(DynamicPlacement {
            placement_index: attachment_index,
            raw_task_index: attachment.raw_task_index,
            kind: attachment.kind,
            initial: attachment.transform,
            behavior: PlacementBehavior::Attachment {
                parent_index: root_index,
                local_translation: local.translation,
                local_rotation: local.rotation,
            },
        });
    }
}

/// Appends hand-attached enemy weapons following their character animation bones.
fn append_character_weapons(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) {
    for (weapon_index, weapon) in placements.iter().enumerate() {
        if weapon.kind != PlacementKind::EnemyWeapon {
            continue;
        }

        let Some(parent_index) = find_weapon_parent(placements, weapon) else {
            continue;
        };
        let Some(character) = dynamic.iter().find(|placement| {
            placement.placement_index == parent_index
                && matches!(placement.behavior, PlacementBehavior::Character { .. })
        }) else {
            continue;
        };
        let PlacementBehavior::Character { behavior } = &character.behavior else {
            continue;
        };
        let Some(set) = models.animation_sets.get(behavior.skeleton_index) else {
            continue;
        };
        let Some(bone_index) = weapon_hand_bone(set) else {
            continue;
        };

        dynamic.push(DynamicPlacement {
            placement_index: weapon_index,
            raw_task_index: weapon.raw_task_index,
            kind: weapon.kind,
            initial: weapon.transform,
            behavior: PlacementBehavior::CharacterWeapon {
                parent_index,
                skeleton_index: behavior.skeleton_index,
                bone_index,
            },
        });
    }
}

/// Finds the character placement owning one carried enemy weapon.
fn find_weapon_parent(placements: &[ModelPlacement], weapon: &ModelPlacement) -> Option<usize> {
    placements.iter().position(|placement| {
        placement.raw_task_index == weapon.raw_task_index
            && placement.model_instance_index == weapon.model_instance_index
            && placement.attachment_path.is_empty()
            && placement.kind.is_character()
    })
}

/// Child translation and rotation expressed in one parent's local space.
struct RelativeChildTransform {
    /// Child translation relative to the parent in parent-local axes.
    translation: igix_core::RenderPosition,

    /// Child rotation relative to the parent orientation.
    rotation: SceneRotation,
}

/// Expresses one world child transform in one parent's local space.
fn relative_child_transform(
    parent: SceneTransform,
    child: SceneTransform,
) -> RelativeChildTransform {
    let rotation = parent.rotation;
    let inverse = SceneRotation {
        x: -rotation.x,
        y: -rotation.y,
        z: -rotation.z,
        w: rotation.w,
    };
    let delta = igix_core::RenderPosition {
        x: child.translation.x - parent.translation.x,
        y: child.translation.y - parent.translation.y,
        z: child.translation.z - parent.translation.z,
    };

    RelativeChildTransform {
        translation: inverse.rotate_position(delta),
        rotation: inverse.combined(child.rotation),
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
            record.header.raw_task_index,
            placements[placement_index].kind,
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
    let requested_clip = models
        .character_stand_clips
        .get(&record.header.raw_task_index)
        .copied()
        .filter(|clip_id| *clip_id >= 0 && set.clip(*clip_id).is_some())
        .or_else(|| {
            (rig.stand_animation >= 0 && set.clip(rig.stand_animation).is_some())
                .then_some(rig.stand_animation)
        })
        .unwrap_or(-1);
    let clip_id = set.resolved_clip_id(requested_clip).unwrap_or(0);
    let look_aim = patrol.is_none();

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index: record.header.raw_task_index,
        kind: placement.kind,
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
    let expected_kind = PlacementKind::from_task_placement(record.kind.placement());

    placements.iter().position(|placement| {
        placement.raw_task_index == record.header.raw_task_index
            && placement.kind == expected_kind
            && placement.model_name.eq_ignore_ascii_case(&record.model)
            && placement.attachment_path.is_empty()
    })
}

/// Binds train consist plans to final sorted car placement indices.
fn append_trains(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) -> Vec<TrainBinding> {
    let mut bindings = Vec::new();

    for plan in &models.train_plans {
        let Some(indices) = train_indices(plan.raw_task_indices(), placements) else {
            continue;
        };

        for &placement_index in &indices {
            dynamic.push(DynamicPlacement {
                placement_index,
                raw_task_index: placements[placement_index].raw_task_index,
                kind: PlacementKind::Train,
                initial: placements[placement_index].transform,
                behavior: PlacementBehavior::Train,
            });
        }

        bindings.push(TrainBinding {
            plan: plan.clone(),
            placement_indices: indices,
        });
    }

    bindings
}

/// Resolves every raw task index in one consist to a train placement index.
fn train_indices(raw_indices: &[usize], placements: &[ModelPlacement]) -> Option<Vec<usize>> {
    let mut indices = Vec::with_capacity(raw_indices.len());

    for &raw_task_index in raw_indices {
        let index = placements.iter().position(|placement| {
            placement.raw_task_index == raw_task_index && placement.kind == PlacementKind::Train
        })?;

        indices.push(index);
    }

    Some(indices)
}
