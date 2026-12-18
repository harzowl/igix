//! Synthetic file-format builders for the world fixture data root.

use std::fs;

use igix_assets::DataRoot;
use igix_test_support::{build_ilff_archive, build_ilff_container};
use tempfile::TempDir;

pub const MODEL_PATH: &str = "missions/location0/level1/models/level1.res";
pub const TEXTURE_PATH: &str = "missions/location0/level1/textures/level1.res";
pub const COMMON_MODEL_PATH: &str = "missions/location0/common/models/location0.res";
pub const COMMON_TEXTURE_PATH: &str = "missions/location0/common/textures/location0.res";
pub const SKY_TEXTURE_PATH: &str = "missions/location0/common/textures/sky_layer1.tex";

fn put16(target: &mut [u8], offset: usize, value: u16) {
    target[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put32(target: &mut [u8], offset: usize, value: u32) {
    target[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_f32(target: &mut [u8], offset: usize, value: f32) {
    put32(target, offset, value.to_bits());
}

fn put_be32(target: &mut Vec<u8>, value: u32) {
    target.extend_from_slice(&value.to_be_bytes());
}

fn mef_container(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let reversed: Vec<[u8; 4]> = chunks
        .iter()
        .map(|(tag, _)| {
            let mut storage = **tag;

            storage.reverse();

            storage
        })
        .collect();
    let mut entries = Vec::with_capacity(chunks.len());

    for (index, (_, payload)) in chunks.iter().enumerate() {
        entries.push((&reversed[index], *payload));
    }

    build_ilff_container(4, b"OCEM", &entries)
}

fn mesh_block(format: u32, triangles: u32, vertices: u32, payload_size: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 0x9c];

    put_f32(&mut raw, 0, 0.1);
    put32(&mut raw, 0x20, format);
    put32(&mut raw, 0x60, triangles);
    put32(&mut raw, 0x64, vertices);
    put32(&mut raw, 0x68, payload_size);

    raw
}

fn rigid_counts(triangles: u32, sections: u32, vertices: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 48];

    for (offset, value) in [(0, 4), (4, triangles), (8, sections), (12, vertices)] {
        put32(&mut raw, offset, value);
    }

    raw
}

fn vertex_record(values: &[f32]) -> Vec<u8> {
    let mut raw = vec![0_u8; 32];

    for (index, value) in values.iter().enumerate() {
        put_f32(&mut raw, index * 4, *value);
    }

    raw
}

fn rend_section(descriptor: (u16, u16, u16, u16)) -> Vec<u8> {
    let (slot, base, count, next) = descriptor;
    let mut raw = vec![0_u8; 0x1c];

    raw[0] = 0xaa;
    put16(&mut raw, 0x0c, 3);
    put16(&mut raw, 0x0e, next);
    put16(&mut raw, 0x10, slot);
    put16(&mut raw, 0x12, base);
    put16(&mut raw, 0x14, count);

    for index in [0_u16, 1, 2] {
        raw.extend_from_slice(&index.to_le_bytes());
    }

    raw
}

pub fn rigid_model_bytes() -> Vec<u8> {
    let mut vrtx = Vec::new();
    let rows: [[f32; 8]; 6] = [
        [4096.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        [4096.0, 4096.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0],
        [0.0, 4096.0, 0.0, 1.0, 0.0, 0.0, 0.5, 0.5],
        [0.0, 0.0, 4096.0, 1.0, 0.0, 0.0, 0.25, 0.75],
        [4096.0, 4096.0, 4096.0, 1.0, 0.0, 0.0, 1.0, 1.0],
    ];

    for row in rows {
        vrtx.extend_from_slice(&vertex_record(&row));
    }

    let mut rend = rend_section((0, 0, 3, 6));

    rend.extend_from_slice(&rend_section((u16::MAX, 3, 3, u16::MAX)));

    let rd3d = rigid_counts(2, 2, 6);
    let total = (vrtx.len() + rend.len() + rd3d.len()) as u32;
    let mesh = mesh_block(0, 2, 6, total);

    mef_container(&[
        (b"ATTA", &[1, 2, 3]),
        (b"MESH", &mesh),
        (b"RD3D", &rd3d),
        (b"REND", &rend),
        (b"VRTX", &vrtx),
    ])
}

pub fn skinned_empty_model_bytes() -> Vec<u8> {
    let mut rd3d = vec![0_u8; 56];

    put32(&mut rd3d, 0, 4);

    let mesh = mesh_block(1, 0, 0, 56);

    mef_container(&[
        (b"MESH", &mesh),
        (b"RD3D", &rd3d),
        (b"REND", &[]),
        (b"VRTX", &[]),
    ])
}

fn texture_header(format: u32, width: u16, height: u16, texel_bytes: u16) -> Vec<u8> {
    let mut raw = vec![0_u8; 32];

    raw[0..4].copy_from_slice(b"LOOP");

    for (offset, value) in [(4, 11), (8, format)] {
        put32(&mut raw, offset, value);
    }

    for (offset, value) in [
        (20, 5),
        (22, width),
        (24, height),
        (26, width),
        (28, height),
        (30, texel_bytes),
    ] {
        put16(&mut raw, offset, value);
    }

    raw
}

fn loop_v11_rgb555(width: u16, height: u16) -> Vec<u8> {
    let mut raw = texture_header(2, width, height, 2);
    let texels = usize::from(width) * usize::from(height);

    for _ in 0..texels {
        raw.extend_from_slice(&0x7c00_u16.to_le_bytes());
    }

    raw
}

fn loop_v11_argb(width: u16, height: u16, pixel: [u8; 4]) -> Vec<u8> {
    let mut raw = texture_header(3, width, height, 4);
    let texels = usize::from(width) * usize::from(height);

    for _ in 0..texels {
        raw.extend_from_slice(&pixel);
    }

    raw
}

fn terrain_atlas_bytes() -> Vec<u8> {
    let mut raw = vec![0_u8; 0x5c];

    raw[0..4].copy_from_slice(b"LOOP");

    for (offset, value) in [
        (4, 9_u32),
        (0x1c, 0x5c),
        (0x20, 1),
        (0x28, 2),
        (0x2c, 2),
        (0x30, 2),
        (0x34, 0x54),
        (0x38, 2),
    ] {
        put32(&mut raw, offset, value);
    }

    for (offset, value) in [(0x3c, 4_u16), (0x3e, 2), (0x40, 2)] {
        put16(&mut raw, offset, value);
    }

    for index in 0..4 {
        let offset = 0x54 + index * 2;

        raw[offset..offset + 2].copy_from_slice(&0x03e0_u16.to_le_bytes());
    }

    raw
}

fn counted_names(entries: &[&str]) -> Vec<u8> {
    let mut out = (entries.len() as u32).to_le_bytes().to_vec();

    for entry in entries {
        out.extend_from_slice(entry.as_bytes());
        out.push(0);
    }

    out
}

fn vnam_payload(name: &str) -> Vec<u8> {
    let mut out = 1_u32.to_le_bytes().to_vec();

    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    out.push(0);

    out
}

fn inst_payload(count: u32) -> Vec<u8> {
    let mut out = 0_u32.to_le_bytes().to_vec();

    out.extend_from_slice(&count.to_le_bytes());

    for index in 0..count {
        out.extend_from_slice(&index.to_le_bytes());
    }

    out
}

fn gtt_payload(count: u32) -> Vec<u8> {
    let mut out = count.to_le_bytes().to_vec();

    for index in 0..count {
        out.extend_from_slice(&(index as i32).to_le_bytes());
        out.extend_from_slice(&(-1_i32).to_le_bytes());
    }

    out
}

fn form_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(tag);
    put_be32(out, payload.len() as u32);
    out.extend_from_slice(payload);

    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

pub fn mtp_bytes(model: &str, textures: &[&str]) -> Vec<u8> {
    let mut body = Vec::new();
    let count = textures.len() as u32;

    form_chunk(&mut body, b"MODS", &counted_names(&[model]));
    form_chunk(&mut body, b"VNAM", &vnam_payload(model));
    form_chunk(&mut body, b"INST", &inst_payload(count));
    form_chunk(&mut body, b"TEXF", &counted_names(textures));
    form_chunk(&mut body, b"GTT ", &gtt_payload(count));

    let mut raw = b"FORM".to_vec();

    put_be32(&mut raw, (body.len() + 4) as u32);
    raw.extend_from_slice(b"MTP ");
    raw.extend_from_slice(&body);

    raw
}

fn ctr_bytes() -> Vec<u8> {
    vec![0_u8; 64]
}

fn pack_terrain_vertex(x: i8, y: i8, z: i8, selector_a: u8, selector_b: u8) -> u32 {
    let parts = [
        (i16::from(x) + 24) as u32,
        (i16::from(y) + 24) as u32,
        (i16::from(z) + 24) as u32,
    ];

    (parts[0] << 26)
        | (parts[1] << 20)
        | (parts[2] << 14)
        | (u32::from(selector_b) << 8)
        | (u32::from(selector_a) << 6)
}

fn cmd_bytes() -> Vec<u8> {
    let mut raw = Vec::new();

    for value in [1_i16, 4, 3, 0] {
        raw.extend_from_slice(&value.to_le_bytes());
    }

    raw.extend_from_slice(&u32::from_le_bytes([0, 1, 2, 0xe0]).to_le_bytes());

    for vertex in [
        pack_terrain_vertex(0, 0, 0, 0, 0),
        pack_terrain_vertex(1, 0, 0, 0, 0),
        pack_terrain_vertex(0, 1, 0, 1, 2),
    ] {
        raw.extend_from_slice(&vertex.to_le_bytes());
    }

    raw
}

fn bit_grid_bytes() -> Vec<u8> {
    let mut raw = vec![0_u8; 0xc00];

    put32(&mut raw, 2 * 12 + 8, 32);
    raw.extend_from_slice(&[0xff; 128]);

    raw
}

fn height_grid_bytes() -> Vec<u8> {
    let mut raw = vec![0_u8; 0xc00];

    put32(&mut raw, 8, 32);
    raw.extend_from_slice(&[0x40; 33 * 33]);

    raw
}

fn lightmap_file_bytes() -> Vec<u8> {
    let mut raw = 16_u32.to_le_bytes().to_vec();

    raw.extend_from_slice(&[1; 16 * 16]);

    raw
}

pub fn default_files() -> Vec<(String, Vec<u8>)> {
    let model = rigid_model_bytes();
    let texture = loop_v11_rgb555(2, 2);
    let model_archive = build_ilff_archive(&[("LOCAL:models/prop.mef", b"BODY", &model)]);
    let texture_archive = build_ilff_archive(&[("LOCAL:textures/tex_a.tex", b"BODY", &texture)]);
    let level_mtp = mtp_bytes("prop", &["tex_a"]);
    let common_mtp = mtp_bytes("prop", &["tex_missing"]);
    let sky_texture = loop_v11_argb(1, 1, [10, 20, 30, 128]);
    let mut files = Vec::new();

    for (path, bytes) in [
        (MODEL_PATH, model_archive),
        (TEXTURE_PATH, texture_archive),
        (COMMON_MODEL_PATH, build_ilff_archive(&[])),
        (COMMON_TEXTURE_PATH, build_ilff_archive(&[])),
        ("missions/location0/level1/level1.mtp", level_mtp),
        ("missions/location0/common/location0.mtp", common_mtp),
        (SKY_TEXTURE_PATH, sky_texture),
        ("missions/location0/level1/terrain/terrain.ctr", ctr_bytes()),
        ("missions/location0/level1/terrain/terrain.cmd", cmd_bytes()),
        (
            "missions/location0/level1/terrain/terrain.bit",
            bit_grid_bytes(),
        ),
        (
            "missions/location0/level1/terrain/terrain.hmp",
            height_grid_bytes(),
        ),
        (
            "missions/location0/level1/terrain/terrain.lmp",
            lightmap_file_bytes(),
        ),
        (
            "missions/location0/level1/terrain/terrain.tex",
            terrain_atlas_bytes(),
        ),
    ] {
        files.push((path.to_owned(), bytes));
    }

    files
}

pub fn write_case(files: &[(String, Vec<u8>)]) -> (TempDir, DataRoot) {
    let temp = TempDir::new().expect("create temp directory");
    let base = temp.path().join("root");

    for (relative, bytes) in files {
        let target = base.join(relative);

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }

        fs::write(target, bytes).expect("write fixture file");
    }

    fs::create_dir_all(base.join("missions")).expect("ensure missions directory");

    let root = DataRoot::open(&base).expect("open fixture data root");

    (temp, root)
}

pub fn replace_file(files: &mut Vec<(String, Vec<u8>)>, path: &str, bytes: Vec<u8>) {
    if let Some((_, existing)) = files.iter_mut().find(|(name, _)| name == path) {
        *existing = bytes;
    } else {
        files.push((path.to_owned(), bytes));
    }
}

pub fn remove_file(files: &mut Vec<(String, Vec<u8>)>, path: &str) {
    files.retain(|(name, _)| name != path);
}
