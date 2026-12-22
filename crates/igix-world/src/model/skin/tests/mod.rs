use crate::error::WorldErrorKind;
use crate::geometry::SceneRotation;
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

/// Builds one test model skin from the shared synthetic skinned fixture.
fn test_model_skin() -> ModelSkin {
    let model_bytes = igix_test_support::fixtures::build_skinned_model();
    let model = MefModel::parse(&model_bytes).expect("parse skinned model");

    ModelSkin::from_model(&model, "test.mef").expect("model skin")
}

/// Appends one `BORH`/`BORD` rotation track pair to a clip group.
fn push_rotation_track(target: &mut Vec<u8>, header: &[u8], data: &[u8]) {
    push_chunk(target, b"BORH", header);
    push_chunk(target, b"BORD", data);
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
    rotation_track_with_auxiliary(quaternion, [0.0; 4], [0.0; 4])
}

/// Builds one rotation track with preserved auxiliary blocks.
fn rotation_track_with_auxiliary(
    quaternion: [f32; 4],
    first_auxiliary: [f32; 4],
    second_auxiliary: [f32; 4],
) -> (Vec<u8>, Vec<u8>) {
    let mut header = Vec::new();

    push_i32(&mut header, 1);

    let mut data = vec![0_u8; ROTATION_KEY_STRIDE];
    let blocks = [quaternion, first_auxiliary, second_auxiliary];
    let offsets = [0_usize, 20, 36];

    for (block, base) in blocks.iter().zip(offsets) {
        for (index, value) in block.iter().enumerate() {
            let offset = base + index * 4;

            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
    }

    (header, data)
}

/// Builds the shared `BOAH` payload for clip id 2 with a one-second duration.
fn clip_header_payload() -> Vec<u8> {
    let mut boah = Vec::new();

    push_f32(&mut boah, 4800.0);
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

    let first = rotation_track_with_auxiliary(
        [0.0, 0.0, 0.0, 1.0],
        [0.25, 0.5, 0.75, 1.0],
        [-0.25, -0.5, -0.75, -1.0],
    );
    let second = rotation_track([0.0, 0.0, half_turn, half_turn]);

    for (header, data) in [first, second] {
        push_rotation_track(&mut children, &header, &data);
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
    let set = AnimationSet::parse(&animation_set_bytes(), "test.iff").expect("parse animation set");
    let model_bytes = igix_test_support::fixtures::build_skinned_model();
    let model = MefModel::parse(&model_bytes).expect("parse skinned model");
    let posed = PosedSkinnedVertex::pose_model(&model, &set, 2, "test.mef", false)
        .expect("pose skinned vertices");

    assert_eq!(set.skeleton_id, 7);
    assert_eq!(set.parents, vec![-1, 0]);
    assert_eq!(posed.len(), 2);

    let first_key = set.clip(2).expect("clip 2").tracks[0].keys[0];
    assert_eq!(
        first_key.auxiliary_first,
        RawQuaternion {
            x: 0.25,
            y: 0.5,
            z: 0.75,
            w: 1.0,
        }
    );
    assert_eq!(
        first_key.auxiliary_second,
        RawQuaternion {
            x: -0.25,
            y: -0.5,
            z: -0.75,
            w: -1.0,
        }
    );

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

/// Builds one rotation track with stored key quaternions and raw 4800 Hz times.
fn multi_rotation_track(keys: &[([f32; 4], f32)]) -> (Vec<u8>, Vec<u8>) {
    let mut header = Vec::new();

    push_i32(&mut header, keys.len() as i32);

    let mut data = vec![0_u8; ROTATION_KEY_STRIDE * keys.len()];

    for (index, (quaternion, time)) in keys.iter().enumerate() {
        let offset = index * ROTATION_KEY_STRIDE;
        let blocks = [(0_usize, *quaternion), (20, *quaternion), (36, *quaternion)];

        for (base, block) in blocks {
            for (component, value) in block.iter().enumerate() {
                let start = offset + base + component * 4;

                data[start..start + 4].copy_from_slice(&value.to_le_bytes());
            }
        }

        data[offset + 16..offset + 20].copy_from_slice(&time.to_le_bytes());
    }

    (header, data)
}

/// Wraps one `BOAN` child buffer in a single-clip `BOAL` inside a `BOBJ` set.
fn animation_set_with_clip(children: Vec<u8>) -> Vec<u8> {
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

/// Builds a two-key animation set rotating bone one between identity and 90 degrees.
fn multi_key_animation_set() -> Vec<u8> {
    let mut children = clip_children();
    let half_turn = std::f32::consts::FRAC_1_SQRT_2;
    let keys = [
        ([0.0_f32, 0.0, 0.0, 1.0], 0.0_f32),
        ([0.0, 0.0, half_turn, half_turn], 4800.0),
    ];

    for bone in 0..2 {
        let bone_keys = if bone == 0 { &keys[..1] } else { &keys[..] };
        let (header, data) = multi_rotation_track(bone_keys);

        push_rotation_track(&mut children, &header, &data);
    }

    animation_set_with_clip(children)
}

#[test]
fn samples_multiple_keys_over_clip_seconds_for_runtime_poses() {
    let bytes = multi_key_animation_set();
    let set = AnimationSet::parse(&bytes, "multi.iff").expect("parse animation set");
    let clip = set.clip(2).expect("clip 2");
    let skin = test_model_skin();
    let start = skin.pose_sections(&set, 2, 0.0);
    let middle = skin.pose_sections(&set, 2, 0.5);
    let end = skin.pose_sections(&set, 2, 1.0);

    assert!((clip.duration - 1.0).abs() < 1.0e-6);
    assert!((clip.tracks[1].keys[1].time - 1.0).abs() < 1.0e-6);
    assert_ne!(start, middle);
    assert_ne!(middle, end);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_animation_sets_match_measured_clip_root_and_event_counts() {
    let directory = igix_test_support::corpus_root().join("common/anims");
    let mut files = 0_usize;
    let mut clips = 0_usize;
    let mut cyclic = 0_usize;
    let mut event_clips = 0_usize;
    let mut events = 0_usize;
    let mut root_keys = 0_usize;

    for entry in std::fs::read_dir(&directory).expect("read animation directory") {
        let path = entry.expect("animation entry").path();

        if path.extension().and_then(|value| value.to_str()) != Some("iff") {
            continue;
        }

        let bytes = std::fs::read(&path).expect("read animation set");
        let name = path.file_name().expect("animation name").to_string_lossy();
        let set = AnimationSet::parse(&bytes, &name).expect("parse retail animation set");

        files += 1;

        for clip in set.clips.values() {
            clips += 1;
            cyclic += usize::from(clip.cyclic);
            root_keys += clip.root_keys.len();
            event_clips += usize::from(!clip.events.is_empty());
            events += clip.events.len();
        }
    }

    assert_eq!(files, 6);
    assert_eq!(clips, 376);
    assert_eq!(cyclic, 126);
    assert_eq!(event_clips, 110);
    assert_eq!(events, 245);
    assert_eq!(root_keys, 3_198);
}

#[test]
fn rejects_non_iff_animation_sets() {
    let error =
        AnimationSet::parse(b"not an iff file", "test.iff").expect_err("malformed animation set");

    assert_eq!(error.kind(), WorldErrorKind::Format);
}

/// Appends one root translation key with position, time and tangent triples.
fn push_root_key(target: &mut Vec<u8>, position: [f32; 3], time: f32, tangents: [f32; 6]) {
    for value in position {
        push_f32(target, value);
    }

    push_f32(target, time);

    for value in tangents {
        push_f32(target, value);
    }
}

/// Appends one event record with trigger id, timestamp and local offset.
fn push_event(target: &mut Vec<u8>, trigger_id: i32, time: f32, offset: [f32; 3]) {
    push_i32(target, trigger_id);
    push_i32(target, 0);
    push_f32(target, time);

    for value in offset {
        push_f32(target, value);
    }
}

/// Builds one two-key root track and two-event list inside a clip.
fn root_and_event_animation_set() -> Vec<u8> {
    let mut children = clip_children();
    let mut both = Vec::new();

    push_i32(&mut both, 2);

    let mut botd = Vec::new();

    push_root_key(&mut botd, [0.0, 0.0, 0.0], 0.0, [0.0; 6]);
    push_root_key(&mut botd, [4096.0, 0.0, 0.0], 4800.0, [0.0; 6]);
    push_chunk(&mut children, b"BOTH", &both);
    push_chunk(&mut children, b"BOTD", &botd);

    let mut boeh = Vec::new();

    push_i32(&mut boeh, 2);

    let mut boed = Vec::new();

    push_event(&mut boed, 1010, 2400.0, [100.0, 200.0, 300.0]);
    push_event(&mut boed, 8, 4800.0, [0.0, 0.0, 0.0]);
    push_chunk(&mut children, b"BOEH", &boeh);
    push_chunk(&mut children, b"BOED", &boed);

    for quaternion in [[0.0_f32, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]] {
        let (header, data) = rotation_track(quaternion);

        push_rotation_track(&mut children, &header, &data);
    }

    animation_set_with_clip(children)
}

#[test]
fn parses_root_track_events_and_samples_hermite_translation() {
    let set =
        AnimationSet::parse(&root_and_event_animation_set(), "keys.iff").expect("parse keyed set");
    let clip = set.clip(2).expect("clip 2");

    assert_eq!(clip.root_keys.len(), 2);
    assert_eq!(clip.events.len(), 2);
    assert_eq!(clip.events[0].trigger_id, 1010);
    assert_eq!(clip.events[0].time, 0.5);
    assert_eq!(
        clip.events[0].offset,
        RawVector {
            x: 100.0,
            y: 200.0,
            z: 300.0,
        }
    );
    assert_eq!(clip.events[1].trigger_id, 8);
    assert_eq!(clip.events[1].time, 1.0);

    let start = clip.sample_root_translation(0.0);
    let middle = clip.sample_root_translation(0.5);
    let end = clip.sample_root_translation(1.0);

    assert_eq!(start, RawVector::default());
    assert!((middle.x - 2048.0).abs() < 1.0e-3);
    assert!((end.x - 4096.0).abs() < 1.0e-3);
}

#[test]
fn root_translation_track_does_not_offset_skinned_bones() {
    let set =
        AnimationSet::parse(&root_and_event_animation_set(), "keys.iff").expect("parse keyed set");
    let skin = test_model_skin();
    let before = skin.pose_sections(&set, 2, 0.0)[0][0];
    let after = skin.pose_sections(&set, 2, 1.0)[0][0];

    assert_eq!(after, before);
}

#[test]
fn event_collection_matches_forward_and_reverse_boundaries() {
    let set =
        AnimationSet::parse(&root_and_event_animation_set(), "keys.iff").expect("parse keyed set");
    let clip = set.clip(2).expect("clip 2");
    let forward = clip.events_between(0.0, 0.5);
    let exact = clip.events_between(0.5, 0.5);
    let reverse = clip.events_between(1.0, 0.5);

    assert_eq!(forward.len(), 1);
    assert_eq!(forward[0].trigger_id, 1010);
    assert_eq!(exact.len(), 1);
    assert_eq!(reverse.len(), 1);
    assert_eq!(reverse[0].trigger_id, 1010);
    assert!(clip.events_between(0.5, 1.0)[0].trigger_id == 8);
}

#[test]
fn resolved_clip_prefers_default_stand_two_before_moving_fallback() {
    let set = AnimationSet::parse(&animation_set_bytes(), "test.iff").expect("animation set");

    assert_eq!(set.resolved_clip_id(-1), Some(2));

    let mut moving_only = set.clone();

    moving_only.clips.remove(&2);
    moving_only.clips.insert(
        4,
        AnimationClip {
            duration: 1.0,
            cyclic: true,
            root_keys: Vec::new(),
            tracks: Vec::new(),
            events: Vec::new(),
        },
    );
    assert_eq!(moving_only.resolved_clip_id(-1), Some(4));
}

/// Builds one two-key track whose auxiliary quaternions stay at identity.
fn stereo_rotation_track() -> RotationTrack {
    let half_turn = std::f32::consts::FRAC_1_SQRT_2;
    let identity = SceneRotation::identity();
    let quarter_turn = SceneRotation {
        x: 0.0,
        y: 0.0,
        z: half_turn,
        w: half_turn,
    };

    RotationTrack {
        keys: vec![
            RotationKey {
                rotation: identity,
                time: 0.0,
                auxiliary_first: identity,
                auxiliary_second: identity,
            },
            RotationKey {
                rotation: quarter_turn,
                time: 1.0,
                auxiliary_first: identity,
                auxiliary_second: identity,
            },
        ],
    }
}

/// Builds one one-second clip wrapping the supplied rotation track.
fn stereo_clip(track: RotationTrack) -> AnimationClip {
    AnimationClip {
        duration: 1.0,
        cyclic: false,
        root_keys: Vec::new(),
        tracks: vec![track],
        events: Vec::new(),
    }
}

#[test]
fn samples_quaternion_tracks_with_retail_auxiliary_stereo_blend() {
    let track = stereo_rotation_track();
    let clip = stereo_clip(track.clone());
    let sampled = track.sample(0.25, &clip);
    let half_angle = std::f32::consts::PI / 32.0 * 1.25;

    assert!((sampled.z - half_angle.sin()).abs() < 1.0e-5);
    assert!((sampled.w - half_angle.cos()).abs() < 1.0e-5);
    assert!(sampled.x.abs() < 1.0e-5);
    assert!(sampled.y.abs() < 1.0e-5);
}

#[test]
fn cyclic_closing_span_uses_auxiliary_stereo_blend() {
    let track = stereo_rotation_track();
    let mut clip = stereo_clip(track.clone());

    clip.cyclic = true;
    clip.duration = 1.2;

    let sampled = track.sample(1.05, &clip);
    let half_angle = std::f32::consts::PI / 32.0 * 3.75;

    assert!((sampled.z - half_angle.sin()).abs() < 1.0e-4);
    assert!((sampled.w - half_angle.cos()).abs() < 1.0e-4);
}
