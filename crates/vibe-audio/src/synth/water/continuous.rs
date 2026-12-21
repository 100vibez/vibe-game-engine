//! Drips, a stream and a vessel being filled.
use super::{uniform, Bubble, Burst};
use crate::synth::math::pow;
use crate::synth::random::Random;
use crate::synth::weather::{Band, Curve};
use crate::synth::{Filter, FilterMode, Noise, NoiseColour};

pub(crate) struct Drips {
    random: Random,
    rate: u32,
    interval: f64,
    elapsed: f64,
    burst: Option<Burst>,
    bubble: Option<Bubble>,
}

impl Drips {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        let interval = f64::from(uniform(&mut random, 5.0 / 7.0, 9.0 / 7.0));
        Self {
            random,
            rate,
            interval,
            elapsed: 0.0,
            burst: None,
            bubble: None,
        }
    }

    fn begin_drop(&mut self) {
        let gain = uniform(&mut self.random, 0.6, 1.0);
        let centre = uniform(&mut self.random, 1500.0, 4000.0);
        let seed = self.random.next_u64();
        self.burst = Some(Burst::new(seed, centre, 0.003, 0.25 * gain, self.rate, 0));
        self.bubble = if uniform(&mut self.random, 0.0, 1.0) < 0.85 {
            let radius = uniform(&mut self.random, 0.0025, 0.0065);
            let rise = uniform(&mut self.random, 0.15, 0.6);
            let delay = (uniform(&mut self.random, 0.002, 0.012) * self.rate as f32).round() as u32;
            Some(Bubble::new(
                radius,
                rise,
                gain * pow(radius / 0.004, 1.2),
                self.rate,
                delay,
            ))
        } else {
            None
        };
    }

    fn advance(&mut self, drops: f32) -> bool {
        self.elapsed += f64::from(drops) / f64::from(self.rate);
        if self.elapsed < self.interval {
            return false;
        }
        self.elapsed -= self.interval;
        self.interval = f64::from(uniform(&mut self.random, 5.0 / 7.0, 9.0 / 7.0));
        true
    }

    pub(crate) fn frame(&mut self, drops: f32) -> [f32; 2] {
        if self.advance(drops) {
            self.begin_drop();
        }
        let burst = self.burst.as_mut().map_or(0.0, Burst::sample);
        let bubble = self.bubble.as_mut().map_or(0.0, Bubble::sample);
        [(burst + bubble) * 0.35; 2]
    }
}

// Bounded storage for the active bubbles, allocated before mixing.
struct Field {
    random: Random,
    rate: u32,
    bubbles: Vec<Bubble>,
    radius: [f32; 2],
    exponent: f32,
    rise: f32,
    power: f32,
}

impl Field {
    fn new(seed: u64, rate: u32, pouring: bool) -> Self {
        Self {
            random: Random::new(seed),
            rate,
            bubbles: Vec::with_capacity(256),
            radius: [if pouring { 0.001 } else { 0.0008 }, 0.008],
            exponent: if pouring { -1.2 } else { -1.0 },
            rise: if pouring { 0.3 } else { 0.25 },
            power: if pouring { 0.9 } else { 0.5 },
        }
    }

    fn radius(&mut self) -> f32 {
        let low = pow(self.radius[0], self.exponent);
        let high = pow(self.radius[1], self.exponent);
        pow(uniform(&mut self.random, low, high), 1.0 / self.exponent)
    }

    fn add(&mut self) {
        if self.bubbles.len() == self.bubbles.capacity() {
            return;
        }
        let radius = self.radius();
        let gain = pow(radius / self.radius[1], self.power) * uniform(&mut self.random, 0.5, 1.0);
        let rise = uniform(&mut self.random, 0.0, self.rise);
        self.bubbles
            .push(Bubble::new(radius, rise, gain, self.rate, 0));
    }

    fn starts(&mut self, number: f32) -> bool {
        uniform(&mut self.random, 0.0, 1.0) < number / self.rate as f32
    }

    fn next(&mut self, number: f32) -> f32 {
        if self.starts(number) {
            self.add();
        }
        let sample = self.bubbles.iter_mut().map(Bubble::sample).sum();
        self.bubbles.retain(|bubble| bubble.remaining() > 0);
        sample
    }
}

struct StreamSide {
    swell: Curve,
    bed: Band,
    field: Field,
}

impl StreamSide {
    fn new(random: &mut Random, rate: u32) -> Self {
        Self {
            swell: Curve::new(random.next_u64(), rate, 0.7, 2),
            bed: Band::new(random.next_u64(), rate, NoiseColour::Pink, 150.0, 1400.0),
            field: Field::new(random.next_u64(), rate, false),
        }
    }

    fn events(flow: f32, swell: f32) -> f32 {
        900.0 * flow * (0.55 + 0.45 * swell)
    }

    fn sample(&mut self, flow: f32) -> f32 {
        let swell = self.swell.next();
        let bed = 0.12 * self.bed.next() * flow * (0.7 + 0.3 * swell);
        self.field.next(Self::events(flow, swell)) + bed
    }
}

pub(crate) struct Stream([StreamSide; 2]);

impl Stream {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        Self(std::array::from_fn(|_| StreamSide::new(&mut random, rate)))
    }

    pub(crate) fn frame(&mut self, flow: f32) -> [f32; 2] {
        let [a, b] = &mut self.0;
        let (a, b) = (a.sample(flow), b.sample(flow));
        [0.75 * a + 0.25 * b, 0.25 * a + 0.75 * b].map(|s| s * 0.07)
    }
}

pub(crate) struct Pour {
    field: Field,
    noise: Noise,
    band: Filter,
    resonance: Filter,
    quiet: u32,
    rate: u32,
}

impl Pour {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        Self {
            field: Field::new(random.next_u64(), rate, true),
            noise: Noise::new(NoiseColour::White, random.next_u64()),
            band: Filter::new(FilterMode::BandPass, 1200.0, 0.0, rate),
            resonance: Filter::new(FilterMode::BandPass, 343.0, 1.0 - 0.5 / 7.0, rate),
            quiet: 0,
            rate,
        }
    }

    fn frequency(fill: f32) -> f32 {
        343.0 / (4.0 * (0.25 - 0.22 * fill))
    }

    fn events(flow: f32) -> f32 {
        900.0 * flow
    }

    pub(crate) fn frame(&mut self, flow: f32, fill: f32) -> [f32; 2] {
        let noise = self
            .band
            .process(self.noise.next().expect("noise never ends"));
        let source = self.field.next(Self::events(flow)) + 0.35 * noise * flow;
        let frequency = Self::frequency(fill);
        if self.resonance.cutoff() != frequency {
            self.resonance.set_cutoff(frequency);
        }
        // Filter normalizes a band-pass to unity at its centre. The study's
        // raw state-variable band has gain Q = 7 there.
        let resonance = 7.0 * self.resonance.process(source);
        // The last bubbles ring down without any new ones; finish the filter tail.
        self.quiet = if flow > 0.0 {
            0
        } else {
            self.quiet.saturating_add(1)
        };
        let tail = (1.0 - self.quiet as f32 / (0.4 * self.rate as f32)).clamp(0.0, 1.0);
        let sample = (0.4 * source + 1.4 * resonance) * 0.035 * tail;
        [sample; 2]
    }
}

#[cfg(test)]
mod tests;
