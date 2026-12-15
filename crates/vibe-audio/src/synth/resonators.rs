//! A bank of damped two-pole resonators, one for each mode of an object, kept in groups of
//! eight so that a group can be computed with vector instructions.

use super::math::{exp, sin_turns};

/// Resonators computed side by side.
const LANES: usize = 8;

/// `ln(10^5)`: a mode is 100 dB down after `LN_100_DB / decay` seconds.
const LN_100_DB: f32 = 11.512_925;

/// One mode of an object: a frequency, a decay and an amplitude.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mode {
    /// Hz.
    pub freq: f32,
    /// Per second: the amplitude falls by e in `1 / decay` seconds.
    pub decay: f32,
    /// The amplitude that a force of unit area gives, with its sign.
    pub amplitude: f32,
}

/// The modes of one sound, each a two-pole resonator driven by one force.
///
/// The modes are sorted by their decay, the slowest first, and grouped in that order. A group
/// stops when its slowest mode is 100 dB down, so the fast modes of a long ring are not
/// computed for seconds, and their values never sink to the denormal numbers, on which a
/// processor is many times slower (measured in the study of ADR-0124).
pub(crate) struct Resonators {
    c1: Vec<[f32; LANES]>,
    c2: Vec<[f32; LANES]>,
    gain: Vec<[f32; LANES]>,
    y1: Vec<[f32; LANES]>,
    y2: Vec<[f32; LANES]>,
    /// The sample at which each group stops, from the first (the longest) to the last.
    ends: Vec<usize>,
    /// The groups that still sound: the first `active` ones.
    active: usize,
    count: usize,
}

impl Resonators {
    /// The resonators of `modes` at `rate` samples a second, driven by a force that lasts
    /// `force_length` samples.
    pub(crate) fn new(mut modes: Vec<Mode>, rate: f32, force_length: usize) -> Self {
        modes.sort_by(|a, b| a.decay.total_cmp(&b.decay));
        let ends: Vec<usize> = modes
            .chunks(LANES)
            .map(|group| force_length + (rate * LN_100_DB / group[0].decay.max(0.1)) as usize)
            .collect();
        let zeros = vec![[0.0; LANES]; ends.len()];
        let mut bank = Self {
            c1: zeros.clone(),
            c2: zeros.clone(),
            gain: zeros.clone(),
            y1: zeros.clone(),
            y2: zeros,
            active: ends.len(),
            ends,
            count: modes.len(),
        };
        for (index, mode) in modes.iter().enumerate() {
            let (group, lane) = (index / LANES, index % LANES);
            let r = exp(-mode.decay / rate);
            let turns = mode.freq / rate;
            bank.c1[group][lane] = 2.0 * r * sin_turns(turns + 0.25);
            bank.c2[group][lane] = -r * r;
            bank.gain[group][lane] = mode.amplitude * sin_turns(turns);
        }
        bank
    }

    /// The number of modes.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// The samples until the last group stops.
    pub(crate) fn length(&self) -> usize {
        self.ends.first().copied().unwrap_or(0)
    }

    /// The sum of the modes at sample `at`, driven by `force`.
    pub(crate) fn process(&mut self, at: usize, force: f32) -> f32 {
        while self.active > 0 && self.ends[self.active - 1] <= at {
            self.active -= 1;
        }
        let n = self.active;
        let mut sum = [0.0_f32; LANES];
        for (((c1, c2), gain), (y1, y2)) in self.c1[..n]
            .iter()
            .zip(&self.c2[..n])
            .zip(&self.gain[..n])
            .zip(self.y1[..n].iter_mut().zip(self.y2[..n].iter_mut()))
        {
            for lane in 0..LANES {
                let y = c1[lane] * y1[lane] + c2[lane] * y2[lane] + gain[lane] * force;
                y2[lane] = y1[lane];
                y1[lane] = y;
                sum[lane] += y;
            }
        }
        sum.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    #[test]
    fn a_mode_rings_at_its_frequency_and_decays_at_its_rate() {
        let mode = Mode {
            freq: 1_000.0,
            decay: 20.0,
            amplitude: 0.5,
        };
        let mut bank = Resonators::new(vec![mode], RATE, 1);
        let out: Vec<f32> = (0..bank.length())
            .map(|at| bank.process(at, if at == 0 { 1.0 } else { 0.0 }))
            .collect();
        // A unit impulse gives the amplitude of the mode.
        let first = out[..48].iter().fold(0.0_f32, |p, s| p.max(s.abs()));
        assert!((first - 0.5).abs() < 0.01, "{first}");
        // After 0.1 s it is e^-2 of that.
        let later = out[4_800..4_848]
            .iter()
            .fold(0.0_f32, |p, s| p.max(s.abs()));
        assert!((later / first - (-2.0_f32).exp()).abs() < 0.01, "{later}");
        // 1000 Hz: 100 crossings upwards in 0.1 s.
        let ups = out[..4_800]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        assert!((99..=101).contains(&ups), "{ups}");
        // It stops when it is 100 dB down: after ln(10^5) / 20 s.
        assert_eq!(bank.length(), 1 + (RATE * LN_100_DB / 20.0) as usize);
    }

    #[test]
    fn groups_stop_from_the_fastest_and_the_bank_counts_its_modes() {
        let modes: Vec<Mode> = (0..20)
            .map(|i| Mode {
                freq: 200.0 + 100.0 * i as f32,
                decay: 10.0 + 10.0 * i as f32,
                amplitude: 0.1,
            })
            .collect();
        let mut bank = Resonators::new(modes, RATE, 4);
        assert_eq!(bank.count(), 20);
        assert_eq!(bank.ends.len(), 3);
        assert!(bank.ends.windows(2).all(|w| w[0] > w[1]));
        let last = bank.ends[2];
        bank.process(last, 0.0);
        assert_eq!(bank.active, 2);
    }
}
