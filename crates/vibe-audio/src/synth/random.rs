//! The random numbers of a computed sound: its variation and its noise.

/// A small generator (xorshift64*: Marsaglia, "Xorshift RNGs", Journal of Statistical
/// Software, 2003, with the multiplier of Vigna, 2016). Integer operations only, so a seed
/// gives the same numbers on every machine.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        // The state must not be 0, which would give only zeros.
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// A number of 64 bits: a seed for another generator.
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in [-1, 1), in steps of 2^-23.
    pub(crate) fn signed(&mut self) -> f32 {
        let bits = self.next_u64() >> 40;
        bits as f32 / (1u64 << 23) as f32 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_cover_both_signs_and_stay_in_range() {
        let mut random = Random::new(0);
        let numbers: Vec<f32> = (0..10_000).map(|_| random.signed()).collect();
        assert!(numbers.iter().all(|n| (-1.0..1.0).contains(n)));
        let mean = numbers.iter().sum::<f32>() / numbers.len() as f32;
        assert!(mean.abs() < 0.03, "mean {mean}");
        assert!(numbers.iter().any(|n| *n < -0.9) && numbers.iter().any(|n| *n > 0.9));
    }
}
