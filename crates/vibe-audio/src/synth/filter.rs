//! A resonant filter, one sample at a time, whose cutoff can move while it runs.

use super::math::tan_half_turns;

/// The highest cutoff, as a share of the rate: a little below half of it.
const HIGHEST_CUTOFF: f32 = 0.45;

/// The lowest cutoff in Hz.
const LOWEST_CUTOFF: f32 = 20.0;

/// The highest resonance. At 0.95 a low-pass filter gives a tone at its cutoff 10 times
/// louder.
const HIGHEST_RESONANCE: f32 = 0.95;

/// What a [`Filter`] lets through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilterMode {
    /// What is below the cutoff: a sound gets darker. The default.
    #[default]
    LowPass,
    /// What is above the cutoff: a sound gets thinner.
    HighPass,
    /// What is near the cutoff, at its full level there: wind, whistles, the body of a hit.
    BandPass,
}

/// A resonant filter of two poles: a state-variable filter in the topology-preserving form
/// (Zavalishin, "The Art of VA Filter Design", 2012), which stays stable while its cutoff
/// moves. Its slope is 12 dB an octave.
///
/// ```
/// use vibe_audio::synth::{Filter, FilterMode, Noise, NoiseColour};
///
/// // Wind: noise through a band-pass filter that a game moves with the gusts.
/// let mut wind = Filter::new(FilterMode::BandPass, 400.0, 0.6, 48_000);
/// let mut noise = Noise::new(NoiseColour::Pink, 1);
/// let first: Vec<f32> = noise.by_ref().take(480).map(|n| wind.process(n)).collect();
/// wind.set_cutoff(700.0);
/// assert!(first.iter().all(|s| s.abs() < 2.0));
/// ```
#[derive(Clone, Debug)]
pub struct Filter {
    mode: FilterMode,
    cutoff: f32,
    rate: f32,
    damping: f32,
    coefficients: [f32; 3],
    state: [f32; 2],
}

impl Filter {
    /// A filter at `cutoff` Hz with a resonance from 0 to 0.95, for `rate` samples a second.
    /// At a resonance of 0 a low-pass or high-pass filter lets half of the amplitude through
    /// at its cutoff; at 0.9 it lets 5 times the amplitude through there, and rings.
    #[must_use]
    pub fn new(mode: FilterMode, cutoff: f32, resonance: f32, rate: u32) -> Self {
        let resonance = if resonance.is_finite() {
            resonance
        } else {
            0.0
        };
        let mut filter = Self {
            mode,
            cutoff: 0.0,
            rate: rate.max(1) as f32,
            damping: 2.0 - 2.0 * resonance.clamp(0.0, HIGHEST_RESONANCE),
            coefficients: [0.0; 3],
            state: [0.0; 2],
        };
        filter.set_cutoff(cutoff);
        filter
    }

    /// The cutoff in Hz, kept from 20 Hz to a little below half of the rate.
    #[must_use]
    pub fn cutoff(&self) -> f32 {
        self.cutoff
    }

    /// Moves the cutoff; the next sample is filtered at it. A filter that moves gives no
    /// click. A cutoff that is not a finite number is taken as the highest.
    pub fn set_cutoff(&mut self, cutoff: f32) {
        let highest = self.rate * HIGHEST_CUTOFF;
        let cutoff = if cutoff.is_finite() { cutoff } else { highest };
        self.cutoff = cutoff.clamp(LOWEST_CUTOFF.min(highest), highest);
        let g = tan_half_turns(self.cutoff / self.rate);
        let a1 = 1.0 / (1.0 + g * (g + self.damping));
        self.coefficients = [a1, g * a1, g * g * a1];
    }

    /// The filtered value of the next sample.
    pub fn process(&mut self, input: f32) -> f32 {
        let [a1, a2, a3] = self.coefficients;
        let [ic1, ic2] = self.state;
        let v3 = input - ic2;
        let band = a1 * ic1 + a2 * v3;
        let low = ic2 + a2 * ic1 + a3 * v3;
        self.state = [2.0 * band - ic1, 2.0 * low - ic2];
        match self.mode {
            FilterMode::LowPass => low,
            FilterMode::HighPass => input - self.damping * band - low,
            FilterMode::BandPass => self.damping * band,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::math::sin_turns;

    const RATE: u32 = 48_000;

    /// The amplitude that comes out for a sine of amplitude 1 at `hz`, once it has settled.
    fn gain(mode: FilterMode, cutoff: f32, resonance: f32, hz: f32) -> f32 {
        let mut filter = Filter::new(mode, cutoff, resonance, RATE);
        let step = hz / RATE as f32;
        let out: Vec<f32> = (0..RATE / 2)
            .map(|i| filter.process(sin_turns((i as f32 * step).fract())))
            .collect();
        out[out.len() / 2..]
            .iter()
            .fold(0.0, |peak, s| s.abs().max(peak))
    }

    fn near(measured: f32, wanted: f32) -> bool {
        (measured - wanted).abs() <= 0.05 * wanted
    }

    #[test]
    fn a_low_pass_filter_keeps_what_is_below_its_cutoff() {
        assert!(near(gain(FilterMode::LowPass, 1_000.0, 0.0, 100.0), 1.0));
        assert!(near(gain(FilterMode::LowPass, 1_000.0, 0.0, 1_000.0), 0.5));
        // 12 dB an octave: about (1000 / 8000)^2 three octaves above.
        assert!(gain(FilterMode::LowPass, 1_000.0, 0.0, 8_000.0) < 0.02);
    }

    #[test]
    fn a_high_pass_filter_keeps_what_is_above_its_cutoff() {
        assert!(near(
            gain(FilterMode::HighPass, 1_000.0, 0.0, 10_000.0),
            1.0
        ));
        assert!(near(gain(FilterMode::HighPass, 1_000.0, 0.0, 1_000.0), 0.5));
        assert!(gain(FilterMode::HighPass, 1_000.0, 0.0, 125.0) < 0.02);
    }

    #[test]
    fn a_band_pass_filter_keeps_what_is_near_its_cutoff() {
        assert!(near(gain(FilterMode::BandPass, 1_000.0, 0.0, 1_000.0), 1.0));
        for far in [62.5, 16_000.0] {
            assert!(
                gain(FilterMode::BandPass, 1_000.0, 0.0, far) < 0.15,
                "{far}"
            );
        }
        // Resonance narrows the band: the same distance is let through less.
        let wide = gain(FilterMode::BandPass, 1_000.0, 0.0, 1_500.0);
        let narrow = gain(FilterMode::BandPass, 1_000.0, 0.9, 1_500.0);
        assert!(narrow < 0.3 * wide, "{wide} {narrow}");
    }

    #[test]
    fn resonance_raises_the_cutoff() {
        assert!(near(gain(FilterMode::LowPass, 1_000.0, 0.9, 1_000.0), 5.0));
        assert!(near(gain(FilterMode::HighPass, 1_000.0, 0.9, 1_000.0), 5.0));
    }

    #[test]
    fn the_cutoff_is_kept_in_range_and_moves_without_a_jump() {
        let mut filter = Filter::new(FilterMode::LowPass, 1e9, f32::NAN, RATE);
        assert_eq!(filter.cutoff(), RATE as f32 * HIGHEST_CUTOFF);
        filter.set_cutoff(-5.0);
        assert_eq!(filter.cutoff(), LOWEST_CUTOFF);
        filter.set_cutoff(f32::NAN);
        assert_eq!(filter.cutoff(), RATE as f32 * HIGHEST_CUTOFF);
        // A constant through a low-pass filter whose cutoff moves at every sample stays put.
        let mut moving = Filter::new(FilterMode::LowPass, 200.0, 0.5, RATE);
        let mut last = 0.0;
        for i in 0..RATE {
            moving.set_cutoff(200.0 + (i % 4_800) as f32);
            last = moving.process(0.5);
        }
        assert!((last - 0.5).abs() < 1e-3, "{last}");
    }
}
