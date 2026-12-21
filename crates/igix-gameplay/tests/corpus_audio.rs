//! Opt-in all-mission cutscene sound and AnimTask corpus checks.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::{
    GameplayDefinitions, SoundCatalog, load_mission_sound_definitions,
};
use igix_gameplay::flow::ConditionalSoundDrive;
use igix_gameplay::player::WorldVector;
use igix_test_support::corpus_root;

/// Decodes one resolved sound request's sample bytes through ILSF.
fn verify_sample(session: &GameplaySession, sample_key: &str, level: usize) {
    let bytes = session
        .load_sound_sample(sample_key)
        .unwrap_or_else(|error| panic!("level{level} sound load: {error}"))
        .unwrap_or_else(|| panic!("level{level} sample '{sample_key}' missing"));
    let sample = igix_formats_ilsf::IlsfSample::parse(&bytes)
        .unwrap_or_else(|error| panic!("level{level} ILSF parse: {error}"));

    sample
        .decode_pcm()
        .unwrap_or_else(|error| panic!("level{level} decode: {error}"));
}

/// Verifies one conditional sound task resolves to decodable samples.
fn verify_drive(
    root: &DataRoot,
    session: &GameplaySession,
    drive: &ConditionalSoundDrive,
    common: &SoundCatalog,
    level: usize,
) -> usize {
    let specs = session.resolved_sound_specs(drive);

    if specs.is_empty() {
        let mission_sounds = load_mission_sound_definitions(root, session.level_resource_path())
            .expect("mission sound definitions");
        let mission_has_name = mission_sounds
            .as_ref()
            .is_some_and(|catalog| catalog.find(&drive.playback.sound_name).is_some());

        assert!(
            !mission_has_name && common.find(&drive.playback.sound_name).is_none(),
            "level{level} ConditionalSound '{}' failed to resolve a loaded definition",
            drive.playback.sound_name
        );

        return 0;
    }

    for spec in &specs {
        verify_sample(session, &spec.base.sample_key, level);
    }

    specs.len()
}

/// Verifies the mission music sample exists and decodes.
fn verify_music(session: &GameplaySession, level: usize) {
    let bytes = session
        .load_mission_music_sample()
        .unwrap_or_else(|error| panic!("level{level} music: {error}"))
        .unwrap_or_else(|| panic!("level{level} game_music.wav missing"));
    let music = igix_formats_ilsf::IlsfSample::parse(&bytes)
        .unwrap_or_else(|error| panic!("level{level} music parse: {error}"));

    music
        .decode_pcm()
        .unwrap_or_else(|error| panic!("level{level} music decode: {error}"));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_location_missions_cutscene_audio_definitions_resolve_samples() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let common_sounds = GameplayDefinitions::load(&root)
        .expect("load definitions")
        .sounds;
    let mut sound_tasks = 0_usize;
    let mut samples = 0_usize;

    for level in 1..=14 {
        let mission_path = MissionPath::parse(&format!("location0/level{level}")).expect("path");
        let session = GameplaySession::builder()
            .root(&root)
            .mission_path(&mission_path)
            .spawn_position(WorldVector::new(1.0, 0.0, 2.0))
            .spawn_yaw(45.0)
            .build()
            .unwrap_or_else(|error| panic!("level{level}: {error}"));

        for drive in session.conditional_sound_drives() {
            sound_tasks += 1;
            samples += verify_drive(&root, &session, &drive, &common_sounds, level);
        }

        for drive in session.anim_task_drives() {
            if drive.target_task_id >= 0 {
                assert!(
                    drive.target_raw_task_index.is_some(),
                    "level{level} AnimTask target {} unresolved",
                    drive.target_task_id
                );
            }
        }

        verify_music(&session, level);
    }

    assert!(sound_tasks >= 300);
    assert!(samples >= 300);
}
