//! Shared deterministic 64-bit hash finalizer for host effect randomness.

/// Mixes one 64-bit hash word with SplitMix64-style avalanche steps.
#[must_use]
pub(crate) fn mix_word(mut hash: u64) -> u64 {
    hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^= hash >> 31;

    hash
}
