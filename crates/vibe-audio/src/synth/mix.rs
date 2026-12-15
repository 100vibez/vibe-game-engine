//! A sum of a few sounds, each from its own sample and with its own gain.

/// One sound of a [`Mix`].
struct Part {
    start: u64,
    gain: f32,
    samples: Box<dyn Iterator<Item = f32> + Send>,
    ended: bool,
}

/// The sum of a few sounds, sample by sample: a thump under a crack, a hiss over a tone. Each
/// part starts at its own sample and has its own gain. The mix ends when every part has
/// ended; a part that never ends, as a [`Noise`](super::Noise), keeps it going.
///
/// ```
/// use vibe_audio::synth::{ComputedVoice, Mix};
/// use vibe_audio::{SoundDescription, Wave};
///
/// // A landing: a low thump, and a puff of noise 5 ms later.
/// let thump = SoundDescription { wave: Wave::Triangle, pitch: 150.0, slide: -8.0, ..Default::default() };
/// let puff = SoundDescription { wave: Wave::Noise, pitch: 3_000.0, cutoff: Some(2_200.0), ..Default::default() };
/// let landing: Vec<f32> = Mix::new()
///     .with(0, 1.0, ComputedVoice::new(&thump, 1, 48_000))
///     .with(240, 0.6, ComputedVoice::new(&puff, 1, 48_000))
///     .collect();
/// let (thump, puff) = (thump.render(1, 48_000).len(), puff.render(1, 48_000).len());
/// assert_eq!(landing.len(), thump.max(240 + puff));
/// ```
#[derive(Default)]
pub struct Mix {
    parts: Vec<Part>,
    index: u64,
}

impl Mix {
    /// A mix without parts, which ends at once.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `samples`, from the sample `start` of the mix on, times `gain`.
    pub fn add(
        &mut self,
        start: u64,
        gain: f32,
        samples: impl Iterator<Item = f32> + Send + 'static,
    ) {
        self.parts.push(Part {
            start: start.max(self.index),
            gain,
            samples: Box::new(samples),
            ended: false,
        });
    }

    /// The mix with `samples` added, from the sample `start` on, times `gain`.
    #[must_use]
    pub fn with(
        mut self,
        start: u64,
        gain: f32,
        samples: impl Iterator<Item = f32> + Send + 'static,
    ) -> Self {
        self.add(start, gain, samples);
        self
    }
}

impl Iterator for Mix {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.parts.iter().all(|part| part.ended) {
            return None;
        }
        let mut sum = 0.0;
        for part in self
            .parts
            .iter_mut()
            .filter(|p| !p.ended && p.start <= self.index)
        {
            match part.samples.next() {
                Some(sample) => sum += sample * part.gain,
                None => part.ended = true,
            }
        }
        self.index += 1;
        // A part that ended in this sample may have been the last.
        if self.parts.iter().all(|part| part.ended) {
            return None;
        }
        Some(sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(len: usize) -> impl Iterator<Item = f32> + Send {
        (1..=len).map(|i| i as f32)
    }

    #[test]
    fn parts_are_summed_from_their_start_with_their_gain() {
        let mixed: Vec<f32> = Mix::new()
            .with(0, 1.0, ramp(3))
            .with(2, 0.5, ramp(4))
            .collect();
        assert_eq!(mixed, vec![1.0, 2.0, 3.5, 1.0, 1.5, 2.0]);
    }

    #[test]
    fn a_mix_ends_with_its_last_part() {
        assert_eq!(Mix::new().count(), 0);
        assert_eq!(Mix::new().with(5, 1.0, ramp(0)).count(), 5);
        assert_eq!(
            Mix::new()
                .with(0, 1.0, ramp(2))
                .with(10, 1.0, ramp(1))
                .count(),
            11
        );
        let endless = Mix::new().with(0, 1.0, std::iter::repeat(0.25));
        assert_eq!(endless.take(1_000).filter(|s| *s == 0.25).count(), 1_000);
    }

    #[test]
    fn a_part_added_while_it_plays_starts_now_at_the_earliest() {
        let mut mix = Mix::new().with(0, 1.0, ramp(4));
        assert_eq!(mix.next(), Some(1.0));
        assert_eq!(mix.next(), Some(2.0));
        mix.add(0, 10.0, ramp(1));
        assert_eq!(mix.collect::<Vec<f32>>(), vec![13.0, 4.0]);
    }
}
