//! Three-word pseudo-random generator shared by engine-ported systems.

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

/// Recovered three-word pseudo-random state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PseudoRandomState {
    /// First generator state word xor-seeded and updated last each step.
    first: u32,

    /// Second generator state word mixed with shifted seed bits and updated second.
    second: u32,

    /// Third generator state word mixed with shifted seed bits and updated first.
    third: u32,
}

impl PseudoRandomState {
    /// Creates a generator seeded with the recovered fixed words and one seed.
    pub fn seeded(seed: u32) -> Self {
        let mut random = Self {
            first: SEED_FIRST,
            second: SEED_SECOND,
            third: SEED_THIRD,
        };

        random.first ^= seed;
        random.second = random.second.wrapping_add(seed.wrapping_mul(0x8000));
        random.third = random.third.wrapping_sub(seed.wrapping_mul(0x200));

        random
    }

    /// Advances the generator and returns the next 32-bit word.
    fn next_u32(&mut self) -> u32 {
        let mut value = self.third ^ (self.first >> 7);

        self.third = value;
        value ^= self.second;
        self.second = value;
        value = value.wrapping_add(self.first);
        self.first = value;

        value
    }

    /// Returns a uniform double in `[0, 1)` using the recovered 16-bit mask.
    pub fn next_unit(&mut self) -> f64 {
        f64::from(self.next_u32() & UNIT_MASK) * UNIT_SCALE
    }

    /// Returns a uniform bounded integer or zero for a zero bound.
    pub fn bounded(&mut self, modulus: u32) -> u32 {
        if modulus == 0 {
            return 0;
        }

        self.next_u32() % modulus
    }
}
