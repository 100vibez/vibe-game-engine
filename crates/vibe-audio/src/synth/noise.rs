//! Noise of a colour, one sample at a time, from a seed.

use super::random::Random;

/// How the power of a [`Noise`] is spread over the frequencies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoiseColour {
    /// The same power at every frequency: a hiss. The default.
    #[default]
    White,
    /// The same power in every octave, 3 dB less each octave up: rain, a waterfall, a fire.
    Pink,
    /// 6 dB less each octave up, above about 150 Hz at 48 kHz: a rumble, surf, wind far away.
    Brown,
}

/// Noise of a colour, from -1 to 1, that never ends: a seed gives the same values on every
/// machine.
///
/// ```
/// use vibe_audio::synth::{Noise, NoiseColour};
///
/// let rain: Vec<f32> = Noise::new(NoiseColour::Pink, 7).take(4_800).collect();
/// assert_eq!(rain, Noise::new(NoiseColour::Pink, 7).take(4_800).collect::<Vec<f32>>());
/// ```
pub struct Noise {
    colour: NoiseColour,
    random: Random,
    /// The states of the filters that colour the white noise.
    state: [f32; 7],
}

/// The pink filter: seven parallel filters of one pole, within 0.05 dB of 3 dB an octave from
/// 9 Hz up (Kellet, "Filter to make pink noise from white", music-dsp archive, 1999). Each
/// row is the pole and the share of white noise.
const PINK: [(f32, f32); 6] = [
    (0.998_86, 0.055_517_9),
    (0.993_32, 0.075_075_9),
    (0.969_00, 0.153_852),
    (0.866_50, 0.310_485_6),
    (0.550_00, 0.532_952_2),
    (-0.761_6, -0.016_898),
];

/// The factor that brings pink noise to about the level of white.
const PINK_GAIN: f32 = 0.11;

/// How much of the white noise a sample of brown noise takes, and the factor on its level.
const BROWN_STEP: f32 = 0.02;
const BROWN_GAIN: f32 = 3.5;

impl Noise {
    /// Noise of `colour` drawn from `seed`.
    #[must_use]
    pub fn new(colour: NoiseColour, seed: u64) -> Self {
        Self {
            colour,
            random: Random::new(seed),
            state: [0.0; 7],
        }
    }

    fn pink(&mut self, white: f32) -> f32 {
        let mut sum = 0.0;
        for (state, (pole, share)) in self.state.iter_mut().zip(PINK) {
            *state = pole * *state + white * share;
            sum += *state;
        }
        let pink = sum + self.state[6] + white * 0.5362;
        self.state[6] = white * 0.115_926;
        pink * PINK_GAIN
    }

    fn brown(&mut self, white: f32) -> f32 {
        self.state[0] = (self.state[0] + BROWN_STEP * white) / (1.0 + BROWN_STEP);
        self.state[0] * BROWN_GAIN
    }
}

impl Iterator for Noise {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let white = self.random.signed();
        let value = match self.colour {
            NoiseColour::White => white,
            NoiseColour::Pink => self.pink(white),
            NoiseColour::Brown => self.brown(white),
        };
        Some(value.clamp(-1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{Filter, FilterMode};

    /// The power of `colour` in a band around `hz`, through a band-pass filter.
    fn power_near(colour: NoiseColour, hz: f32) -> f32 {
        let mut band = Filter::new(FilterMode::BandPass, hz, 0.5, 48_000);
        let out: Vec<f32> = Noise::new(colour, 3)
            .take(480_000)
            .map(|n| band.process(n))
            .collect();
        out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32
    }

    /// The power four octaves up, against the power at 250 Hz.
    fn slope(colour: NoiseColour) -> f32 {
        power_near(colour, 4_000.0) / power_near(colour, 250.0)
    }

    #[test]
    fn each_colour_spreads_its_power_as_it_says() {
        // A band of the same share of its centre holds 16 times the white power 4 octaves up,
        // the same pink power, and about 1/16 of the brown power, a little more near the
        // corner of the brown filter.
        let (white, pink, brown) = (
            slope(NoiseColour::White),
            slope(NoiseColour::Pink),
            slope(NoiseColour::Brown),
        );
        assert!((12.0..20.0).contains(&white), "{white}");
        assert!((0.75..1.33).contains(&pink), "{pink}");
        assert!(brown < 0.15, "{brown}");
    }

    #[test]
    fn noise_stays_within_one_and_is_loud_enough() {
        for colour in [NoiseColour::White, NoiseColour::Pink, NoiseColour::Brown] {
            let values: Vec<f32> = Noise::new(colour, 9).take(96_000).collect();
            let rms = (values.iter().map(|v| v * v).sum::<f32>() / values.len() as f32).sqrt();
            assert!(
                values.iter().all(|v| (-1.0..=1.0).contains(v)),
                "{colour:?}"
            );
            assert!((0.1..0.7).contains(&rms), "{colour:?}: {rms}");
        }
    }

    #[test]
    fn a_seed_gives_the_same_noise_and_another_seed_other_noise() {
        let noise = |seed| {
            Noise::new(NoiseColour::Pink, seed)
                .take(1_000)
                .collect::<Vec<f32>>()
        };
        assert_eq!(noise(4), noise(4));
        assert_ne!(noise(4), noise(5));
    }
}
