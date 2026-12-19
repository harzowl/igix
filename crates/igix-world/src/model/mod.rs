//! MEF model meshes, MTP model mappings and render-local static placements.

mod attachments;
mod catalog;
mod mesh;
mod placement;

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::{MagicObjectDefinition, MissionData};

use crate::error::WorldError;
use crate::geometry::{AxisAlignedBounds, SceneNormal, SceneRotation, SceneTransform};
use crate::material::MaterialDrawState;
use crate::texture::{Rgba8, SceneTexture, TextureCoordinate};

pub(crate) use catalog::{MtpCatalog, load_mtp_catalog};

/// Placement category naming the mission task family that spawned a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlacementKind {
    /// Static `Building` task.
    Building,

    /// Static `EditRigidObj` task.
    RigidObject,

    /// Static `Door` task placed at its start position.
    Door,

    /// Static `Fence` task.
    Fence,

    /// Static `Switch` task initial state.
    Switch,

    /// Static `Terminal` task model.
    Terminal,

    /// Static `ExplodeObject` task intact model.
    ExplodeObject,

    /// Static `SCamera` holder or camera model.
    SecurityCamera,

    /// Generated linear `Wire` model.
    Wire,

    /// Generated static `SplineObj` segment model.
    SplineSegment,

    /// Static MEF `ATTA` attachment sub-model.
    Attachment,

    /// Static `Generator` task model.
    Generator,

    /// Static `AlarmControl` task model.
    AlarmControl,

    /// Static `AlarmLight` task model.
    AlarmLight,

    /// Static `Cabinet` task model.
    Cabinet,

    /// Static `Elevator` task model.
    Elevator,

    /// Static `GenericPickup` task model.
    GenericPickup,

    /// Static `GenericTBA` task model.
    GenericTba,

    /// Static `PlaceExplosiveTBA` task model.
    PlaceExplosiveTba,

    /// Static `Radio` task model.
    Radio,

    /// Static `RotatingObject` task model.
    RotatingObject,

    /// Static `SCameraControl` task model.
    CameraControl,

    /// Static `Siren` task model.
    Siren,

    /// Static `StationaryGun` task holder model.
    StationaryGun,
}

/// One decoded MEF attachment transform in model-local engine coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelAttachment {
    /// Attachment part name matched against magic-object definitions.
    pub name: String,

    /// Model-local translation in engine metres.
    pub translation: RenderPosition,

    /// Model-local rotation in engine space.
    pub rotation: SceneRotation,
}

/// One model vertex converted into model-local engine metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelVertex {
    /// Model-local position in engine metres.
    pub position: RenderPosition,

    /// Normalized model-local engine normal.
    pub normal: SceneNormal,

    /// Primary texture coordinate set.
    pub uv: TextureCoordinate,

    /// Secondary format-3 texture coordinate set when present.
    pub secondary_uv: Option<TextureCoordinate>,

    /// White display-space vertex colour before legacy lighting.
    pub colour: igix_formats_loop::Rgba8,
}

/// One per-material REND section mesh shared across model placements.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMeshSection {
    /// Material slot index, or `None` for the `0xffff` untextured sentinel.
    pub texture_slot: Option<u16>,

    /// Texture stem resolved through the model's MTP material list.
    pub texture_name: Option<String>,

    /// Index into the scene model texture table when textured.
    pub texture_index: Option<usize>,

    /// Section-local vertices in model-local engine metres.
    pub vertices: Vec<ModelVertex>,

    /// Triangle indices relative to this section's vertex vector.
    pub indices: Vec<u32>,

    /// Section-local bounds, or `None` for an empty section.
    pub bounds: Option<AxisAlignedBounds>,

    /// Format-3 lightmap page selector from the REND header.
    pub lightmap_page: Option<u16>,

    /// Original REND section header bytes preserved for opaque state words.
    pub raw_header: Vec<u8>,

    /// Baseline legacy draw state for this material section.
    pub draw_state: MaterialDrawState,
}

/// One decoded shared model mesh with its material sections.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMesh {
    /// Model stem matching the placement task string.
    pub model_name: String,

    /// Per-material sections in REND chain order.
    pub sections: Vec<ModelMeshSection>,

    /// Bounds covering all model-local vertices.
    pub bounds: Option<AxisAlignedBounds>,

    /// Maximum distance from the model origin to any vertex.
    pub bounding_radius: f32,

    /// Static `ATTA` attachment sub-models in record order.
    pub attachments: Vec<ModelAttachment>,
}

/// Object lightmap page textures bound to one placement's LOD-0 model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelLightmapBinding {
    /// Logical `.olm` object stem such as `obj00000`.
    pub logical_name: String,

    /// Ref index within the logical lightmap set.
    pub ref_index: u32,

    /// Indices into `WorldScene::object_lightmap_textures`, one per `.olm` page.
    pub page_texture_indices: Vec<usize>,
}

/// One static model placement in render-local space.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPlacement {
    /// Mission task family that produced this placement.
    pub kind: PlacementKind,

    /// Model stem copied from the placement task.
    pub model_name: String,

    /// Index into the scene model mesh table.
    pub mesh_index: usize,

    /// Typed task's stable raw task index.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Render-local translation and rotation applied to the shared model mesh.
    pub transform: SceneTransform,

    /// Source raw placement position before origin rebasing.
    pub source_position: RawPosition,

    /// Render-local axis-aligned bounds used for culling and fog inputs.
    pub render_bounds: AxisAlignedBounds,

    /// Model-local bounding radius preserved as scene metadata.
    pub local_radius: f32,

    /// Baked object lightmap binding for LOD 0 when one was resolved.
    pub lightmap: Option<ModelLightmapBinding>,

    /// Baked terrain-lightmap vertex colours for placements without `.olm` pages.
    ///
    /// One display-space colour per vertex, flattened across model sections in
    /// section and vertex order.
    pub baked_vertex_colours: Option<Vec<Rgba8>>,

    /// Index chain through `ATTA` records from the owning task model.
    pub attachment_path: Vec<usize>,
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
}

/// Collector state passed through model resolution.
struct ModelTables {
    /// Loaded scene output under construction.
    load: ModelLoad,

    /// Model stems already resolved to mesh indices.
    model_indices: HashMap<String, usize>,

    /// Texture stems already resolved to texture indices.
    texture_indices: HashMap<String, usize>,
}

impl ModelTables {
    /// Creates empty model tables sized for the mission placement count.
    fn new(placement_count: usize) -> Self {
        Self {
            load: ModelLoad {
                models: Vec::new(),
                placements: Vec::with_capacity(placement_count),
                textures: Vec::new(),
                section_count: 0,
            },
            model_indices: HashMap::new(),
            texture_indices: HashMap::new(),
        }
    }

    /// Loads or reuses one model mesh and its texture references.
    fn resolve_model_index(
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
                crate::error::WorldErrorKind::MissingModelMapping,
                model_name,
                "model stem is absent from the level and common MTP packages",
            )
        })?;
        let bytes = store
            .read_archive(&format!("LOCAL:models/{resolved_name}.mef"))
            .map_err(|error| WorldError::from_asset(&error))?;
        let mesh = mesh::parse_model_mesh(
            resolved_name,
            &bytes,
            texture_names,
            store,
            &mut self.load.textures,
            &mut self.texture_indices,
        )?;
        let index = self.load.models.len();

        self.load.section_count += mesh.sections.len();
        self.load.models.push(mesh);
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

    let mut tables = ModelTables::new(pending.len());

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
    attachments::expand_attachments(&mut tables, catalog, store, magic_objects)?;
    tables
        .load
        .placements
        .sort_by_key(|placement| placement.raw_task_index);

    Ok(tables.load)
}

/// Resolves and appends regular static object-family placements.
fn add_static_instances(
    tables: &mut ModelTables,
    mission: &MissionData,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    origin_engine: EnginePosition,
) -> Result<(), WorldError> {
    let mut instances_per_task = HashMap::new();

    for instance in crate::static_objects::collect_instances(mission) {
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
    tables.load.placements.push(placement);
}
