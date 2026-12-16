//! A sound that the engine computes on the thread of the sound device, for each play, and
//! gives to the same [`Voice`](crate::voice::Voice) as the samples of a file (ADR-0118).
//!
//! Any model of a sound can be played so: it says how to make its samples from a seed and a
//! rate ([`ComputedSource`]), and [`Computed`] gives them to the mixer, mono, at the rate of
//! the output, and starts them again with a new seed when the sound is looped.

use std::num::NonZero;
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};

use crate::synth::random::Random;
use crate::synth::ComputedVoice;
use crate::SoundDescription;

/// One channel: what a computed sound gives.
const MONO: ChannelCount = match NonZero::new(1) {
    Some(one) => one,
    None => unreachable!(),
};

/// A model of a sound whose samples are computed while it plays: a description of a sound
/// from a `.vsound` file, or later a hit on a surface.
pub(crate) trait ComputedSource: Send + 'static {
    /// The samples of one play, mono, one after the other.
    type Samples: Iterator<Item = f32> + Send + 'static;

    /// The samples of the play of `seed` at `rate` samples a second.
    fn samples(&self, seed: u64, rate: u32) -> Self::Samples;
}

impl ComputedSource for SoundDescription {
    type Samples = ComputedVoice;

    fn samples(&self, seed: u64, rate: u32) -> ComputedVoice {
        ComputedVoice::new(self, seed, rate)
    }
}

/// The samples of a [`ComputedSource`] as the mixer reads a file: mono, at the rate of the
/// output, so that the mixer does not convert them.
pub(crate) struct Computed<S: ComputedSource> {
    source: S,
    samples: S::Samples,
    rate: SampleRate,
    /// For a looped sound, the seeds of the plays after the first, drawn from its seed: a
    /// seed gives the same plays again.
    repeats: Option<Random>,
}

impl<S: ComputedSource> Computed<S> {
    /// The sound of `source` for `seed` at `rate`, once or, `looped`, until it is stopped.
    pub(crate) fn new(source: S, seed: u64, rate: SampleRate, looped: bool) -> Self {
        Self {
            samples: source.samples(seed, rate.get()),
            source,
            rate,
            repeats: looped.then(|| Random::new(seed)),
        }
    }
}

impl<S: ComputedSource> Iterator for Computed<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(sample) = self.samples.next() {
            return Some(sample);
        }
        let seed = self.repeats.as_mut()?.next_u64();
        self.samples = self.source.samples(seed, self.rate.get());
        // A play without samples would start again forever: it ends the sound.
        self.samples.next()
    }
}

impl<S: ComputedSource> Source for Computed<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        MONO
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::ImpactVoice;
    use crate::{Envelope, Hit, ImpactDescription};

    const RATE: SampleRate = match NonZero::new(8_000) {
        Some(rate) => rate,
        None => unreachable!(),
    };

    fn blip() -> SoundDescription {
        SoundDescription {
            envelope: Envelope {
                attack: 0.001,
                decay: 0.001,
                sustain: 0.5,
                hold: 0.002,
                release: 0.001,
            },
            vary: crate::Variation {
                pitch: 2.0,
                ..crate::Variation::default()
            },
            ..SoundDescription::default()
        }
    }

    #[test]
    fn a_computed_sound_gives_the_samples_of_its_seed_once() {
        let sound = Computed::new(blip(), 3, RATE, false);
        assert_eq!(sound.channels(), MONO);
        assert_eq!(sound.sample_rate(), RATE);
        assert_eq!(sound.collect::<Vec<_>>(), blip().render(3, RATE.get()));
    }

    #[test]
    fn a_looped_computed_sound_starts_again_with_the_seeds_of_its_seed() {
        let once = blip().render(3, RATE.get()).len();
        let looped: Vec<f32> = Computed::new(blip(), 3, RATE, true)
            .take(3 * once)
            .collect();
        let again: Vec<f32> = Computed::new(blip(), 3, RATE, true)
            .take(3 * once)
            .collect();
        assert_eq!(looped, again);
        assert_eq!(looped[..once], blip().render(3, RATE.get()));
        let mut seeds = Random::new(3);
        let second = blip().render(seeds.next_u64(), RATE.get());
        assert_eq!(looped[once..2 * once], second);
        assert_ne!(looped[..once], looped[once..2 * once]);
    }

    /// A hit of a surface as a source: how the impacts of #977 can play through the same path.
    struct Struck(ImpactDescription);

    impl ComputedSource for Struck {
        type Samples = ImpactVoice;

        fn samples(&self, seed: u64, rate: u32) -> ImpactVoice {
            let hit = Hit {
                speed: 2.0,
                size: self.0.size,
                seed,
            };
            ImpactVoice::new(&self.0, hit, rate)
        }
    }

    #[test]
    fn another_model_plays_through_the_same_source() {
        let wood = ImpactDescription::default();
        let sound = Computed::new(Struck(wood), 5, RATE, false);
        let hit = Hit {
            speed: 2.0,
            size: wood.size,
            seed: 5,
        };
        assert_eq!(sound.collect::<Vec<_>>(), wood.render(hit, RATE.get()));
    }
}
