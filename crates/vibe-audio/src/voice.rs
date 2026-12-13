//! The samples that one playing sound gives to the mixer, with the gains of its channels.
//!
//! The engine writes the gains of a voice in the frame ([`Controls`]); the thread of the
//! sound device reads them for each sample and moves to them smoothly, so that a sound that
//! moves gives no clicks.

use std::num::NonZero;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};

/// The samples of a sound that is decoded at once: interleaved, with their channels and rate.
pub(crate) struct Decoded {
    pub samples: Vec<f32>,
    pub channels: ChannelCount,
    pub rate: SampleRate,
}

/// A decoded sound, played once or in a loop.
pub(crate) struct Samples {
    sound: Arc<Decoded>,
    next: usize,
    looped: bool,
}

impl Samples {
    pub(crate) fn new(sound: Arc<Decoded>, looped: bool) -> Self {
        Self {
            sound,
            next: 0,
            looped,
        }
    }
}

impl Iterator for Samples {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let samples = &self.sound.samples;
        if self.next >= samples.len() {
            if !self.looped || samples.is_empty() {
                return None;
            }
            self.next = 0;
        }
        let sample = samples[self.next];
        self.next += 1;
        Some(sample)
    }
}

impl Source for Samples {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.sound.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.sound.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The gains of the left and the right channel of a voice and its speed, which the engine
/// writes and the thread of the device reads.
#[derive(Debug)]
pub(crate) struct Controls {
    left: AtomicU32,
    right: AtomicU32,
    speed: AtomicU32,
}

impl Controls {
    pub(crate) fn new(gains: (f32, f32), speed: f32) -> Self {
        Self {
            left: AtomicU32::new(gains.0.to_bits()),
            right: AtomicU32::new(gains.1.to_bits()),
            speed: AtomicU32::new(speed.to_bits()),
        }
    }

    pub(crate) fn set_speed(&self, speed: f32) {
        self.speed.store(speed.to_bits(), Ordering::Relaxed);
    }

    fn speed(&self) -> f32 {
        f32::from_bits(self.speed.load(Ordering::Relaxed))
    }

    pub(crate) fn set(&self, gains: (f32, f32)) {
        self.left.store(gains.0.to_bits(), Ordering::Relaxed);
        self.right.store(gains.1.to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> (f32, f32) {
        let left = f32::from_bits(self.left.load(Ordering::Relaxed));
        let right = f32::from_bits(self.right.load(Ordering::Relaxed));
        (left, right)
    }
}

/// The number of frames in a span of a voice. At a span's end the mixer reads the rate
/// again, so a change of pitch is heard within this many frames of the file (11 ms at
/// 48 kHz).
const SPAN_FRAMES: usize = 512;

/// Two channels: what a voice gives, and what the output mixes.
pub(crate) const STEREO: ChannelCount = match NonZero::new(2) {
    Some(two) => two,
    None => unreachable!(),
};

/// The time in which a gain moves about two thirds of the way to a new value.
const GAIN_TIME: f32 = 0.005;

/// One playing sound: the samples of its file, made stereo, with the gains of [`Controls`].
pub(crate) struct Voice {
    inner: Box<dyn Source + Send>,
    channels: usize,
    /// The rate of the file.
    file_rate: SampleRate,
    /// The rate of the span: the rate of the file times the speed. A faster rate is a
    /// higher pitch.
    rate: SampleRate,
    to_mono: bool,
    controls: Arc<Controls>,
    gains: (f32, f32),
    /// The share of the way to the new gains that each frame goes.
    step: f32,
    right: f32,
    /// Whether the left sample of the frame was given and the right one is next.
    in_frame: bool,
    given: usize,
    done: bool,
}

impl Voice {
    /// A voice of `inner`. A voice `to_mono` mixes the channels of a stereo file into one
    /// before the gains, as a sound placed in the world is one point.
    pub(crate) fn new(
        inner: Box<dyn Source + Send>,
        to_mono: bool,
        controls: Arc<Controls>,
    ) -> Self {
        let file_rate = inner.sample_rate();
        let gains = controls.get();
        Self {
            channels: usize::from(inner.channels().get()),
            file_rate,
            rate: rate_at(file_rate, controls.speed()),
            inner,
            to_mono,
            controls,
            gains,
            step: (1.0 / (GAIN_TIME * file_rate.get() as f32)).min(1.0),
            right: 0.0,
            in_frame: false,
            given: 0,
            done: false,
        }
    }

    /// Reads the next frame of the file and gives its left sample, or `None` at the end.
    fn next_frame(&mut self) -> Option<f32> {
        let first = self.inner.next()?;
        let second = if self.channels > 1 {
            self.inner.next().unwrap_or(0.0)
        } else {
            first
        };
        for _ in 2..self.channels {
            self.inner.next();
        }
        let (mut left, mut right) = (first, second);
        if self.to_mono {
            left = f32::midpoint(first, second);
            right = left;
        }
        let target = self.controls.get();
        self.gains.0 += (target.0 - self.gains.0) * self.step;
        self.gains.1 += (target.1 - self.gains.1) * self.step;
        self.right = right * self.gains.1;
        Some(left * self.gains.0)
    }
}

impl Iterator for Voice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.done {
            return None;
        }
        let sample = if self.in_frame {
            Some(self.right)
        } else {
            self.next_frame()
        };
        let Some(sample) = sample else {
            self.done = true;
            return None;
        };
        self.in_frame = !self.in_frame;
        self.given = (self.given + 1) % (SPAN_FRAMES * 2);
        if self.given == 0 {
            self.rate = rate_at(self.file_rate, self.controls.speed());
        }
        Some(sample)
    }
}

impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        if self.done {
            return Some(0);
        }
        Some(SPAN_FRAMES * 2 - self.given)
    }

    fn channels(&self) -> ChannelCount {
        STEREO
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The rate at which a file of `rate` plays at `speed`.
fn rate_at(rate: SampleRate, speed: f32) -> SampleRate {
    let faster = (rate.get() as f32 * speed).round();
    NonZero::new(faster as u32).unwrap_or(NonZero::<u32>::MIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(samples: Vec<f32>, channels: u16) -> Arc<Decoded> {
        Arc::new(Decoded {
            samples,
            channels: NonZero::new(channels).expect("not zero"),
            rate: NonZero::new(1000).expect("not zero"),
        })
    }

    #[test]
    fn a_mono_sound_is_given_to_both_channels_with_their_gains() {
        let controls = Arc::new(Controls::new((0.5, 2.0), 1.0));
        let samples = Samples::new(decoded(vec![1.0, -1.0], 1), false);
        let voice = Voice::new(Box::new(samples), false, controls);
        assert_eq!(voice.channels().get(), 2);
        assert_eq!(voice.collect::<Vec<_>>(), [0.5, 2.0, -0.5, -2.0]);
    }

    #[test]
    fn a_stereo_sound_is_mixed_to_one_channel_for_the_world() {
        let controls = Arc::new(Controls::new((1.0, 1.0), 1.0));
        let samples = Samples::new(decoded(vec![1.0, 0.0], 2), false);
        let voice = Voice::new(Box::new(samples), true, controls);
        assert_eq!(voice.collect::<Vec<_>>(), [0.5, 0.5]);
    }

    #[test]
    fn a_looped_sound_starts_again() {
        let samples = Samples::new(decoded(vec![1.0, 2.0], 1), true);
        assert_eq!(
            samples.take(5).collect::<Vec<_>>(),
            [1.0, 2.0, 1.0, 2.0, 1.0]
        );
    }
}
