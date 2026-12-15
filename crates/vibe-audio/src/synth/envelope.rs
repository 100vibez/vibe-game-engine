//! The level of an envelope at each sample.

use super::description::Envelope;

/// The shortest attack, decay and release is one of this many parts of a second: 1 ms. A level
/// that jumps is a click; from silence to full in 1 ms is the steepest that a computed sound
/// takes. A division of the rate by it is exact, where a product with 0.001 is not.
const SHORTEST_RAMPS_IN_A_SECOND: f64 = 1000.0;

/// `value`, or `default` if it is not a finite number.
pub(crate) fn finite(value: f32, default: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        default
    }
}

/// `seconds` as a number of samples at `rate`, at least `shortest`. Not a finite number is
/// `default`, and less than 0 is 0.
pub(crate) fn samples(seconds: f32, default: f32, rate: f32, shortest: u64) -> u64 {
    let seconds = finite(seconds, default).max(0.0);
    ((f64::from(seconds) * f64::from(rate)).round() as u64).max(shortest)
}

/// An [`Envelope`] in samples: the level of each sample, from silence at the first to silence
/// at the last, with no step steeper than from silence to full in 1 ms.
///
/// ```
/// use vibe_audio::Envelope;
/// use vibe_audio::synth::EnvelopeLevels;
///
/// // The level of a hit that falls away: an impact, a footstep.
/// let hit = Envelope { attack: 0.001, decay: 0.08, sustain: 0.0, hold: 0.0, release: 0.001 };
/// let levels = EnvelopeLevels::new(&hit, 48_000);
/// assert_eq!(levels.sample_count(), 48 + 3_840 + 48);
/// assert_eq!(levels.level(48), 1.0);
/// assert_eq!(levels.level(levels.sample_count() - 1), 0.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeLevels {
    attack: u64,
    decay: u64,
    hold: u64,
    release: u64,
    sustain: f32,
}

impl EnvelopeLevels {
    /// The levels of `envelope` at `rate` samples a second. Attack, decay and release take
    /// at least 1 ms; a time that is not a finite number is its default.
    #[must_use]
    pub fn new(envelope: &Envelope, rate: u32) -> Self {
        let rate = rate.max(1) as f32;
        let defaults = Envelope::default();
        let ramp = (f64::from(rate) / SHORTEST_RAMPS_IN_A_SECOND)
            .ceil()
            .max(1.0) as u64;
        Self {
            attack: samples(envelope.attack, defaults.attack, rate, ramp),
            decay: samples(envelope.decay, defaults.decay, rate, ramp),
            hold: samples(envelope.hold, defaults.hold, rate, 0),
            release: samples(envelope.release, defaults.release, rate, ramp),
            sustain: finite(envelope.sustain, defaults.sustain).clamp(0.0, 1.0),
        }
    }

    /// The samples from the start to the end of the release.
    #[must_use]
    pub fn sample_count(&self) -> u64 {
        self.attack
            .saturating_add(self.decay)
            .saturating_add(self.hold)
            .saturating_add(self.release)
    }

    /// The level of sample `index`, from 0 to 1: 0 at the first sample, rising in the attack,
    /// falling to the sustain in the decay, held, and 0 at the last sample of the release and
    /// after it.
    #[must_use]
    pub fn level(&self, index: u64) -> f32 {
        if index < self.attack {
            return index as f32 / self.attack as f32;
        }
        let index = index - self.attack;
        if index < self.decay {
            return 1.0 - (1.0 - self.sustain) * index as f32 / self.decay as f32;
        }
        let index = index - self.decay;
        if index < self.hold {
            return self.sustain;
        }
        let index = (index - self.hold + 1).min(self.release);
        self.sustain * (1.0 - index as f32 / self.release as f32)
    }
}
