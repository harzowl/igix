//! Unit tests for deterministic fixture and hostile-input helpers.

use crate::hostile::{DeterministicRng, hostile_samples};

#[test]
fn deterministic_rng_repeats_the_same_sequence_for_one_seed() {
    let mut first = DeterministicRng::new(42);
    let mut second = DeterministicRng::new(42);
    let first_words: Vec<u64> = (0..8).map(|_| first.next_u64()).collect();
    let second_words: Vec<u64> = (0..8).map(|_| second.next_u64()).collect();

    assert_eq!(first_words, second_words);
    assert_eq!(first.next_bytes(16), second.next_bytes(16));
    assert_ne!(
        DeterministicRng::new(1).next_u64(),
        DeterministicRng::new(2).next_u64()
    );
}

#[test]
fn hostile_samples_are_repeatable_and_include_strict_prefixes() {
    let seed = b"synthetic-parser-seed-bytes";
    let first = hostile_samples(seed);
    let second = hostile_samples(seed);

    assert_eq!(first, second);
    assert_eq!(first[0].bytes, Vec::<u8>::new());
    assert!(first[0].truncated);
    assert!(
        first
            .iter()
            .filter(|sample| sample.truncated)
            .all(|sample| seed.starts_with(&sample.bytes))
    );
    assert!(
        first
            .iter()
            .any(|sample| !sample.truncated && !sample.bytes.is_empty())
    );
    assert!(hostile_samples(&[]).iter().all(|sample| !sample.truncated));
}
