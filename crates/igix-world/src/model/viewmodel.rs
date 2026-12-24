//! First-person hand and equipped weapon model loading.

use std::collections::{HashMap, HashSet};

use igix_assets::ResourceStore;
use igix_gameplay::definitions::{GameplayDefinitions, WeaponDefinition};
use igix_mission::{CharacterRig, MagicObjectDefinition};

use super::attachments::AttachmentRegistry;
use super::load::ModelTables;
use super::{ModelAttachment, ModelMesh, MtpCatalog};
use crate::error::WorldError;
use crate::texture::SceneTexture;
use crate::viewmodel::{
    ViewModelAnimationSource, ViewModelVariant, ViewModelWeaponPart, ViewModelWeaponPartRole,
    ViewModelWeaponPartSource,
};

/// Retail HumanView arm/hand model presented by the first-person task.
const HUMAN_VIEW_MODEL: &str = "005_01_1";

/// Retail skeleton set bound by the HumanView presentation task.
const HUMAN_VIEW_SKELETON_ID: i32 = 5;

/// Recovered primary weapon attachment bone in the HumanView bone array.
const HUMAN_VIEW_WEAPON_BONE: usize = 3;

/// Loads first-person hand and equipped weapon variants for cycle weapons.
///
/// Each variant poses the HumanView arm/hand model with that weapon's stand
/// clip and attaches its `gun_model` rigidly at HumanView bone 3, matching the
/// recovered HumanView render and attach callbacks. Shared model textures are
/// deduplicated in the world texture table.
pub(crate) fn load_view_model(
    store: &ResourceStore,
    catalog: &MtpCatalog,
    world_textures: &mut Vec<SceneTexture>,
    definitions: Option<&GameplayDefinitions>,
    magic_objects: &[MagicObjectDefinition],
) -> Result<crate::ViewModelScene, WorldError> {
    let Some(definitions) = definitions else {
        return Ok(crate::ViewModelScene::default());
    };
    let variants = load_cycle_variants(definitions, store, catalog, world_textures, magic_objects)?;

    Ok(crate::ViewModelScene { variants })
}

/// Loads one deduplicated first-person variant per cycle weapon.
fn load_cycle_variants(
    definitions: &GameplayDefinitions,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    world_textures: &mut Vec<SceneTexture>,
    magic_objects: &[MagicObjectDefinition],
) -> Result<Vec<ViewModelVariant>, WorldError> {
    let mut textures_by_name = world_texture_indices(world_textures);
    let mut seen = HashSet::new();
    let mut variants = Vec::new();

    for weapon_id in &definitions.player.weapon_cycle {
        if !seen.insert(*weapon_id) {
            continue;
        }

        let Some(weapon) = definitions
            .weapons
            .iter()
            .find(|weapon| weapon.identity.weapon_id == *weapon_id)
        else {
            continue;
        };

        if let Some(variant) = build_view_model_variant(
            *weapon_id,
            weapon,
            store,
            catalog,
            world_textures,
            &mut textures_by_name,
            magic_objects,
        )? {
            variants.push(variant);
        }
    }

    Ok(variants)
}

/// Builds one deduplicated first-person variant for a cycle weapon definition.
fn build_view_model_variant(
    weapon_id: i32,
    weapon: &WeaponDefinition,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    world_textures: &mut Vec<SceneTexture>,
    textures_by_name: &mut HashMap<String, usize>,
    magic_objects: &[MagicObjectDefinition],
) -> Result<Option<ViewModelVariant>, WorldError> {
    let Some(meshes) = view_model_meshes(store, catalog, weapon, magic_objects)? else {
        return Ok(None);
    };
    let ViewModelMeshes {
        mut hand,
        mut weapon,
        mut weapon_parts,
        textures,
        animation,
    } = meshes;

    remap_view_model_textures(
        &mut hand,
        &mut weapon,
        &mut weapon_parts,
        &textures,
        world_textures,
        textures_by_name,
    );

    Ok(Some(
        ViewModelMeshes {
            hand,
            weapon,
            weapon_parts,
            textures,
            animation,
        }
        .into_variant(weapon_id),
    ))
}

/// Maps existing world texture names to their indices for deduplication.
fn world_texture_indices(textures: &[SceneTexture]) -> HashMap<String, usize> {
    let mut indices = HashMap::with_capacity(textures.len());

    for (index, texture) in textures.iter().enumerate() {
        indices
            .entry(texture.name.to_ascii_uppercase())
            .or_insert(index);
    }

    indices
}

/// Posed first-person hand, weapon body, dynamic parts and their decoded textures.
struct ViewModelMeshes {
    /// Posed arm and hand mesh in model-local engine space.
    hand: ModelMesh,

    /// Weapon body mesh attached to the hand bone with static attachments merged.
    weapon: ModelMesh,

    /// Dynamic weapon attachments posed at their stand-clip skeleton bones.
    weapon_parts: Vec<ViewModelWeaponPart>,

    /// Textures referenced by any view-model mesh before global remapping.
    textures: Vec<SceneTexture>,

    /// Retained runtime animation source for this weapon variant.
    animation: Option<ViewModelAnimationSource>,
}

/// Resolved HumanView hand, weapon source and attachment bone before posing.
struct ViewModelSourceMeshes {
    /// Index of the HumanView hand mesh and skin.
    hand_index: usize,

    /// Posed arm and hand mesh.
    hand: ModelMesh,

    /// Rigid weapon body mesh with static attachments before bone attachment.
    weapon_base: ModelMesh,

    /// HumanView weapon attachment bone transform at the stand clip start.
    bone: super::BonePoseTransform,
}

impl ViewModelMeshes {
    /// Converts loaded meshes and optional animation source into a public variant.
    fn into_variant(self, weapon_id: i32) -> ViewModelVariant {
        match self.animation {
            Some(source) => ViewModelVariant::with_animation(
                weapon_id,
                self.hand,
                self.weapon,
                self.weapon_parts,
                source,
            ),
            None => {
                let mut variant = ViewModelVariant::new(weapon_id, self.hand, self.weapon).build();

                variant.parts = self.weapon_parts;

                variant
            }
        }
    }
}

/// Resolved loadable gun model and stand clip for one weapon definition.
struct ViewModelWeaponSource<'a> {
    /// Authored gun model stem.
    model_name: &'a str,

    /// Authored stand animation clip id.
    clip_id: i32,
}

/// Resolves one weapon definition's loadable gun model and stand clip.
fn view_model_weapon_source<'a>(
    weapon: &'a WeaponDefinition,
    catalog: &MtpCatalog,
) -> Option<ViewModelWeaponSource<'a>> {
    let model_name = weapon.presentation.gun_model.as_str();
    let clip_id = weapon.animations.core.stand;
    let supported = !model_name.is_empty()
        && clip_id >= 0
        && catalog.has_model_mapping(HUMAN_VIEW_MODEL)
        && catalog.has_model_mapping(model_name);

    supported.then_some(ViewModelWeaponSource {
        model_name,
        clip_id,
    })
}

/// Resolves posed hand and bone-attached weapon meshes plus their textures.
fn view_model_meshes(
    store: &ResourceStore,
    catalog: &MtpCatalog,
    weapon: &WeaponDefinition,
    magic_objects: &[MagicObjectDefinition],
) -> Result<Option<ViewModelMeshes>, WorldError> {
    let Some(source) = view_model_weapon_source(weapon, catalog) else {
        return Ok(None);
    };
    let clip_id = source.clip_id;
    let mut tables = human_view_tables(clip_id);
    let Some(mut sources) =
        resolve_view_model_sources(&mut tables, source.model_name, clip_id, catalog, store)?
    else {
        return Ok(None);
    };
    let weapon_sources = prepare_weapon_attachments(
        &mut sources.weapon_base,
        &mut tables,
        magic_objects,
        catalog,
        store,
    )?;
    let Some(weapon_parts) = pose_stand_weapon_parts(&tables, &weapon_sources, clip_id) else {
        return Ok(None);
    };
    let mut weapon_mesh = sources.weapon_base.clone();
    let animation = view_model_animation(
        &tables,
        sources.hand_index,
        sources.weapon_base,
        weapon_sources,
        clip_id,
    );
    weapon_mesh.attach_to_bone(sources.bone);

    Ok(Some(ViewModelMeshes {
        hand: sources.hand,
        weapon: weapon_mesh,
        weapon_parts,
        textures: tables.load.textures,
        animation,
    }))
}

/// One dynamic weapon attachment specification before its child mesh is loaded.
struct DynamicWeaponAttachmentSpec {
    /// Recovered attachment bone family.
    role: ViewModelWeaponPartRole,

    /// Child model stem to load for this attachment.
    model_name: String,
}

/// Splits static and dynamic weapon attachments and loads their meshes.
fn prepare_weapon_attachments(
    weapon_base: &mut ModelMesh,
    tables: &mut ModelTables,
    magic_objects: &[MagicObjectDefinition],
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<Vec<ViewModelWeaponPartSource>, WorldError> {
    let registry = AttachmentRegistry::new(magic_objects);
    let specs = dynamic_weapon_attachment_specs(&weapon_base.attachments, &registry);

    prepare_weapon_body(weapon_base, &registry, tables, catalog, store)?;

    load_dynamic_weapon_parts(specs, &registry, tables, catalog, store)
}

/// Maps one authored magic-object task type to its recovered dynamic weapon part role.
fn weapon_part_role(task_type: &str) -> Option<ViewModelWeaponPartRole> {
    if task_type.eq_ignore_ascii_case("TASKTYPE_GUNCLIP")
        || task_type.eq_ignore_ascii_case("TASKTYPE_CABARREL")
        || task_type.eq_ignore_ascii_case("TASKTYPE_GUNX2")
    {
        Some(ViewModelWeaponPartRole::Clip)
    } else if task_type.eq_ignore_ascii_case("TASKTYPE_GUNMOVINGPART")
        || task_type.eq_ignore_ascii_case("TASKTYPE_CACLIP")
    {
        Some(ViewModelWeaponPartRole::MovingPart)
    } else {
        None
    }
}

/// Collects top-level weapon attachments owned by recovered dynamic skeleton tracks.
fn dynamic_weapon_attachment_specs(
    attachments: &[ModelAttachment],
    registry: &AttachmentRegistry<'_>,
) -> Vec<DynamicWeaponAttachmentSpec> {
    attachments
        .iter()
        .filter_map(|attachment| {
            let resolved = registry.resolve(&attachment.name)?;
            let role = weapon_part_role(resolved.task_type)?;

            Some(DynamicWeaponAttachmentSpec {
                role,
                model_name: resolved.model_name,
            })
        })
        .collect()
}

/// Merges static weapon attachments while leaving dynamic attachments separate.
fn prepare_weapon_body(
    weapon_base: &mut ModelMesh,
    registry: &AttachmentRegistry<'_>,
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<(), WorldError> {
    let attachments = weapon_base.attachments.clone();
    weapon_base.attachments.retain(|attachment| {
        registry
            .resolve(&attachment.name)
            .and_then(|resolved| weapon_part_role(resolved.task_type))
            .is_none()
    });

    let merged = weapon_base.merge_attachments(registry, &mut |child_name| {
        tables.load_attachment_child_mesh(child_name, catalog, store)
    });
    weapon_base.attachments = attachments;
    merged?;

    Ok(())
}

/// Loads dynamic child attachment meshes and their nested static attachments.
fn load_dynamic_weapon_parts(
    specs: Vec<DynamicWeaponAttachmentSpec>,
    registry: &AttachmentRegistry<'_>,
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<Vec<ViewModelWeaponPartSource>, WorldError> {
    let mut parts = Vec::with_capacity(specs.len());

    for spec in specs {
        let Some(mut mesh) = tables.load_attachment_child_mesh(&spec.model_name, catalog, store)?
        else {
            continue;
        };
        mesh.merge_attachments(registry, &mut |child_name| {
            tables.load_attachment_child_mesh(child_name, catalog, store)
        })?;
        parts.push(ViewModelWeaponPartSource {
            role: spec.role,
            mesh,
        });
    }

    Ok(parts)
}

/// Poses dynamic child attachments at the HumanView stand clip for initial display.
fn pose_stand_weapon_parts(
    tables: &ModelTables,
    weapon_sources: &[ViewModelWeaponPartSource],
    clip_id: i32,
) -> Option<Vec<ViewModelWeaponPart>> {
    let hand_set = tables.animation_sets.get(&HUMAN_VIEW_SKELETON_ID)?;
    let mut weapon_parts = Vec::with_capacity(weapon_sources.len());

    for part in weapon_sources {
        let bone =
            hand_set.pose_bone_transform_with_root_motion(clip_id, 0.0, part.role.bone_index())?;
        let mut mesh = part.mesh.clone();

        mesh.attach_to_bone(bone);
        weapon_parts.push(ViewModelWeaponPart {
            role: part.role,
            mesh,
        });
    }

    Some(weapon_parts)
}

/// Resolves HumanView hand, weapon mesh and weapon bone sources in fresh tables.
fn resolve_view_model_sources(
    tables: &mut ModelTables,
    weapon_name: &str,
    clip_id: i32,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<Option<ViewModelSourceMeshes>, WorldError> {
    let Some(hand_index) = tables
        .resolve_model_index(HUMAN_VIEW_MODEL, catalog, store)
        .ok()
    else {
        return Ok(None);
    };
    let Some(weapon_index) = tables.resolve_model_index(weapon_name, catalog, store).ok() else {
        return Ok(None);
    };
    let Some(bone) = tables
        .animation_sets
        .get(&HUMAN_VIEW_SKELETON_ID)
        .and_then(|set| {
            set.pose_bone_transform_with_root_motion(clip_id, 0.0, HUMAN_VIEW_WEAPON_BONE)
        })
    else {
        return Ok(None);
    };
    let Some(hand) = tables.load.models.get(hand_index).cloned() else {
        return Ok(None);
    };
    let Some(weapon_base) = tables.load.models.get(weapon_index).cloned() else {
        return Ok(None);
    };

    Ok(Some(ViewModelSourceMeshes {
        hand_index,
        hand,
        weapon_base,
        bone,
    }))
}

/// Retains HumanView skin, animation set and weapon sources for sampling.
fn view_model_animation(
    tables: &ModelTables,
    hand_index: usize,
    weapon_base: ModelMesh,
    weapon_parts: Vec<ViewModelWeaponPartSource>,
    clip_id: i32,
) -> Option<ViewModelAnimationSource> {
    let hand_skin = tables
        .load
        .skins
        .get(hand_index)
        .and_then(|skin| skin.as_ref().cloned());
    let hand_set = tables.animation_sets.get(&HUMAN_VIEW_SKELETON_ID).cloned();

    hand_skin
        .zip(hand_set)
        .map(|(hand_skin, hand_set)| ViewModelAnimationSource {
            hand_skin: std::sync::Arc::new(hand_skin),
            hand_set,
            weapon_base,
            weapon_parts,
            stand_clip: clip_id,
        })
}

/// Builds standalone HumanView model tables that keep the stand clip root translation.
fn human_view_tables(clip_id: i32) -> ModelTables {
    let mut rigs = HashMap::new();

    rigs.insert(
        HUMAN_VIEW_MODEL.to_ascii_uppercase(),
        CharacterRig {
            skeleton_id: HUMAN_VIEW_SKELETON_ID,
            stand_animation: clip_id,
            team: 0,
        },
    );

    let mut tables = ModelTables::new(0, rigs);

    tables.preserve_root_motion = true;

    tables
}

/// Deduplicates variant textures into the shared world texture table and remaps sections.
fn remap_view_model_textures(
    hand: &mut ModelMesh,
    weapon: &mut ModelMesh,
    weapon_parts: &mut [ViewModelWeaponPart],
    textures: &[SceneTexture],
    world_textures: &mut Vec<SceneTexture>,
    texture_indices: &mut HashMap<String, usize>,
) {
    let mut local_to_global = Vec::with_capacity(textures.len());

    for texture in textures {
        let key = texture.name.to_ascii_uppercase();
        let global = if let Some(index) = texture_indices.get(&key).copied() {
            index
        } else {
            let index = world_textures.len();

            world_textures.push(texture.clone());
            texture_indices.insert(key, index);

            index
        };

        local_to_global.push(global);
    }

    remap_mesh_texture_indices(hand, &local_to_global);
    remap_mesh_texture_indices(weapon, &local_to_global);

    for part in weapon_parts {
        remap_mesh_texture_indices(&mut part.mesh, &local_to_global);
    }
}

/// Rewrites section texture indices through one local-to-global table.
fn remap_mesh_texture_indices(mesh: &mut ModelMesh, local_to_global: &[usize]) {
    for section in &mut mesh.sections {
        if let Some(index) = section.texture_index {
            section.texture_index = local_to_global.get(index).copied();
        }
    }
}
