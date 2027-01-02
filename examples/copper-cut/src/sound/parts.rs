//! The small parts that the sound of the car is made of. Each gives or takes one sample at
//! a time and holds no more than its last values.

use std::f32::consts::TAU;

/// A value that goes to its target over a time, without a jump that is heard as a click.
#[derive(Debug, Clone, Copy)]
pub struct Glide {
    pub now: f32,
    share: f32,
}

impl Glide {
    /// Two thirds of the way in `seconds`.
    pub fn new(start: f32, seconds: f32, rate: f32) -> Self {
        Self {
            now: start,
            share: 1.0 - (-1.0 / (seconds * rate)).exp(),
        }
    }

    /// One sample further.
    pub fn to(&mut self, target: f32) -> f32 {
        self.now += (target - self.now) * self.share;
        self.now
    }
}

/// Something that rings when it is struck: one tone that dies away.
#[derive(Debug, Clone, Copy)]
pub struct Ring {
    a: f32,
    b: f32,
    gain: f32,
    last: [f32; 2],
}

impl Ring {
    /// A tone of `pitch` in Hz whose level falls by 60 dB in `seconds`. A strike of 1 rings
    /// with a height of about `level`.
    pub fn new(pitch: f32, seconds: f32, level: f32, rate: f32) -> Self {
        let radius = (-6.908 / (seconds * rate)).exp();
        let turn = TAU * pitch / rate;
        Self {
            a: 2.0 * radius * turn.cos(),
            b: radius * radius,
            gain: level * turn.sin(),
            last: [0.0; 2],
        }
    }

    /// Moves the tone to another pitch while it rings.
    pub fn tune(&mut self, pitch: f32, rate: f32) {
        self.a = 2.0 * self.b.sqrt() * (TAU * pitch / rate).cos();
    }

    /// The next sample, struck with `strike`.
    pub fn next(&mut self, strike: f32) -> f32 {
        let out = self.a * self.last[0] - self.b * self.last[1] + self.gain * strike;
        self.last = [out, self.last[0]];
        out
    }
}

/// Takes away what is above a pitch, by 6 dB for each octave.
#[derive(Debug, Clone, Copy, Default)]
pub struct Low {
    now: f32,
}

impl Low {
    /// The next sample of `input` without what is above `pitch` in Hz.
    pub fn next(&mut self, input: f32, pitch: f32, rate: f32) -> f32 {
        let turn = TAU * pitch / rate;
        self.now += (input - self.now) * (turn / (1.0 + turn));
        self.now
    }
}

/// Noise that is the same in every run.
#[derive(Debug, Clone, Copy)]
pub struct Noise(pub u32);

impl Noise {
    /// The next sample, from -1 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// The last moments of a sound, to be heard once more a little later.
#[derive(Debug, Clone)]
pub struct Echo {
    kept: Vec<f32>,
    at: usize,
}

impl Echo {
    /// Keeps `seconds`.
    pub fn new(seconds: f32, rate: f32) -> Self {
        Self {
            kept: vec![0.0; (seconds * rate) as usize + 2],
            at: 0,
        }
    }

    /// Keeps `input` and gives what was kept `frames` ago, between two samples.
    pub fn next(&mut self, input: f32, frames: f32) -> f32 {
        let length = self.kept.len();
        self.at = (self.at + 1) % length;
        self.kept[self.at] = input;
        let frames = frames.clamp(0.0, (length - 2) as f32);
        let whole = frames as usize;
        let part = frames - whole as f32;
        let near = self.kept[(self.at + length - whole) % length];
        let far = self.kept[(self.at + length - whole - 1) % length];
        near + (far - near) * part
    }
}

/// The factor of a number of decibels.
pub fn decibels(level: f32) -> f32 {
    10.0_f32.powf(level / 20.0)
}
