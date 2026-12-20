//! First-person hand and equipped weapon model loading.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::CharacterRig;

use super::load::ModelTables;
use super::{ModelMesh, MtpCatalog};
use crate::error::WorldError;
use crate::texture::SceneTexture;

/// Retail HumanView arm/hand model presented by the first-person task.
const HUMAN_VIEW_MODEL: &str = "005_01_1";

/// Retail skeleton set bound by the HumanView presentation task.
const HUMAN_VIEW_SKELETON_ID: i32 = 5;

/// Recovered primary weapon attachment bone in the HumanView bone array.
const HUMAN_VIEW_WEAPON_BONE: usize = 3;

/// Loads the first-person hand and equipped weapon meshes from retail data.
///
/// The initial weapon comes from the first human-player cycle entry in the
/// loaded gameplay definitions. Its stand clip poses the HumanView arm/hand
/// model and the weapon model attaches rigidly at HumanView bone 3, matching
/// the recovered HumanView render and attach callbacks.
pub(crate) fn load_view_model(
    store: &ResourceStore,
    catalog: &MtpCatalog,
    world_textures: &mut Vec<SceneTexture>,
) -> Result<Option<crate::ViewModelScene>, WorldError> {
    let Ok(definitions) = igix_gameplay::definitions::load_gameplay_definitions(store.root())
    else {
        return Ok(None);
    };

    let Some(weapon) = initial_view_weapon(&definitions) else {
        return Ok(None);
    };
    let Some((mut hand, mut weapon_mesh, textures)) = view_model_meshes(store, catalog, weapon)
    else {
        return Ok(None);
    };
    let base_texture = world_textures.len();

    rebase_view_model_texture(&mut hand, base_texture);
    rebase_view_model_texture(&mut weapon_mesh, base_texture);
    world_textures.extend(textures);

    Ok(Some(crate::ViewModelScene {
        hand: Some(hand),
        weapon: Some(weapon_mesh),
    }))
}

/// Resolves posed hand and bone-attached weapon meshes plus their textures.
fn view_model_meshes(
    store: &ResourceStore,
    catalog: &MtpCatalog,
    weapon: &igix_gameplay::definitions::WeaponDefinition,
) -> Option<(ModelMesh, ModelMesh, Vec<SceneTexture>)> {
    let weapon_name = weapon.gun_model.as_str();
    let clip_id = weapon.animations.stand;

    if weapon_name.is_empty()
        || clip_id < 0
        || !catalog.has_model_mapping(HUMAN_VIEW_MODEL)
        || !catalog.has_model_mapping(weapon_name)
    {
        return None;
    }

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
    let hand_index = tables
        .resolve_model_index(HUMAN_VIEW_MODEL, catalog, store)
        .ok()?;
    let weapon_index = tables
        .resolve_model_index(weapon_name, catalog, store)
        .ok()?;
    let bone = tables
        .animation_sets
        .get(&HUMAN_VIEW_SKELETON_ID)
        .and_then(|set| {
            super::skin::pose_bone_transform(set, clip_id, 0.0, HUMAN_VIEW_WEAPON_BONE)
        })?;
    let hand = tables.load.models.get(hand_index)?.clone();
    let mut weapon_mesh = tables.load.models.get(weapon_index)?.clone();

    crate::viewmodel::attach_to_bone(&mut weapon_mesh, bone);

    Some((hand, weapon_mesh, tables.load.textures))
}

/// Resolves the first cycle weapon definition used at mission start.
fn initial_view_weapon(
    definitions: &igix_gameplay::definitions::GameplayDefinitions,
) -> Option<&igix_gameplay::definitions::WeaponDefinition> {
    let weapon_id = *definitions.player.weapon_cycle.first()?;

    definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
}

/// Shifts every view-model section texture index after appending shared textures.
fn rebase_view_model_texture(mesh: &mut ModelMesh, base_texture: usize) {
    for section in &mut mesh.sections {
        if let Some(index) = &mut section.texture_index {
            *index += base_texture;
        }
    }
}
