//! MEF metadata lookup and `.olm` dimension validation for lightmap refs.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_formats_mef::{MefChunkKind, MefModel};
use igix_mission::MagicObjectDefinition;
use igix_qvm::Value;

use crate::model::MtpCatalog;

use super::olm::PageDimensions;

/// One `ATTA` attachment model name paired with its record index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct IndexedAttachment {
    /// Original attachment record position in the owning model's chunk.
    pub(super) record_index: usize,

    /// Upper-case attachment model stem resolved from the record name.
    pub(super) model_name: String,
}

/// Parsed metadata needed from one model's MEF chunks.
#[derive(Debug, Clone)]
pub(super) struct ModelMetadata {
    /// LTMP page dimensions in page order.
    pub(super) dimensions: Vec<PageDimensions>,

    /// ATTA child model names paired with their original record indices.
    pub(super) attachments: Vec<IndexedAttachment>,

    /// Whether the model carries a non-empty portal chunk.
    pub(super) has_portals: bool,
}

/// Caches model metadata and resolves the VNAM last-character LOD chain.
pub(super) struct MetadataLoader<'a> {
    /// Mounted model/texture archives.
    store: &'a ResourceStore,

    /// MTP-package name set used for LOD-chain and task-model checks.
    catalog: &'a MtpCatalog,

    /// Cache keyed by upper-case model stem.
    cache: HashMap<String, Option<ModelMetadata>>,

    /// Model-bearing AI stationary gun parameter children keyed by model stem.
    magic_children: HashMap<String, Vec<String>>,
}

impl<'a> MetadataLoader<'a> {
    /// Creates an empty metadata cache over the world resource store.
    pub(super) fn new(
        store: &'a ResourceStore,
        catalog: &'a MtpCatalog,
        magic_objects: &[MagicObjectDefinition],
    ) -> Self {
        Self {
            store,
            catalog,
            cache: HashMap::new(),
            magic_children: build_magic_children(magic_objects),
        }
    }

    /// Returns the MTP catalog used for LOD-chain and task-model checks.
    pub(super) fn catalog(&self) -> &'a MtpCatalog {
        self.catalog
    }

    /// Loads and caches one model's lightmap/attachment metadata.
    pub(super) fn get(&mut self, model: &str) -> Option<ModelMetadata> {
        let key = model.to_ascii_uppercase();

        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }

        let metadata = self.read_metadata(&key);

        self.cache.insert(key, metadata.clone());

        metadata
    }

    /// Reads one MEF's LTMP page sizes, ATTA names and portal presence.
    fn read_metadata(&self, model: &str) -> Option<ModelMetadata> {
        let bytes = self
            .store
            .read_archive(&format!("LOCAL:models/{model}.mef"))
            .ok()?;
        let parsed = MefModel::parse(&bytes).ok()?;
        let dimensions = parsed
            .chunk(MefChunkKind::Ltmp)
            .map(|chunk| {
                chunk
                    .payload()
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|record| {
                        let width = u32::from(u16::from_le_bytes([record[0], record[1]]));
                        let height = u32::from(u16::from_le_bytes([record[2], record[3]]));

                        PageDimensions::new(width, height)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let attachments = parsed
            .attachments()
            .iter()
            .enumerate()
            .filter_map(|(index, attachment)| {
                let name = attachment.name.trim();

                (!name.is_empty()).then(|| IndexedAttachment {
                    record_index: index,
                    model_name: name.to_ascii_uppercase(),
                })
            })
            .collect();
        let has_portals = parsed
            .chunk(MefChunkKind::Port)
            .is_some_and(|chunk| !chunk.payload().is_empty());

        Some(ModelMetadata {
            dimensions,
            attachments,
            has_portals,
        })
    }

    /// Returns model-bearing AI stationary gun parameter children for a model.
    pub(super) fn magic_children(&self, model: &str) -> Vec<String> {
        self.magic_children
            .get(&model.to_ascii_uppercase())
            .cloned()
            .unwrap_or_default()
    }

    /// Resolves the trailing-character LOD chain present in the MTP packages.
    pub(super) fn lod_names(&mut self, model: &str) -> Vec<String> {
        let mut current = model.to_ascii_uppercase();
        let mut names = Vec::new();

        for step in 1..=5 {
            if !self.catalog.contains_name(&current) || self.get(&current).is_none() {
                break;
            }

            names.push(current.clone());

            if step == 5 {
                break;
            }

            let Some(next_name) = next_lod_name(&current) else {
                break;
            };

            current = next_name;
        }

        names
    }
}

/// Collects model-bearing AI stationary gun parameter children by model stem.
fn build_magic_children(definitions: &[MagicObjectDefinition]) -> HashMap<String, Vec<String>> {
    let mut children: HashMap<String, Vec<String>> = HashMap::new();

    for definition in definitions {
        if definition.task_type != "TASKTYPE_AISTATIONARYGUN" {
            continue;
        }

        let Some(Value::String { text }) = definition.parameters.first() else {
            continue;
        };
        let child = text.trim();

        if child.is_empty() {
            continue;
        }

        let key = definition.model_name.trim().to_ascii_uppercase();

        children
            .entry(key)
            .or_default()
            .push(child.to_ascii_uppercase());
    }

    children
}

/// Increments the last ASCII character of a model stem for the next LOD.
fn next_lod_name(model: &str) -> Option<String> {
    let mut bytes = model.as_bytes().to_vec();
    let last = bytes.last_mut()?;
    let next = last.checked_add(1)?;

    *last = next;

    String::from_utf8(bytes).ok()
}
