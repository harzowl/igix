//! Opt-in retail-corpus tests for MTP packages and model/texture mapping.

use igix_formats_ilff::ResourceArchive;
use igix_formats_mtp::{MtpForm, MtpPackage};
use igix_test_support::CorpusFiles;

struct DatMirror {
    models: Vec<(String, Vec<String>)>,
    textures: Vec<String>,
}

fn read_dat_names<'a>(lines: &mut impl Iterator<Item = &'a str>, count: usize) -> Vec<String> {
    let mut names = Vec::with_capacity(count);

    for _ in 0..count {
        names.push(lines.next().expect("dat name").to_owned());
    }

    names
}

fn parse_dat_mapping(text: &str) -> DatMirror {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("***"));
    let count: usize = lines
        .next()
        .expect("dat model count")
        .parse()
        .expect("numeric dat model count");
    let mut models = Vec::with_capacity(count);

    for _ in 0..count {
        let name = lines.next().expect("dat model name").to_owned();
        let texture_count: usize = lines
            .next()
            .expect("dat texture count")
            .parse()
            .expect("numeric dat texture count");
        let textures = read_dat_names(&mut lines, texture_count);

        models.push((name, textures));
    }

    let texture_count: usize = lines
        .next()
        .expect("dat texture-list count")
        .parse()
        .expect("numeric dat texture-list count");
    let textures = read_dat_names(&mut lines, texture_count);

    if let Some(line) = lines.next() {
        assert_eq!(line, "0", "unexpected trailing dat lines");
        assert!(lines.next().is_none(), "unexpected trailing dat lines");
    }

    DatMirror { models, textures }
}

fn archive_has_texture(archive: &ResourceArchive<'_>, name: &str) -> bool {
    let expected = format!("{name}.tex");

    archive.entries().iter().any(|entry| {
        entry
            .name()
            .rsplit('/')
            .next()
            .is_some_and(|file_name| file_name == expected)
    })
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn parses_all_retail_mtp_packages_and_matches_dat_mirrors() {
    let packages = CorpusFiles::with_extension("mtp");
    let mut count = 0_usize;

    for path in packages.files() {
        let label = packages.relative(path);
        let bytes = std::fs::read(path).expect("read corpus MTP");
        let package = MtpPackage::parse(&bytes).unwrap_or_else(|error| panic!("{label}: {error}"));
        let form = MtpForm::parse(&bytes).expect("FORM framing");

        assert!(form.form_type().matches(b"MTP "), "{label}");
        assert_eq!(
            package.models().len(),
            package.instance_names().len(),
            "{label}"
        );

        let dat_path = path.with_extension("dat");
        let dat_text = std::fs::read_to_string(dat_path).expect("read paired dat mirror");
        let expected = parse_dat_mapping(&dat_text);

        assert_eq!(package.models().len(), expected.models.len(), "{label}");
        assert_eq!(
            package.texture_names(),
            expected.textures.as_slice(),
            "{label}"
        );

        for (mapping, (name, textures)) in package.models().iter().zip(expected.models.iter()) {
            assert_eq!(mapping.instance_name(), name, "{label}");
            assert_eq!(
                mapping.texture_names(),
                textures.as_slice(),
                "{label}: {name}"
            );
        }

        count += 1;
    }

    assert_eq!(count, 17);
}

/// Asserts one mission package's model and texture counts and archive texture resolution.
fn assert_mission_package(
    package: &MtpPackage<'_>,
    archive: &ResourceArchive<'_>,
    models: usize,
    textures: usize,
    mtp_rel: &str,
) {
    assert_eq!(package.models().len(), models, "{mtp_rel}");
    assert_eq!(package.texture_names().len(), textures, "{mtp_rel}");

    let mut referenced = 0_usize;

    for name in package.texture_names() {
        assert!(
            archive_has_texture(archive, name),
            "{mtp_rel}: unresolved texture {name}"
        );
        referenced += 1;
    }

    assert_eq!(referenced, textures, "{mtp_rel}");
    assert_model_textures_resolve(package, archive, mtp_rel);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn mission_packages_resolve_expected_models_and_archive_textures() {
    let corpus = CorpusFiles::with_extension("mtp");
    let cases = [
        (
            "missions/location0/level1/level1.mtp",
            415,
            393,
            "missions/location0/level1/textures/level1.res",
        ),
        (
            "missions/location0/common/location0.mtp",
            189,
            274,
            "missions/location0/common/textures/location0.res",
        ),
        ("common/common.mtp", 221, 243, "common/textures/common.res"),
    ];

    for (mtp_rel, models, textures, res_rel) in cases {
        let mtp_bytes = std::fs::read(corpus.root().join(mtp_rel)).expect("read MTP");
        let res_bytes = std::fs::read(corpus.root().join(res_rel)).expect("read texture archive");
        let package = MtpPackage::parse(&mtp_bytes).expect("valid MTP");
        let archive = ResourceArchive::parse(&res_bytes).expect("valid texture archive");

        assert_mission_package(&package, &archive, models, textures, mtp_rel);
    }

    let level1_bytes = std::fs::read(corpus.root().join("missions/location0/level1/level1.mtp"))
        .expect("read level1 MTP");
    let level1 = MtpPackage::parse(&level1_bytes).expect("valid level1 MTP");

    assert_eq!(
        level1.textures_for_model("210_01_1"),
        Some(["207_01_1", "316_04_1"].as_slice())
    );
    assert!(level1.textures_for_model("missing_model").is_none());
}

/// Checks every per-model MTP texture reference resolves in the archive.
fn assert_model_textures_resolve(
    package: &MtpPackage<'_>,
    archive: &ResourceArchive<'_>,
    mtp_rel: &str,
) {
    for mapping in package.models() {
        for name in mapping.texture_names() {
            assert!(
                archive_has_texture(archive, name),
                "{mtp_rel}: {} has unresolved texture {name}",
                mapping.instance_name()
            );
        }
    }
}
