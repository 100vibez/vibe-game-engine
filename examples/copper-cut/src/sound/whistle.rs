//! The wind that whistles at the pillar beside the driver. A gust makes it louder and higher and
//! lets it go again, and it is higher at speed: a tone that stands still is a machine.

use super::parts::{Low, Noise, Ring};

/// The pitch in Hz at rest, and what each m/s adds.
const PITCH: (f32, f32) = (1050.0, 11.0);
/// The part of the pitch that a strong gust adds or takes.
const WANDERS: f32 = 0.16;
/// The samples from one move of the pitch to the next.
const EVERY: u32 = 32;

#[derive(Debug, Clone)]
pub struct Whistle {
    tone: Ring,
    noise: Noise,
    gusts: [Low; 2],
    until: u32,
    gust: f32,
}

impl Whistle {
    pub fn new(rate: f32) -> Self {
        Self {
            tone: Ring::new(PITCH.0, 0.04, 0.0022, rate),
            noise: Noise(0x3c6e_f372),
            gusts: [Low::default(); 2],
            until: 0,
            gust: 0.0,
        }
    }

    /// The next sample at a speed in m/s.
    pub fn next(&mut self, speed: f32, rate: f32) -> f32 {
        if self.until == 0 {
            self.until = EVERY;
            let steps = rate / EVERY as f32;
            let first = self.gusts[0].next(self.noise.next(), 0.6, steps);
            // From -1 to 1, seldom at either end.
            self.gust = (self.gusts[1].next(first, 0.6, steps) * 45.0).clamp(-1.0, 1.0);
            let pitch = PITCH.0 + PITCH.1 * speed.min(60.0);
            self.tone.tune(pitch * (1.0 + WANDERS * self.gust), rate);
        }
        self.until -= 1;
        self.tone.next(self.noise.next()) * (1.0 + 0.7 * self.gust)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// The strongest pitch of each quarter of a second, by how often the tone goes through
    /// nothing, at a speed.
    fn pitches(speed: f32) -> Vec<f32> {
        let mut whistle = Whistle::new(RATE);
        let mut quarter = || {
            let samples: Vec<f32> = (0..12_000).map(|_| whistle.next(speed, RATE)).collect();
            let turns = samples.windows(2).filter(|two| two[0] * two[1] < 0.0);
            turns.count() as f32 * 2.0
        };
        (0..80).map(|_| quarter()).collect()
    }

    #[test]
    fn the_whistle_wanders_with_the_gusts_and_is_higher_at_speed() {
        let middle = |pitches: &[f32]| pitches.iter().sum::<f32>() / pitches.len() as f32;
        let (slow, fast) = (pitches(10.0), pitches(35.0));
        println!("whistle {} {}", middle(&slow), middle(&fast));
        assert!(middle(&fast) > middle(&slow) + 150.0);
        let spread = |of: &[f32]| {
            let most = of.iter().copied().fold(0.0, f32::max);
            most - of.iter().copied().fold(f32::MAX, f32::min)
        };
        println!("spread {}", spread(&fast));
        assert!(spread(&fast) > 150.0, "it stands still: {fast:?}");
    }
}
