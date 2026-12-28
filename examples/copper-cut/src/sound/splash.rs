//! The slap of the water when an axle goes into a pool: broad at first, then a thin hiss.

use super::parts::{Low, Noise};

/// The seconds that it lasts.
const LENGTH: f32 = 0.46;
/// The slap: the pitch in Hz above which it has nothing, the seconds in which it dies, and
/// its level.
const SLAP: (f32, f32, f32) = (750.0, 0.05, 2.2);
/// The hiss: the pitch under which it has little, and the same.
const HISS: (f32, f32, f32) = (2600.0, 0.13, 0.3);

/// One axle in one pool.
#[derive(Debug, Clone)]
pub struct Splash {
    noise: Noise,
    slap: Low,
    under: Low,
    rate: f32,
    /// The frames until it starts, and those that it has played.
    wait: u64,
    played: u64,
    level: f32,
}

impl Splash {
    /// A splash of the strength `level`, which starts after `wait` frames.
    pub fn new(level: f32, wait: u64, rate: f32) -> Self {
        Self {
            // Another one each time, or a chain of pools sounds like a machine.
            noise: Noise(0x6b43_a9b5 ^ (wait as u32).wrapping_mul(0x9e37_79b9) | 1),
            slap: Low::default(),
            under: Low::default(),
            rate,
            wait,
            played: 0,
            level,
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
        let noise = self.noise.next();
        let slap = self.slap.next(noise, SLAP.0, self.rate) * (-at / SLAP.1).exp() * SLAP.2;
        let thin = noise - self.under.next(noise, HISS.0, self.rate);
        let hiss = thin * (-at / HISS.1).exp() * HISS.2;
        let begins = (at / 0.004).min(1.0);
        let ends = ((LENGTH - at) / 0.05).min(1.0);
        Some((slap + hiss) * begins * ends * self.level)
    }

    /// Whether it has begun to sound.
    pub fn has_begun(&self) -> bool {
        self.played > 0
    }
}
