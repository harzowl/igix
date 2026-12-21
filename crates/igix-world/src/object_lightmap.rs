//! Per-placement `.olm` object lightmap loading and task-tree ref resolution.

mod align;
mod metadata;
mod olm;
mod tree;

use std::collections::{BTreeMap, HashMap};

use igix_assets::{ResourceStore, SharedBytes};
use igix_formats_ilff::ResourceArchive;
use igix_mission::{LightmapInfoRecord, MagicObjectDefinition, MissionData};

use crate::error::WorldError;
use crate::model::{ModelLightmapBinding, ModelMesh, ModelPlacement, MtpCatalog};
use crate::texture::SceneTexture;

use align::{ArchiveRef, align_refs};
use igix_mission::TaskTree;
use metadata::MetadataLoader;
use olm::{OlmPage, PageDimensions};
use tree::{RefSlot, task_model};

/// Placement identity made of owning task, model instance and attachment chain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlacementKey {
    /// Raw mission task index owning the placement.
    pub(crate) raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub(crate) model_instance_index: usize,

    /// `ATTA` record-index chain from the task model to the placement.
    pub(crate) attachment_path: Vec<usize>,
}

/// Loaded object lightmap pages plus bindings keyed by placement identity.
#[derive(Debug, Default)]
pub(crate) struct ObjectLightmapLoad {
    /// Decoded `.olm` pages appended to the scene object lightmap table.
    pub textures: Vec<SceneTexture>,

    /// Placement identity to resolved LOD-0 lightmap pages.
    pub bindings: HashMap<PlacementKey, ModelLightmapBinding>,
}

/// Shared inputs for binding one `LightmapInfo` task's refs.
struct InfoContext<'a, 'b> {
    /// Mission owning raw tasks and lightmap info records.
    mission: &'a MissionData,

    /// Logical archive path used in diagnostics.
    archive_path: &'a str,

    /// Objective `.olm` payloads keyed by stem and ref index.
    groups: &'a HashMap<String, BTreeMap<u32, &'b [u8]>>,

    /// Recovered task tree for ownership and descendants.
    tree: &'a TaskTree,

    /// Placement lookup by owning raw task, model-instance index and attachment path.
    placement_by_raw: &'a HashMap<PlacementKey, usize>,

    /// Loaded model meshes checked for format-3 lightmap sections.
    models: &'a [ModelMesh],

    /// Static placements in world scene order.
    placements: &'a [ModelPlacement],

    /// MTP catalog used for task model resolution.
    catalog: &'a MtpCatalog,
}

/// Accumulated page textures, bindings and decoded-ref cache.
#[derive(Default)]
struct LightmapState {
    /// Decoded `.olm` page textures in binding decode order.
    textures: Vec<SceneTexture>,

    /// Placement identity to resolved pages.
    bindings: HashMap<PlacementKey, ModelLightmapBinding>,

    /// Cache from archive-stem/ref key to decoded page texture indices.
    decoded_cache: HashMap<String, Vec<usize>>,
}

impl LightmapState {
    /// Decodes and caches all page textures for one archive `.olm` ref.
    fn decode_ref_pages(
        &mut self,
        key: &str,
        logical_name: &str,
        ref_index: usize,
        raw_olm: &[u8],
        archive_path: &str,
    ) -> Result<Vec<usize>, WorldError> {
        let cache_key = format!("{key}:{ref_index}");

        if let Some(indices) = self.decoded_cache.get(&cache_key) {
            return Ok(indices.clone());
        }

        let input = format!("{archive_path}:{key}_{ref_index:05}.olm");
        let pages = OlmPage::parse_all(raw_olm, &input)?;
        let mut indices = Vec::with_capacity(pages.len());

        for (page_index, page) in pages.iter().enumerate() {
            let texture_index = self.textures.len();

            self.textures.push(SceneTexture::from_olm_page(
                logical_name,
                ref_index,
                page_index,
                page,
            ));
            indices.push(texture_index);
        }

        self.decoded_cache.insert(cache_key, indices.clone());

        Ok(indices)
    }
}

impl ObjectLightmapLoad {
    /// Loads object lightmaps for all static placements that resolve to a baked set.
    pub(crate) fn load(
        mission: &MissionData,
        store: &ResourceStore,
        catalog: &MtpCatalog,
        magic_objects: &[MagicObjectDefinition],
        models: &[ModelMesh],
        placements: &[ModelPlacement],
    ) -> Result<Self, WorldError> {
        let level_path = &mission.manifest.level_resource_path;
        let archive_path = format!("{level_path}/lightmaps/lightmaps.res");
        let Some(bytes) = read_olm_archive(store, &archive_path)? else {
            return Ok(Self::default());
        };
        let archive = ResourceArchive::parse(&bytes).map_err(|error| {
            WorldError::format(&archive_path, Some(error.offset()), error.to_string())
        })?;
        let groups = collect_olm_groups(&archive);
        let tree = TaskTree::build(&mission.raw_tasks);
        let placement_by_raw = placement_lookup(placements);
        let mut loader = MetadataLoader::new(store, catalog, magic_objects);
        let mut state = LightmapState::default();
        let context = InfoContext {
            mission,
            archive_path: &archive_path,
            groups: &groups,
            tree: &tree,
            placement_by_raw: &placement_by_raw,
            models,
            placements,
            catalog,
        };

        for info in &mission.lightmap_infos {
            bind_lightmap_info(info, &context, &mut loader, &mut state)?;
        }

        Ok(Self {
            textures: state.textures,
            bindings: state.bindings,
        })
    }
}

/// Reads the level object-lightmap archive, tolerating a missing file.
fn read_olm_archive(
    store: &ResourceStore,
    archive_path: &str,
) -> Result<Option<SharedBytes>, WorldError> {
    store
        .read_loose_optional(archive_path)
        .map_err(|error| WorldError::from_asset(&error))
}

impl PlacementKey {
    /// Builds placement identity from task, model-instance index and attachment path.
    pub(crate) fn from_placement(placement: &ModelPlacement) -> Self {
        Self {
            raw_task_index: placement.raw_task_index,
            model_instance_index: placement.model_instance_index,
            attachment_path: placement.attachment_path.clone(),
        }
    }
}

/// Builds placement identity to placement-index lookup.
fn placement_lookup(placements: &[ModelPlacement]) -> HashMap<PlacementKey, usize> {
    let mut lookup = HashMap::new();

    for (index, placement) in placements.iter().enumerate() {
        lookup
            .entry(PlacementKey::from_placement(placement))
            .or_insert(index);
    }

    lookup
}

/// Binds all matching placement refs owned by one `LightmapInfo` task.
fn bind_lightmap_info(
    info: &LightmapInfoRecord,
    context: &InfoContext<'_, '_>,
    loader: &mut MetadataLoader<'_>,
    state: &mut LightmapState,
) -> Result<(), WorldError> {
    let Some(owner_raw) = context.tree.parent(info.header.raw_task_index) else {
        return Ok(());
    };
    let Some(owner_model) = task_model(&context.mission.raw_tasks[owner_raw], context.catalog)
    else {
        return Ok(());
    };
    let slots = RefSlot::layout_set(
        &owner_raw,
        &owner_model,
        context.mission,
        context.tree,
        loader,
    );
    let key = info.filename.to_ascii_uppercase();
    let Some(group) = context.groups.get(&key) else {
        return Ok(());
    };

    let refs = parse_group_refs(&key, group, context.archive_path)?;
    let slot_dims: Vec<_> = slots
        .iter()
        .map(|slot| {
            loader
                .get(&slot.model)
                .map(|metadata| metadata.dimensions)
                .unwrap_or_default()
        })
        .collect();
    let mapping = align_refs(&slot_dims, &refs);

    for (slot, mapped_ref) in slots.iter().zip(mapping) {
        let Some(ref_index) = mapped_ref else {
            continue;
        };
        let Some(raw_olm) = group.get(&ref_index) else {
            continue;
        };

        bind_ref_slot(info, &key, ref_index, slot, raw_olm, context, state)?;
    }

    Ok(())
}

/// Parses all archive ref page dimensions in sorted ref-index order.
fn parse_group_refs(
    key: &str,
    group: &BTreeMap<u32, &[u8]>,
    archive_path: &str,
) -> Result<Vec<ArchiveRef>, WorldError> {
    let mut refs = Vec::with_capacity(group.len());

    for (&index, raw) in group {
        let input = format!("{archive_path}:{key}_{index:05}.olm");
        let dimensions = PageDimensions::parse_all(raw, &input)?;

        refs.push(ArchiveRef { index, dimensions });
    }

    Ok(refs)
}

/// Binds one ref slot's pages to its placement when the placement qualifies.
fn bind_ref_slot(
    info: &LightmapInfoRecord,
    key: &str,
    ref_index: u32,
    slot: &RefSlot,
    raw_olm: &[u8],
    context: &InfoContext<'_, '_>,
    state: &mut LightmapState,
) -> Result<(), WorldError> {
    let (Some(raw_task), Some(model_instance)) = (slot.task, slot.model_instance) else {
        return Ok(());
    };
    let placement_key = PlacementKey {
        raw_task_index: raw_task,
        model_instance_index: model_instance,
        attachment_path: slot.attachment_path.clone(),
    };
    let Some(&placement_index) = context.placement_by_raw.get(&placement_key) else {
        return Ok(());
    };
    let placement = &context.placements[placement_index];

    if !has_lightmap_sections(context.models.get(placement.mesh_index)) {
        return Ok(());
    }

    let page_texture_indices = state.decode_ref_pages(
        key,
        &info.filename,
        ref_index as usize,
        raw_olm,
        context.archive_path,
    )?;

    state.bindings.insert(
        placement_key,
        ModelLightmapBinding {
            logical_name: info.filename.clone(),
            ref_index,
            page_texture_indices,
        },
    );

    Ok(())
}

/// Reports whether a model carries any format-3 lightmap page selector.
fn has_lightmap_sections(model: Option<&ModelMesh>) -> bool {
    model.is_some_and(|model| {
        model
            .sections
            .iter()
            .any(|section| section.lightmap_page.is_some())
    })
}

/// Collects archive `.olm` payloads keyed by upper-case stem and ref index.
fn collect_olm_groups<'a>(
    archive: &'a ResourceArchive<'a>,
) -> HashMap<String, BTreeMap<u32, &'a [u8]>> {
    let mut groups: HashMap<String, BTreeMap<u32, &'a [u8]>> = HashMap::new();

    for entry in archive.entries() {
        let name = entry.name().rsplit(['/', '\\']).next().unwrap_or_default();

        if !name.to_ascii_lowercase().ends_with(".olm") {
            continue;
        }

        let Some((stem, suffix)) = name.rsplit_once('_') else {
            continue;
        };
        let Some(index_text) = suffix.get(..suffix.len().saturating_sub(4)) else {
            continue;
        };
        let Ok(index) = index_text.parse::<u32>() else {
            continue;
        };

        groups
            .entry(stem.to_ascii_uppercase())
            .or_default()
            .insert(index, entry.value().raw_bytes());
    }

    groups
}

#[cfg(test)]
mod tests {
    use super::olm::{
        OLM_HEADER_SIZE, OLM_MAGIC, OLM_PAGE_HEIGHT_OFFSET, OLM_PAGE_RECORD_SIZE,
        OLM_PAGE_WIDTH_OFFSET, OlmPage,
    };
    use super::*;
    use crate::texture::Rgba8;
    use igix_mission::RawTask;
    use igix_qvm::Value;

    fn olm_bytes(count: usize, pages: &[(u16, u16, &[u8])]) -> Vec<u8> {
        let mut bytes = vec![0_u8; OLM_HEADER_SIZE + count * OLM_PAGE_RECORD_SIZE];
        bytes[0..4].copy_from_slice(&OLM_MAGIC.to_le_bytes());
        bytes[44..48].copy_from_slice(&(count as u32).to_le_bytes());

        for (index, (width, height, _)) in pages.iter().enumerate() {
            let record = OLM_HEADER_SIZE + index * OLM_PAGE_RECORD_SIZE;
            bytes[record + OLM_PAGE_WIDTH_OFFSET..record + OLM_PAGE_WIDTH_OFFSET + 2]
                .copy_from_slice(&width.to_le_bytes());
            bytes[record + OLM_PAGE_HEIGHT_OFFSET..record + OLM_PAGE_HEIGHT_OFFSET + 2]
                .copy_from_slice(&height.to_le_bytes());
        }

        for (_, _, pixels) in pages {
            bytes.extend_from_slice(pixels);
        }

        bytes
    }

    #[test]
    fn olm_parser_reads_multiple_pages_and_bgra_channel_order() {
        let first = [10, 20, 30, 255, 40, 50, 60, 255];
        let second = [70, 80, 90, 255];
        let raw = olm_bytes(2, &[(2, 1, &first), (1, 1, &second)]);
        let pages = OlmPage::parse_all(&raw, "test.olm").expect("pages");

        assert_eq!(pages.len(), 2);
        assert_eq!((pages[0].width, pages[0].height), (2, 1));
        assert_eq!((pages[1].width, pages[1].height), (1, 1));
        assert_eq!(pages[0].pixels, &first);
        assert_eq!(pages[1].pixels, &second);

        let texture = SceneTexture::from_olm_page("obj00001", 2, 0, &pages[0]);

        assert_eq!(texture.width, 2);
        assert_eq!(texture.height, 1);
        assert_eq!(texture.pixels[0], Rgba8::opaque(30, 20, 10));
        assert_eq!(texture.name, "obj00001_00002/page0");
    }

    #[test]
    fn olm_parser_rejects_bad_magic_truncation_and_trailing_bytes() {
        let mut bad_magic = olm_bytes(1, &[(1, 1, &[1, 2, 3, 4])]);
        bad_magic[0] = 0;
        assert!(OlmPage::parse_all(&bad_magic, "magic.olm").is_err());

        let valid = olm_bytes(1, &[(1, 1, &[1, 2, 3, 4])]);
        assert!(OlmPage::parse_all(&valid[..valid.len() - 1], "short.olm").is_err());

        let mut trailing = valid.clone();
        trailing.push(0);
        assert!(OlmPage::parse_all(&trailing, "trailing.olm").is_err());
    }

    #[test]
    fn task_tree_links_nested_unit_arguments_to_their_parent() {
        let leaf = RawTask {
            script: "test.qvm".to_owned(),
            pc: 0,
            task_id: -1,
            type_name: "EditRigidObj".to_owned(),
            script_name: String::new(),
            arguments: Vec::new(),
        };
        let info = RawTask {
            type_name: "LightmapInfo".to_owned(),
            ..leaf.clone()
        };
        let building = RawTask {
            type_name: "Building".to_owned(),
            arguments: vec![Value::Unit, Value::Unit],
            ..leaf.clone()
        };
        let tree = TaskTree::build(&[leaf, info, building]);

        assert_eq!(tree.parent(0), Some(2));
        assert_eq!(tree.parent(1), Some(2));
        assert_eq!(tree.parent(2), None);
    }
}
