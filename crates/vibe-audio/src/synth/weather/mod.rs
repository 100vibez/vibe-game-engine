//! Continuous stereo weather (ADR-0158). All storage is allocated before mixing.
use super::{math, random::Random, Filter, FilterMode, Noise, NoiseColour};

// Each seed renders several ten-second clips. Run pairs separately so that
// one test stays within the CI time limit even when many run at once.
#[cfg(test)]
macro_rules! seed_pairs {
    ($check:ident) => {
        mod $check {
            macro_rules! pair {
                ($name:ident, $first:literal) => {
                    #[test]
                    fn $name() {
                        super::$check($first);
                        super::$check($first + 1);
                    }
                };
            }
            pair!(seeds_01_02, 1);
            pair!(seeds_03_04, 3);
            pair!(seeds_05_06, 5);
            pair!(seeds_07_08, 7);
            pair!(seeds_09_10, 9);
            pair!(seeds_11_12, 11);
            pair!(seeds_13_14, 13);
            pair!(seeds_15_16, 15);
            pair!(seeds_17_18, 17);
            pair!(seeds_19_20, 19);
        }
    };
}

mod rain;
mod wind;
pub(crate) use rain::Rain;
pub(crate) use wind::Wind;

#[cfg(test)]
pub(crate) mod spectrum;
#[cfg(test)]
mod tests;

/// One value per sample. Keep the two endpoints so rounding cannot accumulate.
pub(crate) struct Glide {
    from: f32,
    to: f32,
    position: u32,
    length: u32,
}

impl Glide {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            length: rate.div_ceil(24).max(1),
            position: 0,
            from: 0.,
            to: 0.,
        }
    }

    pub(crate) fn set(&mut self, value: f32, maximum: f32) {
        if value.is_finite() {
            let value = value.clamp(0.0, maximum);
            if value != self.to {
                self.from = self.current();
                self.to = value;
                self.position = 0;
            }
        }
    }

    pub(crate) fn advance(&mut self) -> f32 {
        if self.position < self.length {
            self.position += 1;
        }
        self.current()
    }

    fn current(&self) -> f32 {
        if self.position >= self.length {
            return self.to;
        }
        // Ease out over 42 ms. Even a fall from 10,000 to zero leaves
        // enough time below 500 for the rumble to finish its own fade.
        let t = 1.0 - self.position as f32 / self.length as f32;
        self.to + (self.from - self.to) * (t * t * t)
    }
}

/// Random points joined by cosine steps and smoothed as in sound-study/dsp.py.
pub(crate) struct Curve {
    rng: Random,
    ends: [f32; 2],
    step: u32,
    at: u32,
    weight: f32,
    states: [f32; 2],
    poles: usize,
}

impl Curve {
    pub(crate) fn new(seed: u64, rate: u32, hz: f32, poles: usize) -> Self {
        let mut rng = Random::new(seed);
        let ends = [rng.signed(), rng.signed()];
        Self {
            rng,
            ends,
            step: ((rate as f32 / hz) as u32).max(1),
            at: 0,
            weight: 1.0 - math::exp(-std::f32::consts::TAU * 2.0 * hz / rate as f32),
            states: [ends[0]; 2],
            poles,
        }
    }

    pub(crate) fn next(&mut self) -> f32 {
        if self.at == self.step {
            self.ends = [self.ends[1], self.rng.signed()];
            self.at = 0;
        }
        let t = self.at as f32 / self.step as f32;
        self.at += 1;
        let mix = 0.5 - 0.5 * math::sin_turns(0.25 + 0.5 * t);
        let mut value = self.ends[0] + (self.ends[1] - self.ends[0]) * mix;
        for state in &mut self.states[..self.poles] {
            *state += self.weight * (value - *state);
            value = *state;
        }
        value
    }
}

pub(crate) struct Band {
    noise: Noise,
    high: Filter,
    low: Filter,
}

impl Band {
    pub(crate) fn new(seed: u64, rate: u32, colour: NoiseColour, low: f32, high: f32) -> Self {
        let resonance = 1.0 - 0.5 / 0.7;
        Self {
            noise: Noise::new(colour, seed),
            high: Filter::new(FilterMode::HighPass, low, resonance, rate),
            low: Filter::new(FilterMode::LowPass, high, resonance, rate),
        }
    }
    pub(crate) fn next(&mut self) -> f32 {
        let sample = self.noise.next().expect("noise never ends");
        self.low.process(self.high.process(sample))
    }
}
