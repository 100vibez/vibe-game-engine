//! A stereo source. Only the mixer owns the filters, glides and sample clock.
use super::{Arc, AtomicU64, Kind, Ordering, Weather};
use crate::synth::water::{Drips, Fire, Pour, Stream};
use crate::synth::weather::{Glide, Rain, Wind};
use rodio::{ChannelCount, SampleRate, Source};
use std::time::Duration;

enum Model {
    Rain(Box<Rain>),
    Wind(Box<Wind>),
    Drip(Box<Drips>),
    Stream(Box<Stream>),
    Pour(Box<Pour>),
    Fire(Box<Fire>),
}

pub(super) struct Samples {
    model: Model,
    kind: Kind,
    target: Arc<AtomicU64>,
    a: Glide,
    b: Glide,
    rate: SampleRate,
    frames: u32,
    left: u32,
    buffer: Arc<AtomicU64>,
    last: u64,
    gain: f32,
    fade: Option<u32>,
    right: Option<f32>,
    #[cfg(test)]
    applied: [f32; 3],
}

impl Samples {
    pub(super) fn new(
        kind: Kind,
        rate: SampleRate,
        seed: u64,
        target: Arc<AtomicU64>,
        weather: &Weather,
    ) -> Self {
        let model = match kind {
            Kind::Rain => Model::Rain(Box::new(Rain::new(seed, rate.get()))),
            Kind::Wind => Model::Wind(Box::new(Wind::new(seed, rate.get()))),
            Kind::Drip => Model::Drip(Box::new(Drips::new(seed, rate.get()))),
            Kind::Stream => Model::Stream(Box::new(Stream::new(seed, rate.get()))),
            Kind::Pour => Model::Pour(Box::new(Pour::new(seed, rate.get()))),
            Kind::Fire => Model::Fire(Box::new(Fire::new(seed, rate.get()))),
        };
        Self {
            model,
            kind,
            target,
            a: Glide::new(rate.get()),
            b: Glide::new(rate.get()),
            rate,
            frames: weather.frames,
            left: 0,
            buffer: weather.buffer.clone(),
            last: u64::MAX,
            gain: 0.,
            fade: None,
            right: None,
            #[cfg(test)]
            applied: [0.; 3],
        }
    }

    fn boundary(&mut self) -> bool {
        if self.frames == 0 {
            let buffer = self.buffer.load(Ordering::Relaxed);
            let changed = buffer != self.last;
            self.last = buffer;
            return changed;
        }
        let start = self.left == 0;
        if start {
            self.left = self.frames;
        }
        self.left -= 1;
        start
    }

    fn read(&mut self) {
        let word = self.target.load(Ordering::Relaxed);
        let a = f32::from_bits(word as u32);
        if a.is_nan() {
            self.fade = Some(self.fade_frames() as u32);
            return;
        }
        let top = self.kind.maximum();
        self.a.set(a, top);
        self.b.set(f32::from_bits((word >> 32) as u32), 1.);
    }

    fn fade_frames(&self) -> f32 {
        (self.rate.get() as f32 * 0.005).round().max(1.)
    }

    fn frame(&mut self) -> Option<[f32; 2]> {
        if self.fade.is_none() && self.boundary() {
            self.read();
        }
        let gain = if let Some(left) = self.fade {
            if left <= 1 || self.gain == 0. {
                return None;
            }
            self.fade = Some(left - 1);
            self.gain * (left - 1) as f32 / self.fade_frames()
        } else {
            let gain = self.gain;
            self.gain += (1. - gain) / self.fade_frames();
            gain
        };
        let a = self.a.advance();
        let b = self.b.advance();
        #[cfg(test)]
        {
            self.applied = [a, b, gain];
        }
        let pair = match &mut self.model {
            Model::Rain(rain) => rain.frame(a),
            Model::Wind(wind) => wind.frame(a, b),
            Model::Drip(drips) => drips.frame(a),
            Model::Stream(stream) => stream.frame(a),
            Model::Pour(pour) => pour.frame(a, b),
            Model::Fire(fire) => fire.frame(a),
        };
        Some(pair.map(|x| x * gain))
    }
}

impl Iterator for Samples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        let [left, right] = self.frame()?;
        self.right = Some(right);
        Some(left)
    }
}

impl Source for Samples {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        crate::voice::STEREO
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests;
