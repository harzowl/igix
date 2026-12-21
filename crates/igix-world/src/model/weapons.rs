//! Enemy hand-weapon model loading and hand-bone selection.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::{GunRecord, MissionData, TaskTree};

use super::{ModelPlacement, ModelTables, MtpCatalog, PlacementKind, resolve_optional_model};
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

    if mission.model_state.guns.is_empty() {
        return Ok(());
    }

    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let guns: HashMap<usize, &GunRecord> = mission
        .model_state
        .guns
        .iter()
        .map(|gun| (gun.header.raw_task_index, gun))
        .collect();

    for record in &mission.model_state.static_models {
        add_enemy_weapon_for_record(tables, record, &tree, &guns, definitions, catalog, store)?;
    }

    Ok(())
}

/// Adds one soldier's primary carried weapon when its art and animation resolve.
fn add_enemy_weapon_for_record(
    tables: &mut ModelTables,
    record: &igix_mission::StaticModelRecord,
    tree: &TaskTree,
    guns: &HashMap<usize, &GunRecord>,
    definitions: &igix_gameplay::definitions::GameplayDefinitions,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<(), WorldError> {
    let Some(rig) = record.rig else {
        return Ok(());
    };
    let Some(gun) = tree.find_primary_gun(record.header.raw_task_index, guns) else {
        return Ok(());
    };
    let Some(weapon) = definitions.weapons.iter().find(|weapon| {
        weapon
            .identity
            .script_constant
            .eq_ignore_ascii_case(&gun.weapon_id)
    }) else {
        return Ok(());
    };

    tables
        .load
        .character_stand_clips
        .entry(record.header.raw_task_index)
        .or_insert(weapon.animations.core.stand);

    append_weapon_placement(
        tables,
        record.header.raw_task_index,
        rig,
        weapon.presentation.gun_model.trim(),
        weapon.animations.core.stand,
        catalog,
        store,
    )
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
    let Some(bone) = set.pose_bone_transform(clip_id, 0.0, bone_index) else {
        return Ok(());
    };
    let Some(mesh_index) = resolve_optional_model(tables, model_name, catalog, store)? else {
        return Ok(());
    };
    let placement = build_enemy_weapon_placement(
        &parent,
        &tables.load.models[mesh_index],
        mesh_index,
        model_name,
        bone,
    );

    tables.load.placements.push(placement);

    Ok(())
}

/// Builds one carried weapon placement from its parent pose and resolved mesh.
fn build_enemy_weapon_placement(
    parent: &ModelPlacement,
    mesh: &super::ModelMesh,
    mesh_index: usize,
    model_name: &str,
    bone: super::BonePoseTransform,
) -> ModelPlacement {
    let local_bounds = mesh.local_bounds();
    let local_radius = mesh.bounding_radius;
    let transform = parent.transform.compose(bone.position, bone.rotation);
    let render_bounds = transform.transform_bounds(&local_bounds);
    let lighting = crate::model::UnbakedPlacementLighting::empty();

    ModelPlacement {
        kind: PlacementKind::EnemyWeapon,
        model_name: model_name.to_owned(),
        mesh_index,
        raw_task_index: parent.raw_task_index,
        model_instance_index: parent.model_instance_index,
        local_radius,
        lightmap: lighting.lightmap,
        baked_vertex_colours: lighting.baked_vertex_colours,
        attachment_path: vec![WEAPON_ATTACHMENT_MARKER],
        transform,
        source_position: parent.source_position,
        render_bounds,
    }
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
