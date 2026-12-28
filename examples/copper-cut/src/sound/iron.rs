//! The iron grate across the road: one hit for each axle that goes over it.

use super::parts::{decibels, Noise, Ring};

/// The seconds that a hit lasts.
const LENGTH: f32 = 0.18;
/// The tones of a hit: the pitch in Hz, the seconds in which it dies, and its level. First
/// the hollow under the grate, then the thin edge of the iron.
const TONES: [(f32, f32, f32); 6] = [
    (118.0, 0.075, 0.62),
    (236.0, 0.06, 0.4),
    (395.0, 0.05, 0.24),
    (1870.0, 0.16, 0.05),
    (2940.0, 0.13, 0.035),
    (4310.0, 0.1, 0.02),
];
/// The tones from here on are the edge of the iron, which the rear axle has less of.
const EDGE: usize = 3;

/// One hit.
#[derive(Debug, Clone)]
pub struct Hit {
    tones: [Ring; TONES.len()],
    noise: Noise,
    rate: f32,
    /// The frames until it starts, and those that it has played.
    wait: u64,
    played: u64,
    level: f32,
}

impl Hit {
    /// The hit of an axle, which starts after `wait` frames.
    pub fn new(is_rear: bool, wait: u64, rate: f32) -> Self {
        let mut index = 0;
        let tones = TONES.map(|(pitch, seconds, level)| {
            let is_edge = index >= EDGE;
            index += 1;
            // The rear axle is a slightly duller answer.
            let dull = if is_rear && is_edge { 0.55 } else { 1.0 };
            let tune = if is_rear { 0.96 } else { 1.0 };
            Ring::new(pitch * tune, seconds, level * dull, rate)
        });
        Self {
            tones,
            noise: Noise(0x51f1_5e5d),
            rate,
            wait,
            played: 0,
            level: if is_rear { decibels(-2.0) } else { 1.0 },
        }
    }

    /// The next sample, or `None` after the end.
    pub fn next(&mut self) -> Option<f32> {
        if self.wait > 0 {
            self.wait -= 1;
            return Some(0.0);
        }
        let at = self.played as f32 / self.rate;
        if at >= LENGTH {
            return None;
        }
        self.played += 1;
        // The tyre meets the edge for one millisecond and a half.
        let touch = (1.0 - at / 0.0015).max(0.0);
        let strike = if self.played == 1 { 1.0 } else { 0.0 } + self.noise.next() * touch * 0.12;
        let ringing: f32 = self.tones.iter_mut().map(|tone| tone.next(strike)).sum();
        let end = ((LENGTH - at) / 0.02).min(1.0);
        Some(ringing * end * self.level)
    }

    /// Whether it has begun to sound.
    pub fn has_begun(&self) -> bool {
        self.played > 0
    }
}
