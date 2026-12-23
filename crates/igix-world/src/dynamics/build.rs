//! Builds dynamic placement descriptors from extracted mission records.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use igix_core::EnginePosition;
use igix_mission::{MissionData, StaticModelRecord, TaskTree, TaskType};

use crate::geometry::SceneTransform;
use crate::model::{AttachmentPlacementKey, ModelLoad, ModelPlacement, PlacementKind, weapon_bone};

use super::attachment::RelativeChildTransform;
use super::motion::append_static_motion;
use super::patrol::{PatrolLookup, PatrolSpeeds};
use super::{
    AiGunConfig, CharacterBehavior, CharacterRuntimeParent, CharacterRuntimeParents,
    DynamicPlacement, PlacementBehavior, RadarDishConfig, SceneDynamics, TrainBinding,
    VehicleCockpitConfig, VehicleDoorConfig, VehicleGearConfig, VehicleHatchConfig,
    VehicleRudderConfig,
};

mod entry;

/// Returns raw task indices nested under any `ConditionalContainer`.
pub(super) fn conditional_container_descendants(mission: &MissionData) -> HashSet<usize> {
    let tree = TaskTree::build(&mission.world_state.raw_tasks);

    (0..mission.world_state.raw_tasks.len())
        .filter(|&raw_task_index| {
            tree.ancestors(raw_task_index).into_iter().any(|parent| {
                mission
                    .world_state
                    .raw_tasks
                    .get(parent)
                    .is_some_and(|task| {
                        TaskType::from_name(&task.type_name) == Some(TaskType::ConditionalContainer)
                    })
            })
        })
        .collect()
}

/// Collects every placement index already represented in the dynamic list.
fn dynamic_indices(dynamic: &[DynamicPlacement]) -> HashSet<usize> {
    dynamic
        .iter()
        .map(|placement| placement.placement_index)
        .collect()
}

/// Appends scripted and conditional-container-controlled placements as separate entities.
fn append_scripted_objects(
    dynamic: &mut Vec<DynamicPlacement>,
    placements: &[ModelPlacement],
    container_controlled: &HashSet<usize>,
    presentation_tasks: &HashSet<usize>,
) {
    let mut existing = dynamic_indices(dynamic);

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

/// Appends radar dish attachments and attachments owned by dynamic roots.
fn append_dynamic_attachments(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) {
    append_ai_guns(dynamic, models, placements);
    append_radar_dishes(dynamic, models, placements);

    let roots: Vec<(usize, SceneTransform)> = dynamic
        .iter()
        .filter(|placement| {
            !matches!(
                placement.behavior,
                PlacementBehavior::Attachment { .. }
                    | PlacementBehavior::AiGun { .. }
                    | PlacementBehavior::RadarDish { .. }
                    | PlacementBehavior::CharacterWeapon { .. }
            )
        })
        .map(|placement| (placement.placement_index, placement.initial))
        .collect();
    let mut claimed = dynamic_indices(dynamic);

    for (root_index, root_initial) in roots {
        append_root_attachments(
            dynamic,
            models,
            placements,
            root_index,
            root_initial,
            &mut claimed,
        );
    }
}

/// Appends every loaded AI stationary gun attachment as its own dynamic placement.
fn append_ai_guns(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) {
    append_magic_attachments(
        dynamic,
        models,
        placements,
        AiGunConfig::from_magic,
        |behavior| PlacementBehavior::AiGun { behavior },
    );
}

/// Appends every loaded radar dish attachment as its own dynamic placement.
fn append_radar_dishes(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) {
    append_magic_attachments(
        dynamic,
        models,
        placements,
        RadarDishConfig::from_magic,
        |behavior| PlacementBehavior::RadarDish { behavior },
    );
}

/// Appends attachments whose magic behavior resolves to one dynamic placement.
fn append_magic_attachments<B>(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
    resolve: impl Fn(&igix_mission::MagicObjectParameters) -> Option<B>,
    build: impl Fn(B) -> PlacementBehavior,
) {
    let mut existing = dynamic_indices(dynamic);

    for (placement_index, placement) in placements.iter().enumerate() {
        if placement.attachment_path.is_empty() || existing.contains(&placement_index) {
            continue;
        }

        let Some(behavior) = attachment_behavior(models, placement).and_then(&resolve) else {
            continue;
        };

        existing.insert(placement_index);
        dynamic.push(DynamicPlacement {
            placement_index,
            raw_task_index: placement.raw_task_index,
            kind: placement.kind,
            initial: placement.transform,
            behavior: build(behavior),
        });
    }
}

/// Appends authored static props nested under a runtime vehicle or train parent.
fn append_runtime_parent_props(
    dynamic: &mut Vec<DynamicPlacement>,
    mission: &MissionData,
    placements: &[ModelPlacement],
) {
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let existing = dynamic_indices(dynamic);

    for (placement_index, placement) in placements.iter().enumerate() {
        if existing.contains(&placement_index) || !placement.attachment_path.is_empty() {
            continue;
        }

        if matches!(
            placement.kind,
            PlacementKind::Car | PlacementKind::Heli | PlacementKind::Plane | PlacementKind::Train
        ) {
            continue;
        }

        let Some(parent_index) = tree
            .ancestors(placement.raw_task_index)
            .into_iter()
            .find_map(|ancestor| vehicle_placement_index(placements, ancestor))
        else {
            continue;
        };
        let parent_initial = placements[parent_index].transform;
        let local = RelativeChildTransform::from_parent_child(parent_initial, placement.transform);

        dynamic.push(attachment_placement(
            placement_index,
            parent_index,
            placement,
            local,
            None,
            None,
            None,
            None,
            None,
        ));
    }
}

/// Appends all attachments owned by one dynamic root placement.
fn append_root_attachments(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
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

        let local = RelativeChildTransform::from_parent_child(root_initial, attachment.transform);
        let behavior = attachment_behavior(models, attachment);
        let door = behavior.and_then(VehicleDoorConfig::from_magic);
        let rudder = behavior.and_then(VehicleRudderConfig::from_magic);
        let gear = behavior.and_then(VehicleGearConfig::from_magic);
        let cockpit = behavior.and_then(VehicleCockpitConfig::from_magic);
        let hatch = behavior.and_then(VehicleHatchConfig::from_magic);

        claimed.insert(attachment_index);
        dynamic.push(attachment_placement(
            attachment_index,
            root_index,
            attachment,
            local,
            door,
            rudder,
            gear,
            cockpit,
            hatch,
        ));
    }
}

/// Resolves one attachment's preserved magic-object behavior.
fn attachment_behavior<'a>(
    models: &'a ModelLoad,
    attachment: &ModelPlacement,
) -> Option<&'a igix_mission::MagicObjectParameters> {
    let key = AttachmentPlacementKey::new(
        attachment.raw_task_index,
        attachment.model_instance_index,
        attachment.attachment_path.clone(),
    );

    models.attachment_behaviors.get(&key)
}

/// Builds one dynamic attachment placement beneath its owning root.
fn attachment_placement(
    placement_index: usize,
    parent_index: usize,
    attachment: &ModelPlacement,
    local: RelativeChildTransform,
    door: Option<VehicleDoorConfig>,
    rudder: Option<VehicleRudderConfig>,
    gear: Option<VehicleGearConfig>,
    cockpit: Option<VehicleCockpitConfig>,
    hatch: Option<VehicleHatchConfig>,
) -> DynamicPlacement {
    DynamicPlacement {
        placement_index,
        raw_task_index: attachment.raw_task_index,
        kind: attachment.kind,
        initial: attachment.transform,
        behavior: PlacementBehavior::Attachment {
            parent_index,
            local_translation: local.translation,
            local_rotation: local.rotation,
            door,
            rudder,
            gear,
            cockpit,
            hatch,
        },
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
        let Some(skin) = placements
            .get(parent_index)
            .and_then(|parent| models.skins.get(parent.mesh_index))
            .and_then(Option::as_ref)
        else {
            continue;
        };
        let Some(bone_index) = weapon_bone(set, skin) else {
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

impl CharacterRuntimeParents {
    /// Resolves the runtime vehicle or train carrying each character placement.
    pub(super) fn collect(mission: &MissionData, placements: &[ModelPlacement]) -> Self {
        let tree = TaskTree::build(&mission.world_state.raw_tasks);
        let human_ai: HashMap<usize, &igix_mission::HumanAiRecord> = mission
            .model_state
            .human_ai
            .iter()
            .map(|record| (record.header.raw_task_index, record))
            .collect();
        let mut parents = CharacterRuntimeParents::default();

        for record in &mission.model_state.static_models {
            if record.rig.is_none() {
                continue;
            }

            let raw = record.header.raw_task_index;
            let carrier = tree
                .ancestors(raw)
                .into_iter()
                .find_map(|ancestor| vehicle_placement_index(placements, ancestor))
                .map(|placement_index| {
                    let lags_parent_tick = placements
                        .get(placement_index)
                        .is_some_and(|placement| placement.kind == PlacementKind::Train);

                    CharacterRuntimeParent {
                        placement_index,
                        lags_parent_tick,
                    }
                })
                .or_else(|| ai_graph_carrier(mission, placements, &tree, &human_ai, raw));

            if let Some(parent) = carrier {
                parents.insert(raw, parent);
            }
        }

        parents
    }
}

/// Resolves one character carrier through its paired AI graph ancestry.
fn ai_graph_carrier(
    mission: &MissionData,
    placements: &[ModelPlacement],
    tree: &TaskTree,
    human_ai: &HashMap<usize, &igix_mission::HumanAiRecord>,
    raw: usize,
) -> Option<CharacterRuntimeParent> {
    let ai_raw = tree.find_descendant_type(&mission.world_state.raw_tasks, raw, "HumanAI")?;
    let graph_id = human_ai.get(&ai_raw)?.graph_id;
    let graph_raw = mission.world_state.raw_tasks.iter().position(|task| {
        TaskType::from_name(&task.type_name) == Some(TaskType::AiGraph) && task.task_id == graph_id
    })?;
    let placement_index = tree
        .ancestors(graph_raw)
        .into_iter()
        .find_map(|ancestor| vehicle_placement_index(placements, ancestor))?;

    Some(CharacterRuntimeParent {
        placement_index,
        lags_parent_tick: false,
    })
}

/// Returns the placement index of one vehicle or train task raw index.
fn vehicle_placement_index(placements: &[ModelPlacement], raw_task_index: usize) -> Option<usize> {
    placements.iter().position(|placement| {
        placement.raw_task_index == raw_task_index
            && placement.attachment_path.is_empty()
            && matches!(
                placement.kind,
                PlacementKind::Car
                    | PlacementKind::Heli
                    | PlacementKind::Plane
                    | PlacementKind::Train
            )
    })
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
    let runtime_parents = CharacterRuntimeParents::collect(mission, placements);

    for record in &mission.model_state.static_models {
        let Some(placement_index) = find_placement(placements, record) else {
            continue;
        };
        let initial = placements[placement_index].transform;

        if record.rig.is_some() {
            let placement = &placements[placement_index];
            let runtime_parent = runtime_parents.get(record.header.raw_task_index);

            append_character(
                dynamic,
                record,
                models,
                skeleton_indices,
                CharacterPlacement {
                    placement_index,
                    placement,
                    patrol: patrols.patrol_for(record.header.raw_task_index),
                    runtime_parent: runtime_parent.map(|parent| parent.placement_index),
                    runtime_parent_lag: runtime_parent
                        .is_some_and(|parent| parent.lags_parent_tick),
                },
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

/// Placement and authored runtime context for one character build.
struct CharacterPlacement<'a> {
    /// Final dynamic placement index.
    placement_index: usize,

    /// Static model placement supplying transform and mesh.
    placement: &'a ModelPlacement,

    /// Optional authored patrol behavior.
    patrol: Option<super::PatrolBehavior>,

    /// Optional runtime vehicle or train placement carrying the character.
    runtime_parent: Option<usize>,

    /// Whether the carried character trails its runtime parent by one fixed tick.
    runtime_parent_lag: bool,
}

/// Appends one skinned character placement when its skeleton set resolves.
fn append_character(
    dynamic: &mut Vec<DynamicPlacement>,
    record: &StaticModelRecord,
    models: &ModelLoad,
    skeleton_indices: &HashMap<i32, usize>,
    context: CharacterPlacement<'_>,
) {
    let CharacterPlacement {
        placement_index,
        placement,
        patrol,
        runtime_parent,
        runtime_parent_lag,
    } = context;
    let Some(rig) = record.rig else {
        return;
    };
    let Some(&skeleton_index) = skeleton_indices.get(&rig.skeleton_id) else {
        return;
    };
    let Some(set) = models.animation_sets.get(skeleton_index) else {
        return;
    };
    let clip_id = resolved_character_clip(record, models, set, rig.stand_animation);
    let lod_mesh_indices = character_lod_mesh_indices(models, placement);

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index: record.header.raw_task_index,
        kind: placement.kind,
        initial: placement.transform,
        behavior: PlacementBehavior::Character {
            behavior: CharacterBehavior {
                mesh_index: placement.mesh_index,
                lod_mesh_indices,
                skeleton_index,
                clip_id,
                phase: 0.0,
                patrol,
                runtime_parent,
                runtime_parent_lag,
            },
        },
    });
}

/// Resolves the higher skinned LOD mesh indices loaded for one character placement.
fn character_lod_mesh_indices(models: &ModelLoad, placement: &ModelPlacement) -> Vec<usize> {
    models
        .lod
        .entry(&placement.model_name)
        .map(|entry| {
            entry
                .levels
                .iter()
                .skip(1)
                .map(|level| level.mesh_index)
                .collect()
        })
        .unwrap_or_default()
}

/// Resolves one character stand clip from authored overrides and rig fallback.
fn resolved_character_clip(
    record: &StaticModelRecord,
    models: &ModelLoad,
    set: &crate::model::AnimationSet,
    stand_animation: i32,
) -> i32 {
    let requested_clip = models
        .character_stand_clips
        .get(&record.header.raw_task_index)
        .copied()
        .filter(|clip_id| *clip_id >= 0 && set.clip(*clip_id).is_some())
        .or_else(|| {
            (stand_animation >= 0 && set.clip(stand_animation).is_some()).then_some(stand_animation)
        })
        .unwrap_or(-1);

    set.resolved_clip_id(requested_clip).unwrap_or(0)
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
            dynamic.push(train_placement(placement_index, placements));
        }

        bindings.push(TrainBinding {
            plan: plan.clone(),
            placement_indices: indices,
        });
    }

    bindings
}

/// Builds one dynamic train car placement from its final placement index.
fn train_placement(placement_index: usize, placements: &[ModelPlacement]) -> DynamicPlacement {
    let placement = &placements[placement_index];

    DynamicPlacement {
        placement_index,
        raw_task_index: placement.raw_task_index,
        kind: PlacementKind::Train,
        initial: placement.transform,
        behavior: PlacementBehavior::Train,
    }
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
