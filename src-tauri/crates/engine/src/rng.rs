/// Deterministic pseudo-random number generator (SplitMix64) for dice and deck shuffling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a new RNG from a 64-bit seed. Zero seeds are mixed so state is never degenerate.
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    /// Restores an RNG from its exact internal 64-bit state (for save/load).
    pub fn from_raw_state(state: u64) -> Self {
        Self { state }
    }

    /// Exposes the internal 64-bit state for lossless save serialization.
    pub fn raw_state(&self) -> u64 {
        self.state
    }

    /// Generates the next 64-bit pseudo-random unsigned integer.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Generates an unbiased random integer in `0..bound`.
    pub fn next_bounded(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        let limit = u64::MAX - (u64::MAX % bound as u64);
        loop {
            let v = self.next_u64();
            if v < limit {
                return (v % bound as u64) as usize;
            }
        }
    }

    /// Rolls a fair 6-sided die (`1..=6`).
    pub fn roll_d6(&mut self) -> u8 {
        (self.next_bounded(6) + 1) as u8
    }

    /// Rolls two fair 6-sided dice (`(1..=6, 1..=6)`).
    pub fn roll_2d6(&mut self) -> (u8, u8) {
        (self.roll_d6(), self.roll_d6())
    }

    /// Performs an in-place Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        if slice.len() <= 1 {
            return;
        }
        for i in (1..slice.len()).rev() {
            let j = self.next_bounded(i + 1);
            slice.swap(i, j);
        }
    }
}
