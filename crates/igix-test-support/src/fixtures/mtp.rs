//! Synthetic FORM/MTP package builder shared by world and format tests.

use super::put_big_endian_word;

/// Builds a counted NUL-separated name list.
fn counted_names(entries: &[&str]) -> Vec<u8> {
    let mut out = (entries.len() as u32).to_le_bytes().to_vec();

    for entry in entries {
        out.extend_from_slice(entry.as_bytes());
        out.push(0);
    }

    out
}

/// Builds one VNAM payload naming a single model.
fn vnam_payload(name: &str) -> Vec<u8> {
    let mut out = 1_u32.to_le_bytes().to_vec();

    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    out.push(0);

    out
}

/// Builds one INST payload referencing every texture entry once.
fn inst_payload(count: u32) -> Vec<u8> {
    let mut out = 0_u32.to_le_bytes().to_vec();

    out.extend_from_slice(&count.to_le_bytes());

    for index in 0..count {
        out.extend_from_slice(&index.to_le_bytes());
    }

    out
}

/// Builds one GTT texture-to-palette table with unset palettes.
fn gtt_payload(count: u32) -> Vec<u8> {
    let mut out = count.to_le_bytes().to_vec();

    for index in 0..count {
        out.extend_from_slice(&(index as i32).to_le_bytes());
        out.extend_from_slice(&(-1_i32).to_le_bytes());
    }

    out
}

/// Appends one even-padded FORM chunk to a package body.
fn form_chunk(out: &mut Vec<u8>, tag: &[u8], payload: &[u8]) {
    out.extend_from_slice(tag);
    put_big_endian_word(out, payload.len() as u32);
    out.extend_from_slice(payload);

    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

/// Builds a synthetic MTP package mapping one model to the supplied textures.
#[must_use]
pub fn build_mtp_package(model: &str, textures: &[&str]) -> Vec<u8> {
    let mut body = Vec::new();
    let count = textures.len() as u32;

    form_chunk(&mut body, b"MODS", &counted_names(&[model]));
    form_chunk(&mut body, b"VNAM", &vnam_payload(model));
    form_chunk(&mut body, b"INST", &inst_payload(count));
    form_chunk(&mut body, b"TEXF", &counted_names(textures));
    form_chunk(&mut body, b"GTT ", &gtt_payload(count));

    let mut raw = b"FORM".to_vec();

    put_big_endian_word(&mut raw, (body.len() + 4) as u32);
    raw.extend_from_slice(b"MTP ");
    raw.extend_from_slice(&body);

    raw
}
