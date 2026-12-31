//! What rushes: the water of a fall beside the road, and tyres that slide on the wet road.

use super::parts::{Glide, Low, Noise};

/// The level of a fall that is near, beside the engine.
const FALL: f32 = 0.55;
/// The level of a full slide.
const SLIDE: f32 = 1.1;

/// Water that falls: a deep roar, and a hiss that the air takes away with the distance.
#[derive(Debug, Clone)]
pub struct Falling {
    noise: Noise,
    level: Glide,
    side: Glide,
    top: Glide,
    roar: Low,
    tone: [Low; 2],
    floor: Low,
    /// The roar swells a little, as water does.
    swell: Low,
}

impl Falling {
    pub fn new(rate: f32) -> Self {
        Self {
            noise: Noise(0x51ab_73c9),
            level: Glide::new(0.0, 0.25, rate),
            side: Glide::new(0.0, 0.1, rate),
            top: Glide::new(800.0, 0.25, rate),
            roar: Low::default(),
            tone: [Low::default(); 2],
            floor: Low::default(),
            swell: Low::default(),
        }
    }

    /// The next frame of a fall of the loudness `level`, `away` metres off, from -1 at the
    /// left to 1 at the right.
    pub fn next(&mut self, level: f32, away: f32, side: f32, rate: f32) -> [f32; 2] {
        let level = self.level.to(level) * FALL;
        let side = self.side.to(side);
        let top = self.top.to(500.0 + 5500.0 * (-away / 80.0).exp());
        let white = self.noise.next();
        let roar = self.roar.next(white, 260.0, rate) * 3.0;
        let once = self.tone[0].next(white, top, rate);
        let hiss = self.tone[1].next(once, top, rate);
        let swell = 1.0 + 60.0 * self.swell.next(self.noise.next(), 0.7, rate);
        let sum = (roar + hiss) * swell.clamp(0.7, 1.3);
        // Below 70 Hz it would only push the speaker.
        let sum = (sum - self.floor.next(sum, 70.0, rate)) * level;
        // Both ears hear it, the one that is turned to it more.
        [sum * (0.75 - 0.25 * side), sum * (0.75 + 0.25 * side)]
    }
}

/// Tyres that slide on wet asphalt: a rough scrub in a band, without the cry of a dry road.
#[derive(Debug, Clone)]
pub struct Sliding {
    noise: Noise,
    level: Glide,
    tone: [Low; 2],
    floor: [Low; 2],
    grain: Low,
}

impl Sliding {
    pub fn new(rate: f32) -> Self {
        Self {
            noise: Noise(0x7d2f_1e35),
            level: Glide::new(0.0, 0.05, rate),
            tone: [Low::default(); 2],
            floor: [Low::default(); 2],
            grain: Low::default(),
        }
    }

    /// The next sample of a slide from 0 to 1.
    pub fn next(&mut self, slide: f32, rate: f32) -> f32 {
        let level = self.level.to(slide) * SLIDE;
        let mut band = self.noise.next();
        for tone in &mut self.tone {
            band = tone.next(band, 1500.0, rate);
        }
        for floor in &mut self.floor {
            band -= floor.next(band, 600.0, rate);
        }
        // The rubber lets go and holds again many times a second.
        let grain = 1.0 + 8.0 * self.grain.next(self.noise.next(), 35.0, rate);
        band * grain.clamp(0.4, 1.6) * level * 3.0
    }
}
