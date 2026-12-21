//! One water impact, without solid resonances.
use super::{uniform, Bubble, Burst};
use crate::synth::random::Random;
use crate::{Hit, ImpactDescription};

pub(crate) struct Splash {
    burst: Burst,
    bubbles: [Bubble; 4],
    gain: f32,
    left: usize,
}

impl Splash {
    pub(crate) fn new(description: &ImpactDescription, hit: Hit, rate: u32) -> Self {
        let rate = rate.max(1);
        let description = description.checked();
        let size = if hit.size.is_finite() {
            hit.size
        } else {
            description.size
        };
        let larger = (size / description.size).clamp(0.25, 4.0);
        let speed = if hit.speed.is_finite() {
            hit.speed.clamp(0.0, 15.0)
        } else {
            0.0
        };
        let mut random = Random::new(hit.seed);
        let centre = uniform(&mut random, 1500.0, 4000.0);
        let burst = Burst::new(random.next_u64(), centre, 0.003, 0.25, rate, 0);
        let bubbles = std::array::from_fn(|index| {
            // Draw one radius from each millimetre band so even an unlucky seed
            // cannot give all four bubbles the same starting pitch.
            let low = 0.0025 + index as f32 * 0.001;
            let radius = uniform(&mut random, low, low + 0.001) * larger;
            let rise = uniform(&mut random, 0.15, 0.6);
            Bubble::new(
                radius,
                rise,
                0.2,
                rate,
                (index as f32 * 0.001 * rate as f32) as u32,
            )
        });
        let left = bubbles
            .iter()
            .map(Bubble::remaining)
            .max()
            .unwrap_or(0)
            .max(burst.remaining()) as usize;
        Self {
            burst,
            bubbles,
            gain: description.volume * speed / 15.0 * 0.5,
            left: if speed == 0.0 {
                0
            } else {
                left.min(rate as usize)
            },
        }
    }
}

impl Iterator for Splash {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let ring: f32 = self.bubbles.iter_mut().map(Bubble::sample).sum();
        Some((ring + self.burst.sample()) * self.gain)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Splash {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModeShape, SurfaceSounds};

    #[test]
    fn req_audio_027_water_surface_round_trip() {
        let surface =
            SurfaceSounds::parse("[impact]\nmodes = 'water'\nsize = 0.4\n").expect("water");
        assert_eq!(surface.impact.expect("impact").modes, ModeShape::Water);
        let wire = serde_json::to_value(&surface).expect("serializable surface");
        assert_eq!(
            wire["impact"],
            serde_json::json!({"modes":"water","size":0.4_f32,"volume":1.0})
        );
        let restored: SurfaceSounds = serde_json::from_value(wire).expect("surface");
        assert_eq!(surface, restored);
        let json = serde_json::json!({"impact":{"modes":"water","fundamental":210.0}});
        let with_solid: SurfaceSounds = serde_json::from_value(json).expect("JSON surface");
        let hit = Hit {
            speed: 3.0,
            size: 0.4,
            seed: 1,
        };
        assert_eq!(
            surface.impact.expect("water").render(hit, 48000),
            with_solid.impact.expect("water").render(hit, 48000)
        );
        let conflict = "[impact]\nmodes = 'water'\nfundamental = 210.0\n";
        assert_eq!(
            SurfaceSounds::parse(conflict)
                .expect_err("solid field")
                .line(),
            3
        );
    }

    #[test]
    fn req_audio_027_noise_and_bubble_pitches_follow_size() {
        let desc = ImpactDescription {
            modes: ModeShape::Water,
            ..Default::default()
        };
        for seed in 1..=20 {
            let sound = |size| {
                Splash::new(
                    &desc,
                    Hit {
                        speed: 3.0,
                        size,
                        seed,
                    },
                    48000,
                )
            };
            let small = sound(0.1);
            let large = sound(1.6);
            assert_eq!(small.burst.remaining(), 144);
            assert!((1500.0..=4000.0).contains(&small.burst.filter.cutoff()));
            for (a, b) in small.bubbles.iter().zip(&large.bubbles) {
                assert!(a.frequency > b.frequency);
                assert!(a.remaining() > a.delay && b.remaining() > b.delay);
                assert!(a.rise > 0.0 && b.rise > 0.0);
            }
            assert!(small
                .bubbles
                .windows(2)
                .all(|pair| pair[0].frequency > pair[1].frequency));
        }
    }

    fn check_peak(description: &ImpactDescription, hit: Hit) {
        let samples = description.render(hit, 48000);
        let peak = samples.iter().map(|s| s.abs()).fold(0.0, f32::max);
        assert!(samples.iter().all(|s| s.is_finite()));
        assert!(peak > 0.0 && peak < 0.89125 && samples.len() <= 48000);
        let strength = description.strength(hit);
        assert!(
            strength <= peak && strength >= peak * 0.891,
            "{hit:?}: {strength} of {peak}"
        );
        assert_eq!(
            crate::synth::ImpactVoice::new(description, hit, 48000).modes(),
            0
        );
    }

    #[test]
    fn req_audio_027_splash_follows_the_hit() {
        let desc = ImpactDescription {
            modes: ModeShape::Water,
            ..Default::default()
        };
        let render = |speed, size, seed| desc.render(Hit { speed, size, seed }, 48000);
        let cases = [0.1, 0.2, 0.4, 0.8, 1.6]
            .into_iter()
            .flat_map(|size| [1.0, 3.0, 15.0].map(|speed| (size, speed)));
        for (size, speed) in cases {
            for seed in 1..=20 {
                check_peak(&desc, Hit { speed, size, seed });
            }
        }
        let one = render(1.0, 0.4, 1);
        let three = render(3.0, 0.4, 1);
        let peak = |s: &[f32]| s.iter().map(|s| s.abs()).fold(0.0, f32::max);
        assert!(peak(&three) >= 2.0 * peak(&one));
        assert_eq!(three, render(3.0, 0.4, 1));
        assert_ne!(three, render(3.0, 0.4, 2));
        assert_eq!(render(15.0, 0.4, 1), render(30.0, 0.4, 1));
        assert!(render(0.0, 0.4, 1).iter().all(|s| *s == 0.0));
    }
}
