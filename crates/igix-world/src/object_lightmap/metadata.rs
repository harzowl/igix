//! MEF metadata lookup and `.olm` dimension validation for lightmap refs.

use std::collections::{BTreeMap, HashMap};

use igix_assets::ResourceStore;
use igix_formats_mef::{MefChunkKind, MefModel};

use crate::error::WorldError;
use crate::model::MtpCatalog;

use super::olm::parse_olm_page_sizes;
use super::tree::RefSlot;

/// Parsed metadata needed from one model's MEF chunks.
#[derive(Debug, Clone)]
pub(super) struct ModelMetadata {
    /// LTMP page dimensions in page order.
    pub(super) dimensions: Vec<(u32, u32)>,

    /// ATTA child model names in record order.
    pub(super) attachments: Vec<String>,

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
}

impl<'a> MetadataLoader<'a> {
    /// Creates an empty metadata cache over the world resource store.
    pub(super) fn new(store: &'a ResourceStore, catalog: &'a MtpCatalog) -> Self {
        Self {
            store,
            catalog,
            cache: HashMap::new(),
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

                        (width, height)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let attachments = parsed
            .chunk(MefChunkKind::Atta)
            .map(|chunk| {
                chunk
                    .payload()
                    .as_chunks::<68>()
                    .0
                    .iter()
                    .filter_map(attachment_name)
                    .collect()
            })
            .unwrap_or_default();
        let has_portals = parsed
            .chunk(MefChunkKind::Port)
            .is_some_and(|chunk| !chunk.payload().is_empty());

        Some(ModelMetadata {
            dimensions,
            attachments,
            has_portals,
        })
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

/// Decodes one 16-byte ATTA child model name when non-empty.
fn attachment_name(record: &[u8; 68]) -> Option<String> {
    let name_bytes = record.get(..16)?;
    let end = name_bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name_bytes.len());
    let name = String::from_utf8_lossy(&name_bytes[..end]);

    (!name.is_empty()).then(|| name.to_ascii_uppercase())
}

/// Increments the last ASCII character of a model stem for the next LOD.
fn next_lod_name(model: &str) -> Option<String> {
    let mut bytes = model.as_bytes().to_vec();
    let last = bytes.last_mut()?;
    let next = last.checked_add(1)?;

    *last = next;

    String::from_utf8(bytes).ok()
}

/// Checks one predicted ref sequence against the archive files' page dimensions.
pub(super) fn validate_group(
    slots: &[RefSlot],
    group: &BTreeMap<u32, &[u8]>,
    loader: &mut MetadataLoader<'_>,
    archive_path: &str,
) -> Result<bool, WorldError> {
    if group.keys().any(|index| *index as usize >= slots.len()) {
        return Ok(false);
    }

    for (&ref_index, raw) in group {
        let slot = &slots[ref_index as usize];
        let Some(metadata) = loader.get(&slot.model) else {
            return Ok(false);
        };
        let pages = parse_olm_page_sizes(raw, &format!("{archive_path}:{ref_index}"))?;

        if pages != metadata.dimensions {
            return Ok(false);
        }
    }

    Ok(true)
}
