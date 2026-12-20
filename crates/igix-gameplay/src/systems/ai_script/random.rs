//! Deterministic three-word pseudo-random generator recovered for AI scripts.

/// Three recovered seed words for the game pseudo-random generator.
const SEED_FIRST: u32 = 0xc8fb_1a07;

/// Second recovered seed word.
const SEED_SECOND: u32 = 0x39ea_7756;

/// Third recovered seed word.
const SEED_THIRD: u32 = 0x7ff1_3ccd;

/// Upper 16-bit mask used by the unit-double helper.
const UNIT_MASK: u32 = 0xffff;

/// Reciprocal of the masked unit range.
const UNIT_SCALE: f64 = 1.0 / 65_536.0;

/// Recovered AI pseudo-random state seeded per scripted agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AiRandom {
    /// Three generator state words advanced together.
    state: [u32; 3],
}

impl AiRandom {
    /// Creates a generator seeded with the recovered fixed words and task id.
    pub(super) fn seeded(seed: u32) -> Self {
        let mut random = Self {
            state: [SEED_FIRST, SEED_SECOND, SEED_THIRD],
        };

        random.state[0] ^= seed;
        random.state[1] = random.state[1].wrapping_add(seed.wrapping_mul(0x8000));
        random.state[2] = random.state[2].wrapping_sub(seed.wrapping_mul(0x200));

        random
    }

    /// Advances the generator and returns the next 32-bit word.
    fn next_u32(&mut self) -> u32 {
        let mut value = self.state[2] ^ (self.state[0] >> 7);

        self.state[2] = value;
        value ^= self.state[1];
        self.state[1] = value;
        value = value.wrapping_add(self.state[0]);
        self.state[0] = value;

        value
    }

    /// Returns a uniform double in `[0, 1)` using the recovered 16-bit mask.
    pub(super) fn next_unit(&mut self) -> f64 {
        f64::from(self.next_u32() & UNIT_MASK) * UNIT_SCALE
    }

    /// Returns a uniform bounded integer or zero for a zero bound.
    pub(super) fn bounded(&mut self, modulus: u32) -> u32 {
        if modulus == 0 {
            return 0;
        }

        self.next_u32() % modulus
    }
}
