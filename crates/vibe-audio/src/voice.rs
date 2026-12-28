//! The samples that one playing sound gives to the mixer, with the gains of its channels.
//!
//! The engine writes the gains of a voice in the frame ([`Controls`]); the thread of the
//! sound device reads them for each sample and moves to them smoothly, so that a sound that
//! moves gives no clicks.

use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};

use crate::sound::Sound;

/// A decoded sound, played once or in a loop.
pub(crate) struct Samples {
    sound: Arc<Sound>,
    next: usize,
    looped: bool,
}

impl Samples {
    pub(crate) fn new(sound: Arc<Sound>, looped: bool) -> Self {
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

/// The gains of the left and the right channel of a voice, its speed, and whether it fades
/// out, which the engine writes and the thread of the device reads.
#[derive(Debug)]
pub(crate) struct Controls {
    left: AtomicU32,
    right: AtomicU32,
    speed: AtomicU32,
    fading: AtomicBool,
    held: AtomicBool,
    unheard: AtomicBool,
}

impl Controls {
    pub(crate) fn new(gains: (f32, f32), speed: f32) -> Self {
        Self {
            left: AtomicU32::new(gains.0.to_bits()),
            right: AtomicU32::new(gains.1.to_bits()),
            speed: AtomicU32::new(speed.to_bits()),
            fading: AtomicBool::new(false),
            held: AtomicBool::new(false),
            unheard: AtomicBool::new(false),
        }
    }

    /// Holds the playhead for explicit pause or an inactive entity.
    pub(crate) fn hold(&self, held: bool) {
        self.held.store(held, Ordering::Relaxed);
    }

    pub(crate) fn held(&self) -> bool {
        self.held.load(Ordering::Relaxed)
    }

    /// With the listener suspended the source advances, but no old spatial gain
    /// should reach the mixer, even while the gains are moving towards zero.
    pub(crate) fn set_unheard(&self, unheard: bool) {
        self.unheard.store(unheard, Ordering::Relaxed);
    }

    /// Fades the voice out over [`FADE_TIME`], after which it ends.
    pub(crate) fn fade_out(&self) {
        self.fading.store(true, Ordering::Relaxed);
    }

    fn is_fading(&self) -> bool {
        self.fading.load(Ordering::Relaxed)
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

/// Silence at the mix rate, after resampling. Holding the decoder alone would
/// still play samples buffered by the rate converter. The normal player polls
/// pause periodically, which can also let part of a buffer through.
pub(crate) struct Playback {
    samples: rodio::source::UniformSourceIterator<Voice>,
    controls: Arc<Controls>,
    right: bool,
    held: bool,
    unheard: bool,
}

impl Playback {
    pub(crate) fn new(voice: Voice, rate: SampleRate) -> Self {
        Self {
            controls: voice.controls.clone(),
            samples: rodio::source::UniformSourceIterator::new(voice, STEREO, rate),
            right: false,
            held: false,
            unheard: false,
        }
    }
}

impl Iterator for Playback {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if !self.right {
            self.held = self.controls.held();
            self.unheard = self.controls.unheard.load(Ordering::Relaxed);
        }
        self.right = !self.right;
        if self.held {
            return Some(0.0);
        }
        let sample = self.samples.next()?;
        Some(if self.unheard { 0.0 } else { sample })
    }
}

impl Source for Playback {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        STEREO
    }

    fn sample_rate(&self) -> SampleRate {
        self.samples.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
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

/// The time in which a voice that gives way to another fades from its level to silence, in
/// a straight line: long enough that the end is no click, short enough that the voice is
/// soon free.
const FADE_TIME: f32 = 0.005;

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
    /// The frames of the fade out, and how many of them were given. The factor of a frame
    /// is 1 until the voice gives way, then goes down to 0 in a straight line.
    fade_frames: u32,
    faded: u32,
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
            fade_frames: ((FADE_TIME * file_rate.get() as f32).round() as u32).max(1),
            faded: 0,
            right: 0.0,
            in_frame: false,
            given: 0,
            done: false,
        }
    }

    /// Reads the next frame of the file and gives its left sample, or `None` at the end or
    /// when the fade out is over.
    fn next_frame(&mut self) -> Option<f32> {
        let mut fade = 1.0;
        if self.controls.is_fading() {
            self.faded += 1;
            if self.faded >= self.fade_frames {
                return None;
            }
            fade = 1.0 - self.faded as f32 / self.fade_frames as f32;
        }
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
        self.right = right * self.gains.1 * fade;
        Some(left * self.gains.0 * fade)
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

    fn decoded(samples: Vec<f32>, channels: u16) -> Arc<Sound> {
        Arc::new(Sound {
            samples,
            channels: NonZero::new(channels).expect("not zero"),
            rate: NonZero::new(1000).expect("not zero"),
            made: None,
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
    fn a_voice_that_fades_out_goes_down_in_a_straight_line_and_ends() {
        let controls = Arc::new(Controls::new((1.0, 1.0), 1.0));
        // 1000 frames a second: the fade takes 5 frames.
        let samples = Samples::new(decoded(vec![1.0; 100], 1), true);
        let mut voice = Voice::new(Box::new(samples), false, controls.clone());
        assert_eq!(voice.next(), Some(1.0));
        assert_eq!(voice.next(), Some(1.0));
        controls.fade_out();
        let rest: Vec<f32> = voice.by_ref().step_by(2).collect();
        let expected = [0.8, 0.6, 0.4, 0.2];
        assert_eq!(rest.len(), expected.len(), "{rest:?}");
        for (got, want) in rest.iter().zip(expected) {
            assert!((got - want).abs() < 1e-5, "{rest:?}");
        }
        assert_eq!(voice.next(), None);
        assert_eq!(voice.current_span_len(), Some(0));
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
