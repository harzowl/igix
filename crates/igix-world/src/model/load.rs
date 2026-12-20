//! Model table collection, static instance placement and generated mesh appends.

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;
use igix_core::EnginePosition;
use igix_mission::{CharacterRig, MagicObjectDefinition, MissionData};

use super::skin::{AnimationSet, ModelSkin, load_animation_set};
use super::{ModelMesh, ModelPlacement, MtpCatalog, mesh, placement};
use crate::error::{WorldError, WorldErrorKind};
use crate::texture::SceneTexture;

/// Loaded model meshes, placements and texture table for one mission.
pub(crate) struct ModelLoad {
    /// Unique loaded model meshes in first-placement order.
    pub models: Vec<ModelMesh>,

    /// Static placements sorted by raw task index.
    pub placements: Vec<ModelPlacement>,

    /// Unique loaded model textures in first-reference order.
    pub textures: Vec<SceneTexture>,

    /// Total sections across unique loaded models.
    pub section_count: usize,

    /// Raw format-1 skin data indexed by mesh index.
    pub skins: Vec<Option<ModelSkin>>,

    /// Parsed skeleton animation sets in skeleton-id order.
    pub animation_sets: Vec<Arc<AnimationSet>>,

    /// Runtime train consist plans in task order.
    pub train_plans: Vec<crate::static_objects::TrainConsistPlan>,
}

/// Collector state passed through model resolution.
pub(crate) struct ModelTables {
    /// Loaded scene output under construction.
    pub(crate) load: ModelLoad,

    /// Model stems already resolved to mesh indices.
    model_indices: HashMap<String, usize>,

    /// Texture stems already resolved to texture indices.
    texture_indices: HashMap<String, usize>,

    /// Character skeleton and stand clip keyed by upper-case model stem.
    character_rigs: HashMap<String, CharacterRig>,

    /// Parsed skeleton animation sets cached by skeleton identifier.
    animation_sets: HashMap<i32, Arc<AnimationSet>>,
}

impl ModelTables {
    /// Creates empty model tables sized for the mission placement count.
    fn new(placement_count: usize, character_rigs: HashMap<String, CharacterRig>) -> Self {
        Self {
            load: ModelLoad {
                models: Vec::new(),
                placements: Vec::with_capacity(placement_count),
                textures: Vec::new(),
                section_count: 0,
                skins: Vec::new(),
                animation_sets: Vec::new(),
                train_plans: Vec::new(),
            },
            model_indices: HashMap::new(),
            texture_indices: HashMap::new(),
            character_rigs,
            animation_sets: HashMap::new(),
        }
    }

    /// Loads or reuses one model mesh and its texture references.
    pub(super) fn resolve_model_index(
        &mut self,
        model_name: &str,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<usize, WorldError> {
        let key = model_name.to_ascii_uppercase();

        if let Some(index) = self.model_indices.get(&key) {
            return Ok(*index);
        }

        let texture_names = catalog.textures_for(model_name).or_else(|| {
            model_name
                .strip_prefix('s')
                .filter(|alias| !alias.is_empty())
                .and_then(|alias| catalog.textures_for(alias))
        });
        let resolved_name = if catalog.textures_for(model_name).is_some() {
            model_name
        } else {
            model_name
                .strip_prefix('s')
                .filter(|alias| !alias.is_empty() && catalog.textures_for(alias).is_some())
                .unwrap_or(model_name)
        };
        let texture_names = texture_names.ok_or_else(|| {
            WorldError::context(
                WorldErrorKind::MissingModelMapping,
                model_name,
                "model stem is absent from the level and common MTP packages",
            )
        })?;
        let bytes = store
            .read_archive(&format!("LOCAL:models/{resolved_name}.mef"))
            .map_err(|error| WorldError::from_asset(&error))?;
        let character_rig = self.character_rigs.get(&key).copied();
        let parsed = mesh::parse_model_mesh(
            resolved_name,
            &bytes,
            texture_names,
            store,
            &mut self.load.textures,
            &mut self.texture_indices,
            mesh::ModelSkinContext {
                character_rig,
                animation_sets: &mut self.animation_sets,
            },
        )?;
        let index = self.load.models.len();

        self.load.section_count += parsed.mesh.sections.len();
        self.load.models.push(parsed.mesh);
        self.load.skins.push(parsed.skin);
        self.model_indices.insert(key, index);

        Ok(index)
    }
}

/// Loads all unique model meshes and placements for the mission.
pub(crate) fn load_models(
    mission: &MissionData,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    origin_engine: EnginePosition,
    magic_objects: &[MagicObjectDefinition],
) -> Result<ModelLoad, WorldError> {
    let mut pending = placement::collect_pending_placements(mission);

    pending.sort_by_key(|entry| entry.raw_task_index);

    let character_rigs = collect_character_rigs(mission);
    let mut tables = ModelTables::new(pending.len(), character_rigs);

    for entry in pending {
        let mesh_index = tables.resolve_model_index(&entry.model_name, catalog, store)?;
        let placement = placement::build_placement(
            entry,
            mesh_index,
            &tables.load.models[mesh_index],
            origin_engine,
        );

        tables.load.placements.push(placement);
    }

    add_static_instances(&mut tables, mission, catalog, store, origin_engine)?;
    add_generated_placements(&mut tables, mission, catalog, store, origin_engine)?;
    super::attachments::expand_attachments(&mut tables, catalog, store, magic_objects)?;
    tables
        .load
        .placements
        .sort_by_key(|placement| placement.raw_task_index);

    for rig in collect_all_character_rigs(mission) {
        if !tables.animation_sets.contains_key(&rig.skeleton_id) {
            load_animation_set(store, &mut tables.animation_sets, rig.skeleton_id)?;
        }
    }

    let mut sets: Vec<Arc<AnimationSet>> = tables.animation_sets.into_values().collect();

    sets.sort_by_key(|set| set.skeleton_id);
    tables.load.animation_sets = sets;

    Ok(tables.load)
}

/// Collects every distinct character skeleton identifier referenced by mission tasks.
fn collect_all_character_rigs(mission: &MissionData) -> Vec<CharacterRig> {
    let mut rigs: Vec<CharacterRig> = mission
        .static_models
        .iter()
        .filter_map(|record| record.rig)
        .collect();

    rigs.sort_by_key(|rig| rig.skeleton_id);
    rigs.dedup_by_key(|rig| rig.skeleton_id);

    rigs
}

/// Collects first-wins character skeletons and stand clips keyed by model stem.
fn collect_character_rigs(mission: &MissionData) -> HashMap<String, CharacterRig> {
    let mut rigs = HashMap::new();

    for record in &mission.static_models {
        if let Some(rig) = record.rig {
            rigs.entry(record.model.to_ascii_uppercase()).or_insert(rig);
        }
    }

    rigs
}

/// Resolves and appends regular static object-family placements.
fn add_static_instances(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    origin_engine: EnginePosition,
) -> Result<(), WorldError> {
    let train_geometry = resolve_train_geometry(tables, mission, catalog, store)?;
    let mut instances_per_task = HashMap::new();
    let mut instances = crate::static_objects::collect_instances(mission);
    let (train_instances, train_plans) =
        crate::static_objects::collect_train_instances(mission, &train_geometry, origin_engine);

    instances.extend(train_instances);
    tables.load.train_plans.extend(train_plans);

    for instance in instances {
        if instance.kind.allows_absent_mapping() && !catalog.has_model_mapping(&instance.model_name)
        {
            continue;
        }

        let instance_index = instances_per_task
            .entry(instance.raw_task_index)
            .or_insert(0_usize);
        let model_instance_index = *instance_index;

        *instance_index += 1;

        let mesh_index = tables.resolve_model_index(&instance.model_name, catalog, store)?;
        let entry = placement::PendingPlacement {
            kind: instance.kind,
            raw_task_index: instance.raw_task_index,
            model_instance_index,
            position: instance.position,
            orientation: instance.orientation,
            model_name: instance.model_name,
        };
        let placement = placement::build_placement(
            entry,
            mesh_index,
            &tables.load.models[mesh_index],
            origin_engine,
        );

        tables.load.placements.push(placement);
    }

    Ok(())
}

/// Resolves train models and measures their first two `MVTX` coupler anchors.
fn resolve_train_geometry(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<HashMap<String, crate::static_objects::TrainGeometry>, WorldError> {
    let mut geometry = HashMap::new();

    for train in &mission.trains {
        if !crate::static_objects::usable_model(&train.model)
            || !catalog.has_model_mapping(&train.model)
        {
            continue;
        }

        let key = train.model.to_ascii_uppercase();

        if geometry.contains_key(&key) {
            continue;
        }

        let mesh_index = tables.resolve_model_index(&train.model, catalog, store)?;
        let measured =
            crate::static_objects::TrainGeometry::from_mesh(&tables.load.models[mesh_index]);

        geometry.insert(key, measured);
    }

    Ok(geometry)
}

/// Deforms and appends wire and spline segment meshes and placements.
fn add_generated_placements(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    origin_engine: EnginePosition,
) -> Result<(), WorldError> {
    for spec in crate::static_objects::collect_wires(mission) {
        append_deformed(tables, catalog, store, &spec.model_name, |source| {
            crate::static_objects::deform_wire_mesh(source, &spec, origin_engine)
        })?;
    }

    for spec in crate::static_objects::collect_spline_segments(mission) {
        append_deformed(tables, catalog, store, &spec.model_name, |source| {
            crate::static_objects::deform_spline_mesh(source, &spec, origin_engine)
        })?;
    }

    Ok(())
}

/// Resolves one source model, deforms it and appends the generated placement.
fn append_deformed<F>(
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    model_name: &str,
    deform: F,
) -> Result<(), WorldError>
where
    F: FnOnce(&ModelMesh) -> crate::static_objects::DeformedMesh,
{
    let source_index = tables.resolve_model_index(model_name, catalog, store)?;
    let source = &tables.load.models[source_index];
    let deformed = deform(source);

    append_generated(tables, deformed, model_name);

    Ok(())
}

/// Appends one generated mesh and builds its identity placement.
fn append_generated(
    tables: &mut ModelTables,
    deformed: crate::static_objects::DeformedMesh,
    model_name: &str,
) {
    let mesh_index = tables.load.models.len();
    let section_count = deformed.mesh.sections.len();
    let placement = placement::build_generated_placement(
        deformed.kind,
        deformed.raw_task_index,
        model_name,
        deformed.source_position,
        mesh_index,
        &deformed.mesh,
    );

    tables.load.section_count += section_count;
    tables.load.models.push(deformed.mesh);
    tables.load.skins.push(None);
    tables.load.placements.push(placement);
}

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
