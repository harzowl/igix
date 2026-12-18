//! Opt-in retail-corpus tests for standalone LOOP `.tex` files.

use igix_formats_loop::{
    LegacyTexture, LoopTexture, TerrainAtlas, Texture11, TextureData, TextureFormat,
};
use igix_test_support::CorpusFiles;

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

fn check_texture(texture: &Texture11<'_>, label: &str) {
    check_image(texture.data(), label);
}

fn parse_atlas(bytes: &[u8]) -> TerrainAtlas<'_> {
    match LoopTexture::parse(bytes).expect("parse terrain atlas") {
        LoopTexture::Terrain { atlas } => atlas,
        _ => panic!("expected terrain atlas"),
    }
}

fn parse_v11(bytes: &[u8]) -> Texture11<'_> {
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

    assert_eq!(sky_one.data().format(), TextureFormat::Argb8888);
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
