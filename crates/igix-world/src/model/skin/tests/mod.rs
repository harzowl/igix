use crate::error::WorldErrorKind;
use igix_formats_mef::MefModel;

use super::*;

/// Appends one big-endian IFF chunk header and payload with even padding.
fn push_chunk(target: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    target.extend_from_slice(id);
    target.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    target.extend_from_slice(payload);

    if payload.len() & 1 == 1 {
        target.push(0);
    }
}

/// Builds one big-endian FORM group around child chunks.
fn form(form_type: &[u8; 4], children: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(4 + children.len());

    payload.extend_from_slice(form_type);
    payload.extend_from_slice(children);

    let mut chunk = Vec::new();

    push_chunk(&mut chunk, b"FORM", &payload);

    chunk
}

/// Appends one little-endian signed 32-bit integer to a buffer.
fn push_i32(target: &mut Vec<u8>, value: i32) {
    target.extend_from_slice(&value.to_le_bytes());
}

/// Appends one little-endian float to a buffer.
fn push_f32(target: &mut Vec<u8>, value: f32) {
    target.extend_from_slice(&value.to_le_bytes());
}

/// Builds the `BOBH` skeleton group with two bones.
fn hierarchy_chunk() -> Vec<u8> {
    let mut bosh = Vec::new();

    push_i32(&mut bosh, 7);
    push_i32(&mut bosh, 2);

    let mut plst = Vec::new();

    push_i32(&mut plst, -1);
    push_i32(&mut plst, 0);

    let mut tlst = Vec::new();

    for value in [0.0_f32, 0.0, 0.0, 0.0, 0.0, 4096.0] {
        push_f32(&mut tlst, value);
    }

    let mut children = Vec::new();

    push_chunk(&mut children, b"BOSH", &bosh);
    push_chunk(&mut children, b"PLST", &plst);
    push_chunk(&mut children, b"TLST", &tlst);

    form(b"BOBH", &children)
}

/// Builds one rotation track with a single key quaternion.
fn rotation_track(quaternion: [f32; 4]) -> (Vec<u8>, Vec<u8>) {
    let mut header = Vec::new();

    push_i32(&mut header, 1);

    let mut data = vec![0_u8; ROTATION_KEY_STRIDE];

    for (index, value) in quaternion.iter().enumerate() {
        let offset = index * 4;

        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    (header, data)
}

/// Builds the shared `BOAH` payload for clip id 2 with a 160 ms duration.
fn clip_header_payload() -> Vec<u8> {
    let mut boah = Vec::new();

    push_f32(&mut boah, 160.0);
    boah.extend_from_slice(&0_u32.to_le_bytes());
    push_i32(&mut boah, 2);

    boah
}

/// Creates one `BOAN` child buffer preloaded with the shared clip header.
fn clip_children() -> Vec<u8> {
    let mut children = Vec::new();

    push_chunk(&mut children, b"BOAH", &clip_header_payload());

    children
}

/// Builds one `BOAN` group for clip id 2 with two bone tracks.
fn animation_chunk() -> Vec<u8> {
    let mut children = clip_children();
    let half_turn = std::f32::consts::FRAC_1_SQRT_2;

    for quaternion in [[0.0_f32, 0.0, 0.0, 1.0], [0.0, 0.0, half_turn, half_turn]] {
        let (header, data) = rotation_track(quaternion);

        push_chunk(&mut children, b"BORH", &header);
        push_chunk(&mut children, b"BORD", &data);
    }

    form(b"BOAN", &children)
}

/// Builds one `BOAL` list containing the single clip.
fn animation_list_chunk() -> Vec<u8> {
    let mut children = Vec::new();
    let mut balh = Vec::new();

    push_i32(&mut balh, 1);
    push_i32(&mut balh, 3);
    push_chunk(&mut children, b"BALH", &balh);
    children.extend_from_slice(&animation_chunk());

    form(b"BOAL", &children)
}

/// Builds a minimal two-bone animation set with clip 2 rotating bone 1.
fn animation_set_bytes() -> Vec<u8> {
    let mut children = Vec::new();

    children.extend_from_slice(&hierarchy_chunk());
    children.extend_from_slice(&animation_list_chunk());

    form(b"BOBJ", &children)
}

#[test]
fn parses_skeleton_clip_and_skins_base_and_extra_influences() {
    let set = parse_animation_set(&animation_set_bytes(), "test.iff").expect("parse animation set");
    let model_bytes = igix_test_support::fixtures::build_skinned_model();
    let model = MefModel::parse(&model_bytes).expect("parse skinned model");
    let posed = pose_skinned_vertices(&model, &set, 2, "test.mef").expect("pose skinned vertices");

    assert_eq!(set.skeleton_id, 7);
    assert_eq!(set.parents, vec![-1, 0]);
    assert_eq!(posed.len(), 2);

    let first = posed[0].position;
    let second = posed[1].position;
    let normal = posed[1].normal;

    assert!((first.x - 1.0).abs() < 1.0e-6);
    assert!((first.y - 0.5).abs() < 1.0e-6);
    assert!((first.z + 0.5).abs() < 1.0e-6);
    assert!(second.x.abs() < 1.0e-6);
    assert!((second.y - 1.0).abs() < 1.0e-6);
    assert!((second.z + 1.0).abs() < 1.0e-6);
    assert!(normal.x.abs() < 1.0e-6);
    assert!(normal.y.abs() < 1.0e-6);
    assert!((normal.z + 1.0).abs() < 1.0e-6);
}

/// Builds one rotation track with stored key quaternions and times in milliseconds.
fn multi_rotation_track(keys: &[([f32; 4], f32)]) -> (Vec<u8>, Vec<u8>) {
    let mut header = Vec::new();

    push_i32(&mut header, keys.len() as i32);

    let mut data = vec![0_u8; ROTATION_KEY_STRIDE * keys.len()];

    for (index, (quaternion, time)) in keys.iter().enumerate() {
        let offset = index * ROTATION_KEY_STRIDE;

        for (component, value) in quaternion.iter().enumerate() {
            let start = offset + component * 4;

            data[start..start + 4].copy_from_slice(&value.to_le_bytes());
        }

        data[offset + 16..offset + 20].copy_from_slice(&time.to_le_bytes());
    }

    (header, data)
}

/// Builds a two-key animation set rotating bone one between identity and 90 degrees.
fn multi_key_animation_set() -> Vec<u8> {
    let mut children = clip_children();
    let half_turn = std::f32::consts::FRAC_1_SQRT_2;
    let keys = [
        ([0.0_f32, 0.0, 0.0, 1.0], 0.0_f32),
        ([0.0, 0.0, half_turn, half_turn], 160.0),
    ];

    for bone in 0..2 {
        let bone_keys = if bone == 0 { &keys[..1] } else { &keys[..] };
        let (header, data) = multi_rotation_track(bone_keys);

        push_chunk(&mut children, b"BORH", &header);
        push_chunk(&mut children, b"BORD", &data);
    }

    let animation = form(b"BOAN", &children);
    let mut balh = Vec::new();
    let mut list_children = Vec::new();

    push_i32(&mut balh, 1);
    push_i32(&mut balh, 3);
    push_chunk(&mut list_children, b"BALH", &balh);
    list_children.extend_from_slice(&animation);

    let mut root_children = hierarchy_chunk();

    root_children.extend_from_slice(&form(b"BOAL", &list_children));

    form(b"BOBJ", &root_children)
}

#[test]
fn samples_multiple_keys_over_clip_seconds_for_runtime_poses() {
    let bytes = multi_key_animation_set();
    let set = parse_animation_set(&bytes, "multi.iff").expect("parse animation set");
    let clip = set.clip(2).expect("clip 2");
    let model_bytes = igix_test_support::fixtures::build_skinned_model();
    let model = MefModel::parse(&model_bytes).expect("parse skinned model");
    let skin = ModelSkin::from_model(&model, "test.mef").expect("model skin");
    let start = skin.pose_sections(&set, 2, 0.0);
    let middle = skin.pose_sections(&set, 2, 0.08);
    let end = skin.pose_sections(&set, 2, 0.16);

    assert!((clip.duration - 0.16).abs() < 1.0e-6);
    assert_ne!(start, middle);
    assert_ne!(middle, end);
}

#[test]
fn rejects_non_iff_animation_sets() {
    let error =
        parse_animation_set(b"not an iff file", "test.iff").expect_err("malformed animation set");

    assert_eq!(error.kind(), WorldErrorKind::Format);
}
