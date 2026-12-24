//! Model table collection, static instance placement and generated mesh appends.

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;
use igix_core::EnginePosition;
use igix_gameplay::definitions::{GameplayDefinitions, WeaponDefinition, WeaponExtra};
use igix_mission::{CharacterRig, MagicObjectDefinition, MagicObjectParameters, MissionData};

use super::skin::{AnimationSet, ModelSkin, load_animation_set};
use super::{ModelMesh, ModelPlacement, MtpCatalog, mesh, placement};
use crate::effect_model::EffectModelScene;
use crate::error::{WorldError, WorldErrorKind};
use crate::texture::SceneTexture;

/// Stable render-placement identity for one imported model attachment.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct AttachmentPlacementKey {
    /// Raw task index owning the root placement.
    pub(crate) raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub(crate) model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub(crate) attachment_path: Vec<usize>,
}

impl AttachmentPlacementKey {
    /// Builds one key from placement identity fields.
    pub(crate) fn new(
        raw_task_index: usize,
        model_instance_index: usize,
        attachment_path: Vec<usize>,
    ) -> Self {
        Self {
            raw_task_index,
            model_instance_index,
            attachment_path,
        }
    }
}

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

    /// Selectable object model variants grouped by raw task index.
    pub presentation_objects: Vec<super::PresentationObjectPlacement>,

    /// Primary weapon standing clip id keyed by raw soldier task index.
    pub character_stand_clips: HashMap<usize, i32>,

    /// Typed magic-object behavior keyed by imported attachment placement.
    pub attachment_behaviors: HashMap<AttachmentPlacementKey, MagicObjectParameters>,

    /// Loaded models rendered for transient gameplay effect instances.
    pub effect_models: EffectModelScene,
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
    pub(crate) animation_sets: HashMap<i32, Arc<AnimationSet>>,

    /// Whether format-1 initial poses apply the clip root translation.
    pub(crate) preserve_root_motion: bool,
}

impl ModelTables {
    /// Creates empty model tables sized for the mission placement count.
    pub(super) fn new(
        placement_count: usize,
        character_rigs: HashMap<String, CharacterRig>,
    ) -> Self {
        Self {
            load: ModelLoad {
                models: Vec::new(),
                placements: Vec::with_capacity(placement_count),
                textures: Vec::new(),
                section_count: 0,
                skins: Vec::new(),
                animation_sets: Vec::new(),
                train_plans: Vec::new(),
                presentation_objects: Vec::new(),
                character_stand_clips: HashMap::new(),
                attachment_behaviors: HashMap::new(),
                effect_models: EffectModelScene::default(),
            },
            model_indices: HashMap::new(),
            texture_indices: HashMap::new(),
            character_rigs,
            animation_sets: HashMap::new(),
            preserve_root_motion: false,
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

        let parsed = self.parse_model(model_name, catalog, store)?;
        let index = self.load.models.len();

        self.load.section_count += parsed.mesh.sections.len();
        self.load.models.push(parsed.mesh);
        self.load.skins.push(parsed.skin);
        self.model_indices.insert(key, index);

        Ok(index)
    }

    /// Parses one attachment child mesh for standalone merging without caching a model.
    pub(super) fn load_attachment_child_mesh(
        &mut self,
        model_name: &str,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<Option<ModelMesh>, WorldError> {
        if !catalog.contains_name(model_name) {
            return Ok(None);
        }

        match self.parse_model(model_name, catalog, store) {
            Ok(parsed) => Ok(Some(parsed.mesh)),
            Err(error)
                if matches!(
                    error.kind(),
                    WorldErrorKind::Asset | WorldErrorKind::MissingModelMapping
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Loads one standalone effect model while sharing the global texture table.
    pub(super) fn load_effect_model(
        &mut self,
        model_name: &str,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<ModelMesh, WorldError> {
        Ok(self.parse_model(model_name, catalog, store)?.mesh)
    }

    /// Parses one MEF model and resolves its texture references.
    fn parse_model(
        &mut self,
        model_name: &str,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<mesh::ParsedModel, WorldError> {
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
        let character_rig = self
            .character_rigs
            .get(&model_name.to_ascii_uppercase())
            .copied();

        mesh::ParsedModel::parse(
            resolved_name,
            &bytes,
            texture_names,
            store,
            &mut self.load.textures,
            &mut self.texture_indices,
            mesh::ModelSkinContext {
                character_rig,
                animation_sets: &mut self.animation_sets,
                preserve_root_motion: self.preserve_root_motion,
            },
        )
    }
}

/// Loads base mission placements into fresh model tables.
fn load_base_placements(
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    origin_engine: EnginePosition,
) -> Result<ModelTables, WorldError> {
    let mut pending = placement::PendingPlacement::collect(mission);

    pending.sort_by_key(|entry| entry.raw_task_index);

    let character_rigs = collect_character_rigs(mission);
    let mut tables = ModelTables::new(pending.len(), character_rigs);

    for entry in pending {
        push_placement(&mut tables, entry, catalog, store, origin_engine)?;
    }

    Ok(tables)
}

/// Resolves one pending placement and appends it to the model tables.
fn push_placement(
    tables: &mut ModelTables,
    entry: placement::PendingPlacement,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    origin_engine: EnginePosition,
) -> Result<(), WorldError> {
    let mesh_index = tables.resolve_model_index(&entry.model_name, catalog, store)?;
    let placement = ModelPlacement::from_pending(
        entry,
        mesh_index,
        &tables.load.models[mesh_index],
        origin_engine,
    );

    tables.load.placements.push(placement);

    Ok(())
}

impl ModelLoad {
    /// Loads all unique model meshes and placements for the mission.
    pub(crate) fn load(
        mission: &MissionData,
        store: &ResourceStore,
        catalog: &MtpCatalog,
        origin_engine: EnginePosition,
        magic_objects: &[MagicObjectDefinition],
        definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
    ) -> Result<Self, WorldError> {
        let mut tables = load_base_placements(mission, catalog, store, origin_engine)?;

        add_static_instances(
            &mut tables,
            mission,
            catalog,
            store,
            origin_engine,
            definitions,
        )?;
        tables.add_presentation_variants(mission, catalog, store, origin_engine)?;
        add_generated_placements(&mut tables, mission, catalog, store, origin_engine)?;
        super::attachments::expand_attachments(&mut tables, catalog, store, magic_objects)?;
        tables.add_attachment_explode_variants(catalog, store)?;
        tables
            .load
            .placements
            .sort_by_key(|placement| placement.raw_task_index);

        load_character_animation_sets(&mut tables, mission, store)?;
        super::weapons::add_enemy_weapon_placements(
            &mut tables,
            mission,
            catalog,
            store,
            definitions,
            magic_objects,
        )?;
        tables
            .load
            .placements
            .sort_by_key(|placement| placement.raw_task_index);

        if let Some(definitions) = definitions {
            load_effect_models(&mut tables, catalog, store, definitions, magic_objects)?;
        }

        super::breakable::collect_breakable_objects(&mut tables.load, definitions);

        let mut sets: Vec<Arc<AnimationSet>> = tables.animation_sets.into_values().collect();

        sets.sort_by_key(|set| set.skeleton_id);
        tables.load.animation_sets = sets;

        Ok(tables.load)
    }
}

/// Loads models referenced by transient weapon effect descriptors.
///
/// Player casings use `Casing Model`; M203 projectiles use the authored
/// `M203 - Model` weapon extra. Missing mappings fail closed so the runtime
/// cannot silently substitute a placeholder mesh.
fn load_effect_models(
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    definitions: &GameplayDefinitions,
    magic_objects: &[MagicObjectDefinition],
) -> Result<(), WorldError> {
    for model_name in effect_model_names(definitions) {
        if tables.load.effect_models.contains(&model_name) {
            continue;
        }

        let mut mesh = tables.load_effect_model(&model_name, catalog, store)?;
        let registry = super::attachments::AttachmentRegistry::new(magic_objects);

        mesh.merge_attachments(&registry, &mut |child_name| {
            tables.load_attachment_child_mesh(child_name, catalog, store)
        })?;

        tables.load.effect_models.insert(&model_name, mesh);
    }

    Ok(())
}

/// Collects authored effect model stems from weapons and material impacts.
fn effect_model_names(definitions: &GameplayDefinitions) -> Vec<String> {
    let mut names = Vec::new();

    for weapon in &definitions.weapons {
        if let Some(name) = casing_model_name(weapon) {
            names.push(name.to_owned());
        }

        if let Some(name) = m203_model_name(weapon) {
            names.push(name.to_owned());
        }
    }

    names.extend(material_impact_model_names(definitions));

    names
}

/// Collects non-empty material impact fragment model stems.
fn material_impact_model_names(definitions: &GameplayDefinitions) -> Vec<String> {
    let mut names = Vec::new();

    for material in &definitions.materials {
        let blocks = [
            &material.game_material.primary_impact,
            &material.game_material.secondary_impact,
        ];

        for block in blocks {
            let name = block.effect_resource.trim();

            if !name.is_empty() {
                names.push(name.to_owned());
            }
        }
    }

    names
}

/// Returns one weapon's non-empty casing model stem.
fn casing_model_name(weapon: &WeaponDefinition) -> Option<&str> {
    let name = weapon.presentation.casing_model.trim();

    (!name.is_empty()).then_some(name)
}

/// Returns one weapon's non-empty M203 projectile model extra.
fn m203_model_name(weapon: &WeaponDefinition) -> Option<&str> {
    weapon
        .presentation
        .extras
        .iter()
        .find_map(|extra| match extra {
            WeaponExtra::Text { name, value } if name.eq_ignore_ascii_case("M203 - Model") => {
                let model = value.trim();

                (!model.is_empty()).then_some(model)
            }
            _ => None,
        })
}

/// Loads character animation sets referenced by mission soldier rigs.
fn load_character_animation_sets(
    tables: &mut ModelTables,
    mission: &MissionData,
    store: &ResourceStore,
) -> Result<(), WorldError> {
    for rig in collect_all_character_rigs(mission) {
        if !tables.animation_sets.contains_key(&rig.skeleton_id) {
            load_animation_set(store, &mut tables.animation_sets, rig.skeleton_id)?;
        }
    }

    Ok(())
}

/// Collects every distinct character skeleton identifier referenced by mission tasks.
fn collect_all_character_rigs(mission: &MissionData) -> Vec<CharacterRig> {
    let mut rigs: Vec<CharacterRig> = mission
        .model_state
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

    for record in &mission.model_state.static_models {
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
    definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
) -> Result<(), WorldError> {
    let train_geometry = resolve_train_geometry(tables, mission, catalog, store)?;
    let mut instances_per_task = HashMap::new();
    let mut instances = crate::static_objects::StaticObjectInstance::collect(mission);

    instances
        .extend(crate::static_objects::StaticObjectInstance::collect_pickups(mission, definitions));

    let train =
        crate::static_objects::TrainInstances::collect(mission, &train_geometry, origin_engine);

    instances.extend(train.instances);
    tables.load.train_plans.extend(train.plans);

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

        let entry = placement::PendingPlacement {
            kind: instance.kind,
            raw_task_index: instance.raw_task_index,
            model_instance_index,
            model_name: instance.model_name,
            position: instance.position,
            orientation: instance.orientation,
        };

        push_placement(tables, entry, catalog, store, origin_engine)?;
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

    for train in &mission.model_state.trains {
        if !crate::static_objects::usable_model(&train.parameters.model)
            || !catalog.has_model_mapping(&train.parameters.model)
        {
            continue;
        }

        let key = train.parameters.model.to_ascii_uppercase();

        if geometry.contains_key(&key) {
            continue;
        }

        let mesh_index = tables.resolve_model_index(&train.parameters.model, catalog, store)?;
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
            crate::static_objects::DeformedMesh::from_wire_mesh(source, &spec, origin_engine)
        })?;
    }

    for spec in crate::static_objects::collect_spline_segments(mission) {
        append_deformed(tables, catalog, store, &spec.model_name, |source| {
            crate::static_objects::DeformedMesh::from_spline_mesh(source, &spec, origin_engine)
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
    let placement = ModelPlacement::from_generated(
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
