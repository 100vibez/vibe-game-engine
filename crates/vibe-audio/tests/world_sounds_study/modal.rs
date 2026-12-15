//! An impact by modal synthesis: a sum of exponentially damped sinusoids, each a two-pole
//! resonator driven by half a sine of force as long as the contact. The port of
//! `tools/sound-study/impacts.py` without its extra layers (the floor, the grit), which
//! cost little beside the modes.

use crate::random::Random;

/// Samples a second.
pub const RATE: f32 = 48_000.0;

/// Resonators computed side by side: the modes are kept in groups of this many, so that the
/// compiler can compute a group with one vector instruction.
const LANES: usize = 8;

/// What a material gives to the modes of an object: the shape of a plate, the damping
/// `d = d0 + pi f tan_phi` per second, and the length of the contact at 2 m/s.
#[derive(Clone, Copy)]
pub struct Material {
    pub name: &'static str,
    pub f11: f32,
    pub aspect: f32,
    pub stiff_x: f32,
    pub stiff_y: f32,
    pub count: usize,
    pub top: f32,
    pub d0: f32,
    pub tan_phi: f32,
    pub tilt: f32,
    pub contact: f32,
    /// Whether each mode has a twin a little above it, as in a symmetric object.
    pub twins: bool,
}

/// The materials of the study, as in `impacts.py`. Stone has random modes there; here a
/// plate of the same range and count stands for it, which costs the same.
pub const MATERIALS: [Material; 4] = [
    Material {
        name: "wood",
        f11: 210.0,
        aspect: 1.6,
        stiff_x: 1.0,
        stiff_y: 0.35,
        count: 32,
        top: 8000.0,
        d0: 28.0,
        tan_phi: 0.022,
        tilt: 0.25,
        contact: 0.00045,
        twins: false,
    },
    Material {
        name: "metal",
        f11: 140.0,
        aspect: 1.25,
        stiff_x: 1.0,
        stiff_y: 1.0,
        count: 110,
        top: 14_000.0,
        d0: 1.8,
        tan_phi: 0.0006,
        tilt: 0.2,
        contact: 0.00025,
        twins: true,
    },
    Material {
        name: "stone",
        f11: 1100.0,
        aspect: 1.3,
        stiff_x: 1.0,
        stiff_y: 0.8,
        count: 54,
        top: 16_000.0,
        d0: 70.0,
        tan_phi: 0.006,
        tilt: 0.15,
        contact: 0.00012,
        twins: false,
    },
    Material {
        name: "glass",
        f11: 1650.0,
        aspect: 1.0,
        stiff_x: 1.0,
        stiff_y: 1.0,
        count: 8,
        top: 22_000.0,
        d0: 5.0,
        tan_phi: 0.00032,
        tilt: 0.15,
        contact: 0.00009,
        twins: true,
    },
];

/// One mode: its frequency in Hz, its decay per second, its amplitude.
#[derive(Clone, Copy)]
struct Mode {
    freq: f32,
    decay: f32,
    amplitude: f32,
}

/// The modes of a simply supported plate of `material`, struck at a random point, with
/// their damping and, when the material has them, their twins.
fn modes(material: &Material, random: &mut Random) -> Vec<Mode> {
    let (x, y) = (random.range(0.1, 0.9), random.range(0.1, 0.9));
    let base = material.stiff_x + material.stiff_y / material.aspect.powi(2);
    let mut found = Vec::new();
    for m in 1..14_u8 {
        for n in 1..14_u8 {
            let (m, n) = (f32::from(m), f32::from(n));
            let ratio = (m * m * material.stiff_x
                + n * n * material.stiff_y / material.aspect.powi(2))
                / base;
            let freq = material.f11 * ratio * (1.0 + random.range(-0.004, 0.004));
            let shape = (m * std::f32::consts::PI * x).sin() * (n * std::f32::consts::PI * y).sin();
            if freq < material.top.min(0.47 * RATE) {
                let decay = material.d0 + std::f32::consts::PI * freq * material.tan_phi;
                let amplitude = shape * (material.f11 / freq).powf(material.tilt);
                found.push(Mode {
                    freq,
                    decay,
                    amplitude,
                });
            }
        }
    }
    found.sort_by(|a, b| a.freq.total_cmp(&b.freq));
    found.truncate(material.count);
    if material.twins {
        let twins: Vec<Mode> = found
            .iter()
            .map(|mode| Mode {
                freq: mode.freq * (1.0 + random.range(0.002, 0.006)),
                decay: mode.decay,
                amplitude: mode.amplitude * random.range(0.3, 0.7),
            })
            .filter(|mode| mode.freq < 0.47 * RATE)
            .collect();
        found.extend(twins);
    }
    found
}

/// How much half a sine of force of `width` seconds excites a mode at `freq` Hz.
fn excited(freq: f32, width: f32) -> f32 {
    let x = 2.0 * freq * width;
    if (1.0 - x * x).abs() < 1e-6 {
        return std::f32::consts::FRAC_PI_4;
    }
    ((std::f32::consts::PI * freq * width).cos() / (1.0 - x * x)).abs()
}

/// An impact that sounds until its slowest mode is 100 dB down.
///
/// The modes are sorted by their decay, the slowest first, and grouped in that order. A
/// group stops when its slowest mode is 100 dB down: the fast modes of a long ring are not
/// computed for seconds, and their values never sink to the denormal numbers, on which a
/// processor is many times slower.
pub struct Impact {
    c1: Vec<[f32; LANES]>,
    c2: Vec<[f32; LANES]>,
    gain: Vec<[f32; LANES]>,
    y1: Vec<[f32; LANES]>,
    y2: Vec<[f32; LANES]>,
    /// The sample at which each group stops, from the first (the longest) to the last.
    ends: Vec<usize>,
    /// The groups that still sound: the first `active` ones.
    active: usize,
    pulse: Vec<f32>,
    at: usize,
    length: usize,
    /// The modes that the contact excites enough to be computed.
    pub modes: usize,
}

impl Impact {
    /// An impact of `material` at `speed` metres a second; the seed sets the point struck.
    pub fn new(material: &Material, speed: f32, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let width = material.contact * (speed / 2.0).powf(-0.2);
        let all = modes(material, &mut random);
        let loudest = all
            .iter()
            .fold(0.0_f32, |top, mode| top.max(mode.amplitude.abs()));
        let mut kept: Vec<Mode> = all
            .into_iter()
            .filter(|mode| mode.amplitude.abs() * excited(mode.freq, width) > 1e-3 * loudest)
            .collect();
        kept.sort_by(|a, b| a.decay.total_cmp(&b.decay));
        let pulse = half_sine(width, speed.powf(0.85));
        let ends: Vec<usize> = kept
            .chunks(LANES)
            .map(|group| pulse.len() + (RATE * 1e5_f32.ln() / group[0].decay.max(1.0)) as usize)
            .collect();
        let mut impact = Self::empty(ends, pulse);
        impact.modes = kept.len();
        for (index, mode) in kept.iter().enumerate() {
            impact.set(index, mode);
        }
        impact
    }

    fn empty(ends: Vec<usize>, pulse: Vec<f32>) -> Self {
        let zeros = vec![[0.0; LANES]; ends.len()];
        Self {
            active: ends.len(),
            length: ends.first().copied().unwrap_or(0),
            ends,
            c1: zeros.clone(),
            c2: zeros.clone(),
            gain: zeros.clone(),
            y1: zeros.clone(),
            y2: zeros,
            pulse,
            at: 0,
            modes: 0,
        }
    }

    fn set(&mut self, index: usize, mode: &Mode) {
        let (group, lane) = (index / LANES, index % LANES);
        let r = (-mode.decay / RATE).exp();
        let theta = std::f32::consts::TAU * mode.freq / RATE;
        self.c1[group][lane] = 2.0 * r * theta.cos();
        self.c2[group][lane] = -r * r;
        self.gain[group][lane] = mode.amplitude * theta.sin();
    }

    /// The next sample, or `None` after the end.
    pub fn next_sample(&mut self) -> Option<f32> {
        if self.at >= self.length {
            return None;
        }
        let force = self.pulse.get(self.at).copied().unwrap_or(0.0);
        self.at += 1;
        while self.active > 0 && self.ends[self.active - 1] < self.at {
            self.active -= 1;
        }
        let n = self.active;
        let mut sum = [0.0_f32; LANES];
        for (((c1, c2), gain), (y1, y2)) in self.c1[..n]
            .iter()
            .zip(&self.c2[..n])
            .zip(&self.gain[..n])
            .zip(self.y1[..n].iter_mut().zip(self.y2[..n].iter_mut()))
        {
            for lane in 0..LANES {
                let y = c1[lane] * y1[lane] + c2[lane] * y2[lane] + gain[lane] * force;
                y2[lane] = y1[lane];
                y1[lane] = y;
                sum[lane] += y;
            }
        }
        Some(sum.iter().sum())
    }

    /// The length in samples.
    pub fn length(&self) -> usize {
        self.length
    }
}

/// Half a sine of force over `width` seconds, of unit area times `height`.
fn half_sine(width: f32, height: f32) -> Vec<f32> {
    let count = ((width * RATE) as usize).max(2);
    let norm = 2.0 / count as f32;
    (0..count)
        .map(|i| height * norm * (std::f32::consts::PI * (i as f32 + 0.5) / count as f32).sin())
        .collect()
}
