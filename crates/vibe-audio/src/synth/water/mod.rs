//! Rising, damped bubbles and short noise bursts used by water sounds.
use super::math::{exp, pow, sin_turns};
use super::random::Random;
use super::{Filter, FilterMode};

mod continuous;
mod fire;
#[cfg(test)]
mod render;
mod splash;
pub(crate) use continuous::{Drips, Pour, Stream};
pub(crate) use fire::Fire;
pub(crate) use splash::Splash;

pub(super) fn uniform(random: &mut Random, low: f32, high: f32) -> f32 {
    low + (high - low) * (random.signed() + 1.0) * 0.5
}

/// A ringing bubble with Minnaert frequency and van den Doel's decay and pitch rise.
pub(super) struct Bubble {
    rate: f32,
    frequency: f32,
    decay: f32,
    rise: f32,
    phase: f32,
    envelope: f32,
    fall: f32,
    at: u32,
    left: u32,
    attack: u32,
    delay: u32,
}

impl Bubble {
    pub(super) fn new(radius: f32, rise: f32, gain: f32, rate: u32, delay: u32) -> Self {
        let frequency = 3.0 / radius;
        let decay = 0.13 * frequency + 0.0072 * pow(frequency, 1.5);
        let left = (7.600_902 / decay * rate as f32).ceil() as u32;
        Self {
            rate: rate as f32,
            frequency,
            decay,
            rise,
            phase: 0.0,
            envelope: gain,
            fall: exp(-decay / rate as f32),
            at: 0,
            left,
            attack: (0.0004 * rate as f32) as u32 + 2,
            delay,
        }
    }

    fn pitch(&self) -> f32 {
        self.frequency * (1.0 + self.rise * self.decay * self.at as f32 / self.rate)
    }

    pub(super) fn remaining(&self) -> u32 {
        self.delay + self.left
    }

    pub(super) fn sample(&mut self) -> f32 {
        if self.delay > 0 {
            self.delay -= 1;
            return 0.0;
        }
        if self.left == 0 {
            return 0.0;
        }
        self.phase += (self.pitch() / self.rate).min(0.45);
        self.phase -= super::math::floor(self.phase);
        let attack = ((self.at + 1) as f32 / self.attack as f32).min(1.0);
        let sample = self.envelope * attack * sin_turns(self.phase);
        self.envelope *= self.fall;
        self.at += 1;
        self.left -= 1;
        sample
    }
}

/// A finite burst of exponentially decaying noise through a band.
pub(super) struct Burst {
    filter: Filter,
    random: Random,
    envelope: f32,
    decay: f32,
    left: u32,
    tail: u32,
    delay: u32,
}

impl Burst {
    pub(super) fn new(
        seed: u64,
        centre: f32,
        seconds: f32,
        gain: f32,
        rate: u32,
        delay: u32,
    ) -> Self {
        let left = (seconds * rate as f32).round().max(1.0) as u32;
        Self {
            filter: Filter::new(FilterMode::BandPass, centre, 0.375, rate),
            random: Random::new(seed),
            envelope: gain,
            decay: exp(-6.0 / left as f32),
            left,
            tail: 0,
            delay,
        }
    }

    pub(super) fn with_ring(mut self, centre: f32, q: f32, rate: u32) -> Self {
        self.filter = Filter::new(FilterMode::BandPass, centre, 1.0 - 0.5 / q, rate);
        self.tail = (0.0042 * rate as f32).round() as u32;
        self
    }

    pub(super) fn remaining(&self) -> u32 {
        self.delay + self.left + self.tail
    }

    pub(super) fn sample(&mut self) -> f32 {
        if self.delay > 0 {
            self.delay -= 1;
            return 0.0;
        }
        if self.left == 0 {
            if self.tail == 0 {
                return 0.0;
            }
            self.tail -= 1;
            return self.filter.process(0.0);
        }
        let sample = self.filter.process(self.random.signed() * self.envelope);
        self.envelope *= self.decay;
        self.left -= 1;
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_audio_027_bubbles_rise_and_decay() {
        let mut bubble = Bubble::new(0.004, 0.25, 1.0, 48000, 0);
        assert!((bubble.pitch() - 750.0).abs() < 0.01);
        let at = (48000.0 / bubble.decay).round() as u32;
        for _ in 0..at {
            bubble.sample();
        }
        assert!((bubble.pitch() / 937.5 - 1.0).abs() < 0.01);
        assert!((bubble.envelope / exp(-1.0) - 1.0).abs() < 0.01);
    }
}
