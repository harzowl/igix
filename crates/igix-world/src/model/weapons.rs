//! Enemy carried-weapon model loading and attachment-bone selection.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::{GunRecord, MagicObjectDefinition, MissionData, TaskTree};

use super::attachments::AttachmentRegistry;
use super::{ModelPlacement, ModelTables, MtpCatalog, PlacementKind, resolve_optional_model};
use crate::error::WorldError;

/// Synthetic attachment path marker distinguishing carried weapons from `ATTA` parts.
pub(crate) const WEAPON_ATTACHMENT_MARKER: usize = usize::MAX;

/// Resolves the terminal bone of the loaded model's unskinned auxiliary chain.
///
/// Humanoid skeletons carry an auxiliary prop branch that binds no skin
/// vertices; its terminal bone is the third-person weapon pose attached by
/// the retail render event. Require a unique match so ambiguous skeletons fail
/// closed rather than attaching to an arbitrary limb bone.
pub(crate) fn weapon_bone(set: &super::AnimationSet, skin: &super::ModelSkin) -> Option<usize> {
    let skinned = skin.skinned_bone_mask(set.parents.len());

    weapon_bone_from_skinned(set, &skinned)
}

/// Resolves the auxiliary weapon chain terminal from a per-bone skin mask.
fn weapon_bone_from_skinned(set: &super::AnimationSet, skinned: &[bool]) -> Option<usize> {
    let mut has_child = vec![false; set.parents.len()];

    for &parent in &set.parents {
        if parent >= 0
            && let Some(flag) = has_child.get_mut(parent as usize)
        {
            *flag = true;
        }
    }

    let mut candidates = (0..set.parents.len()).filter(|&bone| {
        if skinned.get(bone).copied().unwrap_or(true) || has_child[bone] {
            return false;
        }

        let parent = set.parents[bone];

        parent >= 0 && !skinned.get(parent as usize).copied().unwrap_or(true)
    });
    let bone = candidates.next()?;

    candidates.next().is_none().then_some(bone)
}

/// Loads weapon meshes named by authored `Gun` tasks and places them at enemy hands.
pub(crate) fn add_enemy_weapon_placements(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
    magic_objects: &[MagicObjectDefinition],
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
        add_enemy_weapon_for_record(
            tables,
            record,
            &tree,
            &guns,
            definitions,
            catalog,
            store,
            magic_objects,
        )?;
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
    magic_objects: &[MagicObjectDefinition],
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
        magic_objects,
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
    magic_objects: &[MagicObjectDefinition],
) -> Result<(), WorldError> {
    if model_name.is_empty() || !catalog.has_model_mapping(model_name) {
        return Ok(());
    }

    let Some(pose) = weapon_parent_pose(tables, raw_task_index, rig, stand_animation)? else {
        return Ok(());
    };
    let Some(mesh_index) =
        enemy_weapon_mesh_index(tables, model_name, catalog, store, magic_objects)?
    else {
        return Ok(());
    };
    let placement = build_enemy_weapon_placement(
        &pose.parent,
        &tables.load.models[mesh_index],
        mesh_index,
        model_name,
        pose.bone,
    );

    tables.load.placements.push(placement);

    Ok(())
}

/// Resolved parent placement and posed attachment bone for one carried weapon.
struct CarriedWeaponPose {
    /// Character placement owning the carried weapon.
    parent: ModelPlacement,

    /// Posed weapon attachment bone transform.
    bone: super::BonePoseTransform,
}

/// Resolves one carried weapon's parent placement and posed attachment bone.
fn weapon_parent_pose(
    tables: &ModelTables,
    raw_task_index: usize,
    rig: igix_mission::CharacterRig,
    stand_animation: i32,
) -> Result<Option<CarriedWeaponPose>, WorldError> {
    let Some(parent) = parent_placement(&tables.load.placements, raw_task_index).cloned() else {
        return Ok(None);
    };
    let Some(set) = tables.animation_sets.get(&rig.skeleton_id) else {
        return Ok(None);
    };
    let Some(skin) = tables
        .load
        .skins
        .get(parent.mesh_index)
        .and_then(Option::as_ref)
    else {
        return Ok(None);
    };
    let clip_id = resolved_weapon_clip(set, stand_animation, rig.stand_animation);
    let Some(bone) = weapon_pose_bone(set, skin, clip_id) else {
        return Ok(None);
    };

    Ok(Some(CarriedWeaponPose { parent, bone }))
}

/// Resolves one enemy weapon mesh, merging attachments into a private mesh clone.
fn enemy_weapon_mesh_index(
    tables: &mut ModelTables,
    model_name: &str,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    magic_objects: &[MagicObjectDefinition],
) -> Result<Option<usize>, WorldError> {
    let Some(base_index) = resolve_optional_model(tables, model_name, catalog, store)? else {
        return Ok(None);
    };
    let base_sections = tables.load.models[base_index].sections.len();
    let mut merged = tables.load.models[base_index].clone();
    let registry = AttachmentRegistry::new(magic_objects);

    let appended = merged.merge_attachments(&registry, &mut |child_name| {
        tables.load_attachment_child_mesh(child_name, catalog, store)
    })?;

    if !appended {
        return Ok(Some(base_index));
    }

    let index = tables.load.models.len();

    tables.load.section_count += merged.sections.len().saturating_sub(base_sections);
    merged.collision_parts.clear();
    tables.load.models.push(merged);
    tables.load.skins.push(None);

    Ok(Some(index))
}

/// Selects the authored stand clip or falls back to the skeleton's idle clip.
fn resolved_weapon_clip(
    set: &super::AnimationSet,
    stand_animation: i32,
    fallback_animation: i32,
) -> i32 {
    if stand_animation >= 0 && set.clip(stand_animation).is_some() {
        stand_animation
    } else {
        set.resolved_clip_id(fallback_animation).unwrap_or(0)
    }
}

/// Evaluates the derived carried-weapon bone for one clip at time zero.
fn weapon_pose_bone(
    set: &super::AnimationSet,
    skin: &super::ModelSkin,
    clip_id: i32,
) -> Option<super::BonePoseTransform> {
    let bone_index = weapon_bone(set, skin)?;

    set.pose_bone_transform(clip_id, 0.0, bone_index)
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
    use super::weapon_bone_from_skinned;
    use crate::model::{AnimationSet, RawVector};

    /// Builds a humanoid skeleton with one unskinned auxiliary chain 20-21-22.
    fn humanoid_skeleton() -> AnimationSet {
        let mut parents = vec![0; 33];

        parents[0] = -1;
        parents[1] = 0;
        parents[20] = 1;
        parents[21] = 20;
        parents[22] = 21;

        AnimationSet {
            skeleton_id: 0,
            parents,
            rest_translations: vec![RawVector::default(); 33],
            clips: std::collections::HashMap::new(),
        }
    }

    /// Marks every bone skinned except the auxiliary chain 20-21-22.
    fn humanoid_skin_mask() -> Vec<bool> {
        let mut skinned = vec![true; 33];

        skinned[20] = false;
        skinned[21] = false;
        skinned[22] = false;

        skinned
    }

    #[test]
    fn weapon_bone_uses_terminal_unskinned_auxiliary_chain() {
        let skeleton = humanoid_skeleton();
        let skinned = humanoid_skin_mask();

        assert_eq!(weapon_bone_from_skinned(&skeleton, &skinned), Some(22));
    }

    #[test]
    fn weapon_bone_rejects_ambiguous_unskinned_chains() {
        let mut skeleton = humanoid_skeleton();
        let mut skinned = humanoid_skin_mask();

        skeleton.parents[23] = 20;
        skinned[23] = false;

        assert_eq!(weapon_bone_from_skinned(&skeleton, &skinned), None);
    }
}
