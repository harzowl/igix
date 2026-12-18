//! Deterministic hostile-input mutation coverage for QVM parsing.

use crate::QvmFile;

use super::build_qvm;

fn next_word(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);

    *state
}

#[test]
fn hostile_truncations_and_mutations_never_panic() {
    let seed = build_qvm(&[0x00, 0x01], &["id0", "DefineMission"], &["str0", "x"]);
    let mut state = 0x1234_5678_9abc_def0_u64;

    for _ in 0..4096 {
        let mut bytes = seed.clone();
        let choice = next_word(&mut state) % 3;

        if choice == 0 {
            let length = (next_word(&mut state) as usize) % (seed.len() + 1);

            bytes.truncate(length);
        } else if choice == 1 {
            let index = (next_word(&mut state) as usize) % bytes.len();
            let value = next_word(&mut state) as u8;

            bytes[index] = value;
        } else {
            let length = (next_word(&mut state) as usize) % 160;

            bytes = (0..length).map(|_| next_word(&mut state) as u8).collect();
        }

        let _ = QvmFile::parse(&bytes);
    }
}
