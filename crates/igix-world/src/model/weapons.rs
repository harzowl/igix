//! Enemy hand-weapon model loading and hand-bone selection.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::{GunRecord, MissionData, TaskTree, find_primary_gun};

use super::placement::placement_local_bounds;
use super::{
    ModelPlacement, ModelTables, MtpCatalog, PlacementKind, pose_bone_transform,
    resolve_optional_model,
};
use crate::error::WorldError;

/// Synthetic attachment path marker distinguishing carried weapons from `ATTA` parts.
pub(crate) const WEAPON_ATTACHMENT_MARKER: usize = usize::MAX;

/// Resolves the terminal right-side arm bone used to hold a weapon.
pub(crate) fn weapon_hand_bone(set: &super::AnimationSet) -> Option<usize> {
    let mut has_child = vec![false; set.parents.len()];

    for &parent in &set.parents {
        if parent >= 0
            && let Some(flag) = has_child.get_mut(parent as usize)
        {
            *flag = true;
        }
    }

    let mut positions = Vec::with_capacity(set.parents.len());
    let mut best: Option<(usize, f32)> = None;

    for (bone, &parent) in set.parents.iter().enumerate() {
        let local = set.rest_translations.get(bone).copied().unwrap_or_default();
        let base = if parent < 0 {
            super::RawVector::default()
        } else {
            positions.get(parent as usize).copied().unwrap_or_default()
        };
        let position = super::RawVector {
            x: base.x + local.x,
            y: base.y + local.y,
            z: base.z + local.z,
        };

        positions.push(position);

        if !has_child[bone]
            && position.x > 0.0
            && best.is_none_or(|(_, best_x)| position.x > best_x)
        {
            best = Some((bone, position.x));
        }
    }

    best.map(|(bone, _)| bone)
}

/// Loads weapon meshes named by authored `Gun` tasks and places them at enemy hands.
pub(crate) fn add_enemy_weapon_placements(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
) -> Result<(), WorldError> {
    let Some(definitions) = definitions else {
        return Ok(());
    };

    if mission.guns.is_empty() {
        return Ok(());
    }

    let tree = TaskTree::build(&mission.raw_tasks);
    let guns: HashMap<usize, &GunRecord> = mission
        .guns
        .iter()
        .map(|gun| (gun.header.raw_task_index, gun))
        .collect();

    for record in &mission.static_models {
        let Some(rig) = record.rig else {
            continue;
        };
        let Some(gun) = find_primary_gun(&tree, record.header.raw_task_index, &guns) else {
            continue;
        };
        let Some(weapon) = definitions
            .weapons
            .iter()
            .find(|weapon| weapon.script_constant.eq_ignore_ascii_case(&gun.weapon_id))
        else {
            continue;
        };

        tables
            .load
            .character_stand_clips
            .entry(record.header.raw_task_index)
            .or_insert(weapon.animations.stand);
        append_weapon_placement(
            tables,
            record.header.raw_task_index,
            rig,
            weapon.gun_model.trim(),
            weapon.animations.stand,
            catalog,
            store,
        )?;
    }

    Ok(())
}

/// Resolves and appends one authored soldier's primary carried weapon placement.
fn append_weapon_placement(
    tables: &mut ModelTables,
    raw_task_index: usize,
    rig: igix_mission::CharacterRig,
    model_name: &str,
    stand_animation: i32,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<(), WorldError> {
    if model_name.is_empty() || !catalog.has_model_mapping(model_name) {
        return Ok(());
    }

    let Some(parent) = parent_placement(&tables.load.placements, raw_task_index).cloned() else {
        return Ok(());
    };
    let Some(set) = tables.animation_sets.get(&rig.skeleton_id) else {
        return Ok(());
    };
    let clip_id = if stand_animation >= 0 && set.clip(stand_animation).is_some() {
        stand_animation
    } else {
        set.resolved_clip_id(rig.stand_animation).unwrap_or(0)
    };
    let Some(bone_index) = weapon_hand_bone(set) else {
        return Ok(());
    };
    let Some(bone) = pose_bone_transform(set, clip_id, 0.0, bone_index) else {
        return Ok(());
    };
    let Some(mesh_index) = resolve_optional_model(tables, model_name, catalog, store)? else {
        return Ok(());
    };
    let local_bounds = placement_local_bounds(&tables.load.models[mesh_index]);
    let local_radius = tables.load.models[mesh_index].bounding_radius;
    let transform = parent.transform.compose(bone.position, bone.rotation);
    let render_bounds = transform.transform_bounds(&local_bounds);
    let lighting = crate::model::unbaked_placement_lighting();

    tables.load.placements.push(ModelPlacement {
        kind: PlacementKind::EnemyWeapon,
        model_name: model_name.to_owned(),
        mesh_index,
        raw_task_index: parent.raw_task_index,
        model_instance_index: parent.model_instance_index,
        transform,
        source_position: parent.source_position,
        render_bounds,
        local_radius,
        lightmap: lighting.lightmap,
        baked_vertex_colours: lighting.baked_vertex_colours,
        attachment_path: vec![WEAPON_ATTACHMENT_MARKER],
    });

    Ok(())
}

/// Finds the matching character placement owning one soldier task.
fn parent_placement(
    placements: &[ModelPlacement],
    raw_task_index: usize,
) -> Option<&ModelPlacement> {
    placements.iter().find(|placement| {
        placement.raw_task_index == raw_task_index
            && placement.attachment_path.is_empty()
            && placement.kind.is_character()
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::weapon_hand_bone;
    use crate::model::{AnimationSet, RawVector};

    /// Builds a symmetric two-arm skeleton with a right arm extending along +X.
    fn arm_skeleton() -> AnimationSet {
        AnimationSet {
            skeleton_id: 1,
            parents: vec![-1, 0, 0, 2, 1, 4],
            rest_translations: vec![
                RawVector {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                RawVector {
                    x: -1.0,
                    y: 0.0,
                    z: 0.0,
                },
                RawVector {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
                RawVector {
                    x: 2.0,
                    y: 0.0,
                    z: 0.0,
                },
                RawVector {
                    x: -2.0,
                    y: 0.0,
                    z: 0.0,
                },
                RawVector {
                    x: 2.0,
                    y: 0.0,
                    z: 0.0,
                },
            ],
            clips: HashMap::new(),
        }
    }

    #[test]
    fn weapon_hand_bone_uses_positive_x_terminal_arm_bone() {
        assert_eq!(weapon_hand_bone(&arm_skeleton()), Some(3));
    }
}
