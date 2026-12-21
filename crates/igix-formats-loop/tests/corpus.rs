//! Opt-in retail-corpus tests for standalone LOOP `.tex` files.

use igix_formats_ilff::ResourceArchive;
use igix_formats_loop::{
    LegacyTexture, LoopTexture, SpriteContainer, TerrainAtlas, TextureData, TextureDataView,
    TextureFormat, TextureModern,
};
use igix_test_support::{CorpusFiles, corpus_read};

fn check_image(data: &TextureData<'_>, label: &str) {
    assert_eq!(data.width(), 64, "{label}");
    assert_eq!(data.height(), 64, "{label}");
    assert_eq!(data.decode_pixels().len(), 64 * 64, "{label}");
}

fn check_legacy(texture: &LegacyTexture<'_>, label: &str) {
    check_image(texture.data(), label);
}

fn check_terrain(atlas: &TerrainAtlas<'_>, label: &str) {
    let count = atlas.blocks().len();

    assert!(count == 18 || count == 12, "{label}: {count} blocks");

    for block in atlas.blocks() {
        assert_eq!(block.data().width(), 128, "{label}");
        assert_eq!(block.data().height(), 128, "{label}");
        assert_eq!(block.data().format(), TextureFormat::Rgb555, "{label}");
        assert_eq!(block.data().decode_pixels().len(), 128 * 128, "{label}");
    }

    assert!(!atlas.trailer().is_empty(), "{label}");
}

fn check_texture(texture: &TextureModern<'_>, label: &str) {
    check_image(texture.data(), label);
}

fn parse_atlas(bytes: &[u8]) -> TerrainAtlas<'_> {
    match LoopTexture::parse(bytes).expect("parse terrain atlas") {
        LoopTexture::Terrain { atlas } => atlas,
        _ => panic!("expected terrain atlas"),
    }
}

fn parse_v11(bytes: &[u8]) -> TextureModern<'_> {
    match LoopTexture::parse(bytes).expect("parse v11 texture") {
        LoopTexture::Texture { texture } => texture,
        _ => panic!("expected v11 texture"),
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn parses_all_standalone_retail_tex_files() {
    let corpus = CorpusFiles::with_extension("tex");
    let mut legacy = 0_usize;
    let mut terrain = 0_usize;
    let mut textures = 0_usize;

    for path in corpus.files() {
        let label = corpus.relative(path);
        let bytes = std::fs::read(path).expect("read texture");
        let texture = LoopTexture::parse(&bytes).unwrap_or_else(|error| panic!("{label}: {error}"));

        match texture {
            LoopTexture::Legacy { texture } => {
                check_legacy(&texture, &label);
                legacy += 1;
            }
            LoopTexture::Terrain { atlas } => {
                check_terrain(&atlas, &label);
                terrain += 1;
            }
            LoopTexture::Texture { texture } => {
                check_texture(&texture, &label);
                textures += 1;
            }
        }
    }

    assert_eq!(legacy, 10);
    assert_eq!(terrain, 14);
    assert_eq!(textures, 2);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_terrain_and_sky_layers_match_measured_shape() {
    let corpus = CorpusFiles::with_extension("tex");
    let terrain_bytes = std::fs::read(
        corpus
            .root()
            .join("missions/location0/level1/terrain/terrain.tex"),
    )
    .expect("read terrain atlas");
    let atlas = parse_atlas(&terrain_bytes);

    assert_eq!(atlas.blocks().len(), 18);

    let sky_one_bytes = std::fs::read(
        corpus
            .root()
            .join("missions/location0/common/textures/sky_layer1.tex"),
    )
    .expect("read sky layer 1");
    let sky_one = parse_v11(&sky_one_bytes);

    assert_eq!(sky_one.data().format(), TextureFormat::ArgbOpaque);
    assert_eq!(sky_one.data().pixels().len(), 16_384);

    let sky_two_bytes = std::fs::read(
        corpus
            .root()
            .join("missions/location0/common/textures/sky_layer2.tex"),
    )
    .expect("read sky layer 2");
    let sky_two = parse_v11(&sky_two_bytes);

    assert_eq!(sky_two.data().format(), TextureFormat::Rgb555);
    assert_eq!(sky_two.data().pixels().len(), 8_192);
}

fn sprite_entry<'a>(
    entries: &'a [igix_formats_ilff::ArchiveEntry<'a>],
    suffix: &str,
) -> SpriteContainer<'a> {
    let entry = entries
        .iter()
        .find(|entry| entry.name().ends_with(suffix))
        .unwrap_or_else(|| panic!("missing sprite {suffix}"));
    let body = entry.value().as_body().expect("sprite body");

    SpriteContainer::parse(body).unwrap_or_else(|error| panic!("{suffix}: {error}"))
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn common_sprite_archive_matches_measured_frames_and_formats() {
    let bytes = corpus_read("common/sprites/sprites.res");
    let archive = ResourceArchive::parse(&bytes).expect("parse sprites archive");
    let entries = archive.entries();

    assert_eq!(entries.len(), 16);

    let expected = [
        ("smoke1.spr", 1, 128, 128, TextureFormat::ArgbOpaque),
        ("smoke2.spr", 1, 128, 128, TextureFormat::Rgb555),
        ("fireball.spr", 1, 32, 32, TextureFormat::Rgb555),
        ("blood1.spr", 7, 32, 32, TextureFormat::ArgbOpaque),
        ("blood2.spr", 1, 8, 8, TextureFormat::ArgbOpaque),
        ("concrete1.spr", 1, 8, 8, TextureFormat::ArgbOpaque),
        ("concrete2.spr", 1, 8, 8, TextureFormat::ArgbOpaque),
        ("alarmlight.spr", 1, 16, 16, TextureFormat::ArgbOpaque),
        ("filter_linje.spr", 1, 1, 16, TextureFormat::ArgbOpaque),
    ];

    for entry in entries {
        let body = entry.value().as_body().expect("sprite body");
        let container = SpriteContainer::parse(body)
            .unwrap_or_else(|error| panic!("{}: {error}", entry.name()));

        for frame in container.frames() {
            assert_eq!(
                frame.data().decode_pixels().len(),
                usize::from(frame.data().width()) * usize::from(frame.data().height())
            );
        }
    }

    for (suffix, frames, width, height, format) in expected {
        let container = sprite_entry(entries, suffix);

        assert_eq!(container.frames().len(), frames, "{suffix}");

        for frame in container.frames() {
            assert_eq!(frame.data().width(), width, "{suffix}");
            assert_eq!(frame.data().height(), height, "{suffix}");
            assert_eq!(frame.data().format(), format, "{suffix}");
            assert_eq!(frame.uv_rect(), igix_formats_loop::SpriteUvRect::FULL);
        }
    }
}
