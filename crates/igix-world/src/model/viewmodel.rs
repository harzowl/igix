//! First-person hand and equipped weapon model loading.

use std::collections::{HashMap, HashSet};

use igix_assets::ResourceStore;
use igix_gameplay::definitions::{GameplayDefinitions, WeaponDefinition};
use igix_mission::{CharacterRig, MagicObjectDefinition};

use super::attachments::AttachmentRegistry;
use super::load::ModelTables;
use super::{ModelMesh, MtpCatalog};
use crate::error::WorldError;
use crate::texture::SceneTexture;
use crate::viewmodel::ViewModelVariant;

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
    let Some(mut meshes) = view_model_meshes(store, catalog, weapon, magic_objects)? else {
        return Ok(None);
    };

    remap_view_model_textures(
        &mut meshes.hand,
        &mut meshes.weapon,
        &meshes.textures,
        world_textures,
        textures_by_name,
    );

    Ok(Some(meshes.into_variant(weapon_id)))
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

/// Posed first-person hand, bone-attached weapon and their decoded textures.
struct ViewModelMeshes {
    /// Posed arm and hand mesh in model-local engine space.
    hand: ModelMesh,

    /// Weapon mesh attached to the hand bone.
    weapon: ModelMesh,

    /// Textures referenced by either mesh before global remapping.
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

    /// Rigid weapon mesh with merged attachments before bone attachment.
    weapon_base: ModelMesh,

    /// HumanView weapon attachment bone transform at the stand clip start.
    bone: super::BonePoseTransform,
}

/// Runtime animation inputs retained before converting to the public variant.
struct ViewModelAnimationSource {
    /// Raw skin bindings for the HumanView hand model.
    hand_skin: std::sync::Arc<super::ModelSkin>,

    /// HumanView skeleton animation set.
    hand_set: std::sync::Arc<super::AnimationSet>,

    /// Rigid weapon mesh before bone attachment.
    weapon_base: ModelMesh,

    /// Initial authored stand clip id.
    stand_clip: i32,
}

impl ViewModelMeshes {
    /// Converts loaded meshes and optional animation source into a public variant.
    fn into_variant(self, weapon_id: i32) -> ViewModelVariant {
        match self.animation {
            Some(source) => ViewModelVariant::with_animation(
                weapon_id,
                self.hand,
                self.weapon,
                source.hand_skin,
                source.hand_set,
                source.weapon_base,
                source.stand_clip,
            ),
            None => ViewModelVariant::new(weapon_id, self.hand, self.weapon).build(),
        }
    }
}

/// Resolves posed hand and bone-attached weapon meshes plus their textures.
fn view_model_meshes(
    store: &ResourceStore,
    catalog: &MtpCatalog,
    weapon: &WeaponDefinition,
    magic_objects: &[MagicObjectDefinition],
) -> Result<Option<ViewModelMeshes>, WorldError> {
    let weapon_name = weapon.presentation.gun_model.as_str();
    let clip_id = weapon.animations.core.stand;

    if weapon_name.is_empty()
        || clip_id < 0
        || !catalog.has_model_mapping(HUMAN_VIEW_MODEL)
        || !catalog.has_model_mapping(weapon_name)
    {
        return Ok(None);
    }

    let mut tables = human_view_tables(clip_id);
    let Some(mut sources) =
        resolve_view_model_sources(&mut tables, weapon_name, clip_id, catalog, store)?
    else {
        return Ok(None);
    };
    let registry = AttachmentRegistry::new(magic_objects);

    sources
        .weapon_base
        .merge_attachments(&registry, &mut |child_name| {
            tables.load_attachment_child_mesh(child_name, catalog, store)
        })?;

    let mut weapon_mesh = sources.weapon_base.clone();
    let animation = view_model_animation(&tables, sources.hand_index, sources.weapon_base, clip_id);

    weapon_mesh.attach_to_bone(sources.bone);

    Ok(Some(ViewModelMeshes {
        hand: sources.hand,
        weapon: weapon_mesh,
        textures: tables.load.textures,
        animation,
    }))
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

/// Retains HumanView skin, animation set and rigid weapon source for sampling.
fn view_model_animation(
    tables: &ModelTables,
    hand_index: usize,
    weapon_base: ModelMesh,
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
}

/// Rewrites section texture indices through one local-to-global table.
fn remap_mesh_texture_indices(mesh: &mut ModelMesh, local_to_global: &[usize]) {
    for section in &mut mesh.sections {
        if let Some(index) = section.texture_index {
            section.texture_index = local_to_global.get(index).copied();
        }
    }
}
