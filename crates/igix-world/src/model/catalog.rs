//! MTP package loading into a first-wins model-to-texture catalog.

use std::collections::{HashMap, HashSet};

use igix_assets::ResourceStore;
use igix_formats_mtp::MtpPackage;

use crate::error::WorldError;

/// First-wins model texture mapping plus every model name present in the packages.
pub(crate) struct MtpCatalog {
    /// Ordered texture names keyed by upper-case model or instance name.
    textures: HashMap<String, Vec<String>>,

    /// Upper-case VNAM instance and MODS model names from both packages.
    names: HashSet<String>,
}

impl MtpCatalog {
    /// Returns the ordered texture names mapped for one model stem.
    pub(crate) fn textures_for(&self, name: &str) -> Option<&[String]> {
        self.textures
            .get(&name.to_ascii_uppercase())
            .map(Vec::as_slice)
    }

    /// Reports whether either MTP package names a model stem.
    pub(crate) fn contains_name(&self, name: &str) -> bool {
        self.names.contains(&name.to_ascii_uppercase())
    }

    /// Reports whether one model stem resolves directly or through a legacy `s` alias.
    pub(crate) fn has_model_mapping(&self, name: &str) -> bool {
        self.textures_for(name).is_some()
            || name
                .strip_prefix('s')
                .filter(|alias| !alias.is_empty())
                .and_then(|alias| self.textures_for(alias))
                .is_some()
    }
}

impl MtpCatalog {
    /// Loads both MTP packages into one first-wins model-to-texture map.
    pub(crate) fn load(
        store: &ResourceStore,
        level_path: &str,
        level_package: &str,
        common_path: &str,
        common_package: &str,
    ) -> Result<Self, WorldError> {
        let mut catalog = Self {
            textures: HashMap::new(),
            names: HashSet::new(),
        };
        let level_mtp = format!("{level_path}/{level_package}.mtp");
        let common_mtp = format!("{common_path}/{common_package}.mtp");

        load_one_mtp(store, &level_mtp, &mut catalog)?;
        load_one_mtp(store, &common_mtp, &mut catalog)?;

        Ok(catalog)
    }
}

/// Parses one MTP file and inserts entries without overriding earlier packages.
fn load_one_mtp(
    store: &ResourceStore,
    path: &str,
    catalog: &mut MtpCatalog,
) -> Result<(), WorldError> {
    let bytes = store
        .read_loose(path)
        .map_err(|error| WorldError::from_asset(&error))?;
    let package = MtpPackage::parse(&bytes).map_err(|error| WorldError::from_mtp(path, &error))?;

    for name in package.instance_names().iter().chain(package.model_names()) {
        catalog.names.insert(name.to_ascii_uppercase());
    }

    for mapping in package.models() {
        let textures: Vec<String> = mapping
            .texture_names()
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        catalog
            .textures
            .entry(mapping.instance_name().to_ascii_uppercase())
            .or_insert_with(|| textures.clone());
        catalog
            .textures
            .entry(mapping.model_name().to_ascii_uppercase())
            .or_insert(textures);
    }

    Ok(())
}
