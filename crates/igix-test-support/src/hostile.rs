//! Deterministic hostile-input generation for parser fuzz and property tests.

/// Number of deterministic single-bit or byte mutation samples per seed.
const HOSTILE_MUTATION_COUNT: usize = 64;

/// Number of deterministic random-buffer samples per seed.
const HOSTILE_RANDOM_COUNT: usize = 32;

/// Largest random buffer length generated for hostile parser samples.
const HOSTILE_MAX_RANDOM_LEN: usize = 128;

/// Fixed nonzero seed for the deterministic hostile-input generator.
const HOSTILE_RANDOM_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Small deterministic xorshift generator for repeatable test inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicRng {
    /// Internal generator state advanced on every draw.
    state: u64,
}

impl DeterministicRng {
    /// Creates a generator with the supplied non-zero seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { HOSTILE_RANDOM_SEED } else { seed },
        }
    }

    /// Returns the next 64-bit deterministic output word.
    pub fn next_u64(&mut self) -> u64 {
        let mut value = self.state;

        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;

        self.state = value;

        value
    }

    /// Returns the next 32-bit deterministic output word.
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Returns a deterministic buffer of the supplied byte length.
    #[must_use]
    pub fn next_bytes(&mut self, length: usize) -> Vec<u8> {
        (0..length).map(|_| self.next_u32() as u8).collect()
    }
}

/// One hostile parser input derived from a valid seed buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostileSample {
    /// Mutated, truncated or random bytes supplied to a parser.
    pub bytes: Vec<u8>,

    /// Whether `bytes` is a strict prefix that must be rejected as truncated.
    pub truncated: bool,
}

/// Builds deterministic truncated, mutated and random hostile parser samples.
///
/// Strict-prefix samples are marked `truncated` and callers must require an
/// error for them. Mutation and random samples need only avoid panics because
/// a parser may validly accept unrelated bytes or opaque payload changes.
#[must_use]
pub fn hostile_samples(seed: &[u8]) -> Vec<HostileSample> {
    let mut samples = Vec::new();

    if !seed.is_empty() {
        append_truncations(&mut samples, seed);
    }

    let mut rng = DeterministicRng::new(HOSTILE_RANDOM_SEED);

    append_mutations(&mut samples, seed, &mut rng);
    append_random_samples(&mut samples, &mut rng);

    samples
}

/// Appends unique strict prefixes shorter than the seed buffer.
fn append_truncations(samples: &mut Vec<HostileSample>, seed: &[u8]) {
    let lengths = [
        0,
        seed.len() / 4,
        seed.len() / 2,
        seed.len().saturating_sub(1),
    ];

    for length in lengths {
        if length >= seed.len() {
            continue;
        }

        samples.push(HostileSample {
            bytes: seed[..length].to_vec(),
            truncated: true,
        });
    }
}

/// Appends deterministic single-byte replacements and bit flips to the seed.
fn append_mutations(samples: &mut Vec<HostileSample>, seed: &[u8], rng: &mut DeterministicRng) {
    if seed.is_empty() {
        return;
    }

    for index in 0..HOSTILE_MUTATION_COUNT {
        let mut bytes = seed.to_vec();
        let position = (rng.next_u32() as usize) % bytes.len();

        if index % 2 == 0 {
            bytes[position] ^= 1_u8 << (rng.next_u32() % 8);
        } else {
            bytes[position] = rng.next_u32() as u8;
        }

        samples.push(HostileSample {
            bytes,
            truncated: false,
        });
    }
}

/// Appends deterministic random buffers of varied short lengths.
fn append_random_samples(samples: &mut Vec<HostileSample>, rng: &mut DeterministicRng) {
    for _ in 0..HOSTILE_RANDOM_COUNT {
        let length = (rng.next_u32() as usize) % (HOSTILE_MAX_RANDOM_LEN + 1);

        samples.push(HostileSample {
            bytes: rng.next_bytes(length),
            truncated: false,
        });
    }
}
