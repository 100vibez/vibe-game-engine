//! Wind from sound-study/air.py, with a linear base strength (REQ-AUDIO-022).
use super::{math, Band, Curve, Filter, FilterMode, Noise, NoiseColour, Random};

pub(crate) struct Wind {
    gusts: Gusts,
    sides: [Side; 2],
}

impl Wind {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut rng = Random::new(seed);
        Self {
            gusts: Gusts::new(&mut rng, rate),
            sides: std::array::from_fn(|_| Side::new(&mut rng, rate)),
        }
    }

    pub(crate) fn frame(&mut self, speed: f32, gustiness: f32) -> [f32; 2] {
        let strengths = self.gusts.next(speed, gustiness);
        std::array::from_fn(|i| self.sides[i].frame(strengths[i]))
    }
}

struct Gusts {
    slow: Curve,
    fast: Curve,
    delay: Vec<f32>,
    cursor: usize,
}

impl Gusts {
    fn new(rng: &mut Random, rate: u32) -> Self {
        let mut gusts = Self {
            slow: Curve::new(rng.next_u64(), rate, 0.12, 2),
            fast: Curve::new(rng.next_u64(), rate, 0.5, 1),
            delay: vec![0.; ((0.35 * rate as f32 + 0.5) as usize).max(1)],
            cursor: 0,
        };
        for i in 0..gusts.delay.len() {
            gusts.delay[i] = gusts.movement();
        }
        gusts
    }

    fn movement(&mut self) -> f32 {
        (0.28 * self.slow.next() + 0.34 * self.fast.next()) / 0.38
    }

    // Only the weather moves across the field. Game changes reach both sides together.
    fn next(&mut self, speed: f32, k: f32) -> [f32; 2] {
        let left = self.movement();
        let right = std::mem::replace(&mut self.delay[self.cursor], left);
        self.cursor = (self.cursor + 1) % self.delay.len();
        let base = speed / 20.;
        [left, right].map(|m| (base * (1. + k * m)).clamp(0., 1.))
    }
}

struct Side {
    body: Noise,
    broad: [MovingBand; 2],
    high: Filter,
    whistle: Random,
    narrow: MovingBand,
    leaves: Band,
    trim: [Filter; 2],
    flutter: Curve,
    buffet: Band,
    bass: Filter,
    #[cfg(test)]
    leaves_gain: f32,
}

impl Side {
    fn new(rng: &mut Random, rate: u32) -> Self {
        Self {
            #[cfg(test)]
            leaves_gain: 0.,
            body: Noise::new(NoiseColour::Pink, rng.next_u64()),
            broad: std::array::from_fn(|_| MovingBand::new(rate, 0.9)),
            high: Filter::new(FilterMode::HighPass, 50., 1. - 0.5 / 0.7, rate),
            whistle: Random::new(rng.next_u64()),
            narrow: MovingBand::new(rate, 14.),
            leaves: Band::new(rng.next_u64(), rate, NoiseColour::White, 2200., 7000.),
            trim: [
                Filter::new(FilterMode::HighPass, 2200., 1. - 0.5 / 0.7, rate),
                Filter::new(FilterMode::LowPass, 7000., 1. - 0.5 / 0.7, rate),
            ],
            bass: Filter::new(FilterMode::LowPass, 110., 1. - 0.5 / 0.7, rate),
            flutter: Curve::new(rng.next_u64(), rate, 9., 1),
            buffet: Band::new(rng.next_u64(), rate, NoiseColour::Brown, 35., 110.),
        }
    }

    fn bands(&mut self, s: f32) -> [f32; 2] {
        let pink = self.body.next().expect("noise never ends");
        // A second stage keeps the broad peak near its centre even in
        // a ten-second estimate of the spectrum of the noise.
        let hz = 180. + 900. * s;
        let first = self.broad[0].next(pink, hz);
        let body = self.broad[1].next(first, hz) / 0.9;
        let whistle = self.narrow.next(self.whistle.signed(), 420. + 950. * s);
        [self.high.process(body), whistle]
    }

    fn rustle(&mut self, s: f32) -> f32 {
        let above = (s - 0.45).max(0.);
        0.12 * above * above * (0.6 + 0.4 * self.flutter.next())
    }

    // A single pair of two-pole filters leaks too much outside the
    // leaves and buffet bands of REQ-AUDIO-022.
    fn rustling_leaves(&mut self, s: f32) -> f32 {
        let sample = self.trim[0].process(self.leaves.next());
        let gain = self.rustle(s);
        #[cfg(test)]
        {
            self.leaves_gain = gain;
        }
        gain * self.trim[1].process(sample)
    }

    fn low_buffet(&mut self) -> f32 {
        self.bass.process(self.buffet.next())
    }

    fn frame(&mut self, s: f32) -> f32 {
        let [body, whistle] = self.bands(s);
        let gain = 1.3 * (0.05 + 0.95 * math::pow(s, 1.3)) * (s / 0.03).min(1.);
        let leaves = self.rustling_leaves(s);
        let strong = 0.6 * whistle + 0.25 * self.low_buffet();
        0.25 * (gain * body + leaves + s * s * strong)
    }
}

// As in dsp.py's svf, take the unscaled band. The public Filter caps Q
// at ten and normalises its output, whereas this whistle needs Q = 14.
struct MovingBand {
    rate: f32,
    damping: f32,
    state: [f32; 2],
    cutoff: f32,
    g: f32,
    scale: f32,
}

impl MovingBand {
    fn new(rate: u32, q: f32) -> Self {
        Self {
            rate: rate as f32,
            damping: 1. / q,
            state: [0.; 2],
            cutoff: 0.,
            g: 0.,
            scale: 0.,
        }
    }
    fn next(&mut self, input: f32, hz: f32) -> f32 {
        if self.cutoff != hz {
            self.cutoff = hz;
            self.g = math::tan_half_turns((hz / self.rate).min(0.45));
            self.scale = 1. / (1. + self.g * (self.g + self.damping));
        }
        let [a, b] = self.state;
        let band = (a + self.g * (input - b)) * self.scale;
        let low = b + self.g * band;
        self.state = [2. * band - a, 2. * low - b];
        band
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
impl Wind {
    pub(crate) fn leaf_gains(&self) -> [f32; 2] {
        [self.sides[0].leaves_gain, self.sides[1].leaves_gain]
    }
}
