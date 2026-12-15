//! Rain as one voice: drops at random times (a Poisson process), each a tick on hard ground,
//! a ringing pat on a leaf, or a bubble in a puddle, over a bed of filtered pink noise. The
//! port of `rain` in `tools/sound-study/water.py`, in one channel.

use crate::modal::RATE;
use crate::random::Random;

/// A filter of two poles and two zeros, from the cookbook of Robert Bristow-Johnson.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

#[derive(Clone, Copy)]
enum Kind {
    Low,
    High,
    Band,
}

impl Biquad {
    fn new(kind: Kind, freq: f32, q: f32) -> Self {
        let w0 = std::f32::consts::TAU * freq / RATE;
        let (cos, alpha) = (w0.cos(), w0.sin() / (2.0 * q));
        let (b0, b1, b2) = match kind {
            Kind::Low => (0.5 * (1.0 - cos), 1.0 - cos, 0.5 * (1.0 - cos)),
            Kind::High => (
                f32::midpoint(1.0, cos),
                -(1.0 + cos),
                f32::midpoint(1.0, cos),
            ),
            Kind::Band => (alpha, 0.0, -alpha),
        };
        let a0 = 1.0 + alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            ..Self::default()
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        (self.x2, self.x1, self.y2, self.y1) = (self.x1, x, self.y1, y);
        y
    }
}

/// What one drop is while it sounds.
enum Sound {
    /// A burst of noise that decays, through a band.
    Tick { level: f32, fall: f32, band: Biquad },
    /// A bubble: a sine that decays and rises in pitch.
    Bubble {
        phase: f32,
        step: f32,
        rise: f32,
        level: f32,
        fall: f32,
    },
}

struct Drop {
    sound: Sound,
    left: u32,
}

/// A rain of `drops` a second.
pub struct Rain {
    random: Random,
    chance: f32,
    drops: Vec<Drop>,
    pink: [f32; 3],
    high: Biquad,
    low: Biquad,
    bed_level: f32,
    /// The most drops that sounded at once.
    pub most_at_once: usize,
}

impl Rain {
    pub fn new(drops_per_second: f32, bed_level: f32, seed: u64) -> Self {
        Self {
            random: Random::new(seed),
            chance: drops_per_second / RATE,
            drops: Vec::with_capacity(64),
            pink: [0.0; 3],
            high: Biquad::new(Kind::High, 400.0, 0.707),
            low: Biquad::new(Kind::Low, 9000.0, 0.707),
            bed_level,
            most_at_once: 0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.random.range(-1.0, 1.0)
    }

    /// A new drop of a random kind, size and level.
    fn drop(&mut self) -> Drop {
        let kind = self.random.unit();
        let level = (0.08 / (1.0 - self.random.unit()).max(1e-3).powf(1.0 / 1.6)).min(1.0);
        if kind < 0.9 {
            let leaf = kind >= 0.65;
            let length = if leaf {
                self.random.range(0.003, 0.008)
            } else {
                self.random.range(0.0006, 0.002)
            };
            let centre = if leaf {
                self.random.range(2200.0, 4500.0)
            } else {
                self.random.range(1800.0, 7000.0)
            };
            let samples = (length * RATE) as u32 + 4;
            let sound = Sound::Tick {
                level,
                fall: (-6.0 / samples as f32).exp(),
                band: Biquad::new(Kind::Band, centre, if leaf { 3.0 } else { 1.0 }),
            };
            return Drop {
                sound,
                left: samples + 64,
            };
        }
        let radius = self.random.range(0.0011, 0.0028);
        let f0 = 3.0 / radius;
        let decay = 0.13 * f0 + 0.0072 * f0.powf(1.5);
        let sound = Sound::Bubble {
            phase: 0.0,
            step: std::f32::consts::TAU * f0 / RATE,
            rise: std::f32::consts::TAU * f0 * self.random.range(0.1, 0.5) * decay / (RATE * RATE),
            level: 0.8 * level,
            fall: (-decay / RATE).exp(),
        };
        Drop {
            sound,
            left: (2000.0_f32.ln() / decay * RATE) as u32,
        }
    }

    /// The next sample of the rain.
    pub fn next_sample(&mut self) -> f32 {
        if self.random.unit() < self.chance {
            let drop = self.drop();
            self.drops.push(drop);
            self.most_at_once = self.most_at_once.max(self.drops.len());
        }
        let mut sum = 0.0;
        let mut index = 0;
        while index < self.drops.len() {
            let white = self.noise();
            sum += sound_of(&mut self.drops[index].sound, white);
            self.drops[index].left -= 1;
            if self.drops[index].left == 0 {
                self.drops.swap_remove(index);
            } else {
                index += 1;
            }
        }
        sum + self.bed()
    }

    /// Pink noise (Paul Kellet's economy filter) between 400 Hz and 9 kHz.
    fn bed(&mut self) -> f32 {
        let white = self.noise();
        self.pink[0] = 0.99765 * self.pink[0] + white * 0.099_046;
        self.pink[1] = 0.963 * self.pink[1] + white * 0.296_516_4;
        self.pink[2] = 0.57 * self.pink[2] + white * 1.052_691_3;
        let pink = 0.25 * (self.pink[0] + self.pink[1] + self.pink[2] + white * 0.1848);
        self.bed_level * self.low.run(self.high.run(pink))
    }
}

fn sound_of(sound: &mut Sound, white: f32) -> f32 {
    match sound {
        Sound::Tick { level, fall, band } => {
            let out = band.run(*level * white);
            *level *= *fall;
            out
        }
        Sound::Bubble {
            phase,
            step,
            rise,
            level,
            fall,
        } => {
            *phase += *step;
            *step += *rise;
            let out = *level * phase.sin();
            *level *= *fall;
            out
        }
    }
}
