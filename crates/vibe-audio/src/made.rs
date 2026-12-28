//! A sound whose samples a game computes while they play (REQ-AUDIO-031): the engine of a
//! car, whose pulses follow the turns that the game has now.
//!
//! The game gives a function that starts a play, and the engine calls what it returns for
//! each frame on the thread of the sound device. The rest, from the volume to the limit on
//! voices, is that of every [`Sound`](crate::Sound).

use std::sync::Arc;
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};

use crate::voice::STEREO;

/// Gives the next frame of a play, its left and its right sample, or `None` at its end.
pub(crate) type Frames = Box<dyn FnMut() -> Option<[f32; 2]> + Send>;

/// Starts a play at a number of frames a second.
pub(crate) type Make = Arc<dyn Fn(u32) -> Frames + Send + Sync>;

/// One play of a sound that a game makes, as the mixer reads a file.
pub(crate) struct Made {
    make: Make,
    frames: Frames,
    rate: SampleRate,
    looped: bool,
    /// The right sample of the frame whose left sample was given.
    right: Option<f32>,
}

impl Made {
    /// A play at the rate of the output, so that the mixer does not convert it.
    pub(crate) fn new(make: Make, rate: SampleRate, looped: bool) -> Self {
        Self {
            frames: make(rate.get()),
            make,
            rate,
            looped,
            right: None,
        }
    }

    /// The next frame. A looped play that has ended starts once more: a function that gives
    /// no frame at all ends, and does not hold the thread of the device.
    fn frame(&mut self) -> Option<[f32; 2]> {
        let next = (self.frames)();
        if next.is_some() || !self.looped {
            return next;
        }
        self.frames = (self.make)(self.rate.get());
        (self.frames)()
    }
}

impl Iterator for Made {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        // A sample that is not a number would stay in the filters of the output.
        let [left, right] = self.frame()?.map(|x| if x.is_finite() { x } else { 0.0 });
        self.right = Some(right);
        Some(left)
    }
}

impl Source for Made {
    fn current_span_len(&self) -> Option<usize> {
        None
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
