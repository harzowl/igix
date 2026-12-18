//! MTP package loading into a first-wins model-to-texture catalog.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_formats_mtp::MtpPackage;

use crate::error::WorldError;

/// Loads both MTP packages into one first-wins model-to-texture map.
pub(crate) fn load_mtp_catalog(
    store: &ResourceStore,
    level_path: &str,
    level_package: &str,
    common_path: &str,
    common_package: &str,
) -> Result<HashMap<String, Vec<String>>, WorldError> {
    let mut catalog = HashMap::new();
    let level_mtp = format!("{level_path}/{level_package}.mtp");
    let common_mtp = format!("{common_path}/{common_package}.mtp");

    load_one_mtp(store, &level_mtp, &mut catalog)?;
    load_one_mtp(store, &common_mtp, &mut catalog)?;

    Ok(catalog)
}

/// Parses one MTP file and inserts entries without overriding earlier packages.
fn load_one_mtp(
    store: &ResourceStore,
    path: &str,
    catalog: &mut HashMap<String, Vec<String>>,
) -> Result<(), WorldError> {
    let bytes = store
        .read_loose(path)
        .map_err(|error| WorldError::from_asset(&error))?;
    let package = MtpPackage::parse(&bytes).map_err(|error| WorldError::from_mtp(path, &error))?;

    for mapping in package.models() {
        let textures: Vec<String> = mapping
            .texture_names()
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        catalog
            .entry(mapping.instance_name().to_ascii_uppercase())
            .or_insert_with(|| textures.clone());
        catalog
            .entry(mapping.model_name().to_ascii_uppercase())
            .or_insert(textures);
    }

    Ok(())
}
