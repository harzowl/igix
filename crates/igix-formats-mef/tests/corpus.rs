//! Opt-in retail-corpus tests for MEF geometry in mission model archives.

use igix_formats_ilff::{ArchiveEntry, ResourceArchive};
use igix_formats_mef::{MefChunkKind, MefFormat, MefModel};
use igix_test_support::corpus_root;

#[derive(Default)]
struct ArchiveGeometry {
    models: usize,
    rigid_models: usize,
    skinned_models: usize,
    secondary_uv_models: usize,
    empty_models: usize,
    untextured_sections: usize,
    collision_models: usize,
    collision_parts: usize,
    collision_triangles: usize,
}

/// Parses one archive entry and accumulates its model geometry statistics.
fn accumulate_model(geometry: &mut ArchiveGeometry, entry: &ArchiveEntry<'_>) {
    let body = entry
        .value()
        .as_body()
        .unwrap_or_else(|| panic!("{} is not a BODY", entry.name()));
    let model = MefModel::parse(body).unwrap_or_else(|error| panic!("{}: {error}", entry.name()));

    geometry.models += 1;

    let collision_parts = model.collision_parts();

    if !collision_parts.is_empty() {
        geometry.collision_models += 1;
    }

    geometry.collision_parts += collision_parts.len();
    geometry.collision_triangles += collision_parts
        .iter()
        .map(|part| part.triangles.len())
        .sum::<usize>();

    match model.mesh().format() {
        MefFormat::FormatCompact => geometry.rigid_models += 1,
        MefFormat::FormatDefault => geometry.skinned_models += 1,
        MefFormat::FormatExtended => geometry.secondary_uv_models += 1,
    }

    if model.vertices().is_empty() {
        geometry.empty_models += 1;
    }

    for section in model.sections() {
        if section.texture_slot().is_none() {
            geometry.untextured_sections += 1;
        }
    }

    assert!(
        model
            .chunk(MefChunkKind::Mesh)
            .expect("mesh")
            .logical_tag()
            .matches(b"MESH")
    );
}

fn scan_archive(relative_path: &str) -> ArchiveGeometry {
    let root = corpus_root();
    let bytes = std::fs::read(root.join(relative_path)).expect("read model archive");
    let archive = ResourceArchive::parse(&bytes).expect("valid model archive");
    let mut geometry = ArchiveGeometry::default();

    for entry in archive.entries() {
        accumulate_model(&mut geometry, entry);
    }

    geometry
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn mission_model_archives_match_measured_geometry_distribution() {
    let level1 = scan_archive("missions/location0/level1/models/level1.res");
    let location0 = scan_archive("missions/location0/common/models/location0.res");

    assert_eq!(level1.models, 415);
    assert_eq!(level1.secondary_uv_models, 344);
    assert_eq!(level1.rigid_models, 46);
    assert_eq!(level1.skinned_models, 25);

    assert_eq!(location0.models, 189);
    assert_eq!(location0.secondary_uv_models, 11);
    assert_eq!(location0.rigid_models, 177);
    assert_eq!(location0.skinned_models, 1);

    assert_eq!(level1.empty_models + location0.empty_models, 10);
    assert!(level1.collision_models > 0);
    assert!(level1.collision_parts > level1.collision_models);
    assert!(level1.collision_triangles > 0);
    assert_eq!(
        level1.untextured_sections + location0.untextured_sections,
        4
    );
}
