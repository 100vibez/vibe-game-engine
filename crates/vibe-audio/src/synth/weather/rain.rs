//! The three kinds of drop, distant rain and low rumble of sound-study/water.py.
use super::{math, Band, Curve, Filter, FilterMode, NoiseColour, Random};

struct Bed {
    noise: Band,
    swell: Curve,
}

impl Bed {
    fn next(&mut self) -> f32 {
        self.noise.next() * (0.85 + 0.15 * self.swell.next())
    }
}

pub(crate) struct Rain {
    drops: Drops,
    beds: [Bed; 2],
    low: Band,
    rate: u32,
    previous: f32,
    bed: f32,
    rumble: f32,
}

impl Rain {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut rng = Random::new(seed);
        Self {
            drops: Drops::new(rng.next_u64(), rate),
            beds: std::array::from_fn(|_| Bed {
                noise: Band::new(rng.next_u64(), rate, NoiseColour::Pink, 400., 9000.),
                swell: Curve::new(rng.next_u64(), rate, 0.4, 2),
            }),
            low: Band::new(rng.next_u64(), rate, NoiseColour::Pink, 60., 250.),
            rate,
            previous: 0.,
            bed: 0.,
            rumble: 0.,
        }
    }

    fn gains(&mut self, number: f32) {
        if number != self.previous {
            self.bed = if number == 0. {
                0.
            } else {
                0.012 * math::pow(number / 70., 0.584)
            };
            self.previous = number;
        }
        let full = 0.8 * self.bed;
        let target = if number > 500. { full } else { 0. };
        let step = full * 200. / self.rate as f32;
        self.rumble += (target - self.rumble).clamp(-step, step);
    }

    pub(crate) fn frame(&mut self, number: f32) -> [f32; 2] {
        self.gains(number);
        let drops = self.drops.frame(number);
        let low = self.low.next() * self.rumble;
        std::array::from_fn(|i| (drops[i] + self.bed * self.beds[i].next() + low) * 0.25)
    }
}

// Deposit each short burst in a ring. The longest bubble (2.8 mm) decays
// to 1/2000 by 20 ms, after a delay of 2 ms. No growing list of voices.
struct Drops {
    rng: Random,
    rate: u32,
    next: f32,
    ring: Vec<[f32; 2]>,
    cursor: usize,
    #[cfg(test)]
    starts: Option<Vec<(usize, [f32; 2])>>,
}

fn uniform(rng: &mut Random) -> f32 {
    0.5 + 0.5 * rng.signed()
}

fn interval(rng: &mut Random) -> f32 {
    // Unit-rate exponential gap, integrated against the current drop rate.
    -std::f32::consts::LN_2 * math::log2(uniform(rng).max(f32::EPSILON))
}

impl Drops {
    fn new(seed: u64, rate: u32) -> Self {
        let mut rng = Random::new(seed);
        Self {
            next: interval(&mut rng),
            rng,
            rate,
            ring: vec![[0.; 2]; rate.div_ceil(40) as usize + 4],
            cursor: 0,
            #[cfg(test)]
            starts: None,
        }
    }

    fn frame(&mut self, number: f32) -> [f32; 2] {
        self.next -= number / self.rate as f32;
        while self.next <= 0. {
            self.next += interval(&mut self.rng);
            self.drop_at_cursor();
        }
        let out = std::mem::take(&mut self.ring[self.cursor]);
        self.cursor = (self.cursor + 1) % self.ring.len();
        out
    }

    fn drop_at_cursor(&mut self) {
        let kind = uniform(&mut self.rng);
        let pan = uniform(&mut self.rng);
        let gains = [(1. - pan).sqrt(), pan.sqrt()];
        let distance = uniform(&mut self.rng).max(f32::EPSILON);
        let level = (0.08 * math::pow(distance, -1. / 1.6)).min(1.);
        let (duration, base, span, q, gain) = if kind < 0.65 {
            (
                0.0006 + 0.0014 * uniform(&mut self.rng),
                1800.,
                5200.,
                1.,
                1.,
            )
        } else if kind < 0.9 {
            (
                0.003 + 0.005 * uniform(&mut self.rng),
                2200.,
                2300.,
                3.,
                1.6,
            )
        } else {
            (0.0015, 2500., 3500., 1., 0.5)
        };
        #[cfg(test)]
        if let Some(starts) = &mut self.starts {
            starts.push((usize::from(kind >= 0.65) + usize::from(kind >= 0.9), gains));
        }
        let centre = base + span * uniform(&mut self.rng);
        let mut filter = Filter::new(FilterMode::BandPass, centre, 1. - 0.5 / q, self.rate);
        let count = ((duration * self.rate as f32) as usize).max(4);
        let decay = math::exp(-6. / count as f32);
        let mut scale = level * gain;
        for i in 0..count {
            let sample = filter.process(scale * self.rng.signed());
            self.add(i, sample, gains);
            scale *= decay;
        }
        if kind >= 0.9 {
            self.bubble(gains, level);
        }
    }

    fn add(&mut self, offset: usize, sample: f32, gains: [f32; 2]) {
        let index = (self.cursor + offset) % self.ring.len();
        self.ring[index][0] += sample * gains[0];
        self.ring[index][1] += sample * gains[1];
    }

    fn bubble(&mut self, gains: [f32; 2], level: f32) {
        let rate = self.rate as f32;
        let frequency = 3. / (0.0011 + 0.0017 * uniform(&mut self.rng));
        let d = frequency * (0.13 + 0.0072 * frequency.sqrt());
        let decay = math::exp(-d / rate);
        let rise = (0.1 + 0.4 * uniform(&mut self.rng)) * d / rate;
        let mut phase = 0.;
        let mut scale = level * 0.8;
        let attack = (0.0004 * rate).max(2.);
        for i in 0..=((7.600_902 * rate / d) as usize) {
            phase += frequency / rate * (1. + rise * i as f32);
            let sample = scale * math::sin_turns(phase) * ((i + 1) as f32 / attack).min(1.);
            self.add(i + (0.002 * rate) as usize, sample, gains);
            scale *= decay;
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
impl Rain {
    pub(crate) fn layers(&self) -> (f32, f32) {
        (self.bed, self.rumble)
    }
}
