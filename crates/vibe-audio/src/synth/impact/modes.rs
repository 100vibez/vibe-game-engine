//! The modes of the shapes of [`ModeShape`]: where each lies against the fundamental, and how
//! strongly a hit at a point excites it.

use super::description::{ImpactDescription, ModeShape};
use crate::synth::math::{pow, sin_turns};
use crate::synth::random::Random;
use crate::synth::resonators::Mode;

/// The highest frequency of a mode in Hz, kept below half of the rate as well: nothing above
/// it is heard.
const HIGHEST: f32 = 20_000.0;

/// The lowest frequency of a mode in Hz: nothing below it is heard, and a resonator of a lower
/// one that rings long is not stable in the precision of `f32`.
const LOWEST: f32 = 20.0;

/// How far each mode of a hit is moved on its own, up and down, as a share.
const MODE_JITTER: f32 = 0.002;

/// The modes of a plate along each side that are looked at: 16 × 16.
const PLATE_ORDERS: u8 = 16;

/// `β L` of the first modes of a bar free at both ends (Rayleigh, "The Theory of Sound",
/// 1894, § 174); the later ones are `(n + ½) π` within 10^-6.
const BAR_ROOTS: [f32; 5] = [4.730_041, 7.853_205, 10.995_608, 14.137_165, 17.278_76];

/// The modes of the bottom of a shell, against its lowest mode, with their amplitudes (as in
/// the study of ADR-0124, `tools/sound-study/impacts.py`).
const SHELL_BOTTOM: [(f32, f32); 2] = [(1.71, 0.35), (4.63, 0.25)];

/// The amplitude of each twin against its mode, at most.
const TWIN_LEVEL: f32 = 0.75;

/// A number in [`low`, `high`).
pub(super) fn between(random: &mut Random, low: f32, high: f32) -> f32 {
    low + (high - low) * 0.5 * (random.signed() + 1.0)
}

/// A mode before its damping: its frequency against the fundamental, and the amplitude of
/// its shape at the point struck.
#[derive(Clone, Copy)]
struct Partial {
    ratio: f32,
    shape: f32,
}

/// Modes of a simply supported rectangular plate, `m² + n² s / a²`, struck at `(x, y)`.
fn plate(description: &ImpactDescription, point: [f32; 2]) -> Vec<Partial> {
    let across = description.stiffness_ratio / (description.aspect * description.aspect);
    let base = 1.0 + across;
    let mut found = Vec::new();
    for m in 1..=PLATE_ORDERS {
        for n in 1..=PLATE_ORDERS {
            let (m, n) = (f32::from(m), f32::from(n));
            found.push(Partial {
                ratio: (m * m + n * n * across) / base,
                shape: sin_turns(0.5 * m * point[0]) * sin_turns(0.5 * n * point[1]),
            });
        }
    }
    found.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
    found
}

/// Modes of a bar free at both ends, struck at `x` along it. The shape of a mode is taken as
/// the cosine or sine wave of its `β` about the middle, which is near the true shape except
/// at the ends.
fn bar(count: usize, x: f32) -> Vec<Partial> {
    let first = BAR_ROOTS[0];
    (0..count)
        .map(|n| {
            let beta = BAR_ROOTS
                .get(n)
                .copied()
                .unwrap_or((n as f32 + 1.5) * std::f32::consts::PI);
            let turns = beta * (x - 0.5) / std::f32::consts::TAU;
            let shape = if n % 2 == 0 {
                sin_turns(turns + 0.25)
            } else {
                sin_turns(turns)
            };
            Partial {
                ratio: (beta / first) * (beta / first),
                shape,
            }
        })
        .collect()
}

/// Modes of a cylindrical shell, `n (n² - 1) / √(n² + 1)` for `n` from 2 (the bending modes
/// of a thin ring), and two modes of its bottom; struck at the height `h`.
fn shell(count: usize, h: f32) -> Vec<Partial> {
    let ring = |n: f32| n * (n * n - 1.0) / (n * n + 1.0).sqrt();
    let rings = count.saturating_sub(SHELL_BOTTOM.len()).max(1);
    let mut found: Vec<Partial> = (0..rings)
        .map(|i| {
            let n = i as f32 + 2.0;
            Partial {
                ratio: ring(n) / ring(2.0),
                shape: 0.65 + 0.5 * sin_turns(0.5 * (n - 1.0) * h + 0.25),
            }
        })
        .collect();
    let bottom = SHELL_BOTTOM.iter().take(count - rings);
    found.extend(bottom.map(|&(ratio, shape)| Partial { ratio, shape }));
    found
}

/// Modes of a solid of no regular shape: at places drawn from the description itself, so
/// that every hit is on the same object, spread from the fundamental to the top with more of
/// them higher up; how strongly each sounds depends on the point struck.
fn random_solid(description: &ImpactDescription, random: &mut Random) -> Vec<Partial> {
    let seed = u64::from(description.fundamental.to_bits()) << 32 | u64::from(description.count);
    let mut object = Random::new(seed);
    let span = description.top / description.fundamental;
    let mut found: Vec<Partial> = (0..description.count)
        .map(|i| {
            let place = if i == 0 {
                0.0
            } else {
                pow(between(&mut object, 0.0, 1.0), 0.8)
            };
            Partial {
                ratio: pow(span, place),
                shape: random.signed(),
            }
        })
        .collect();
    found.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
    found
}

/// The modes of one hit of `description`, which is checked: their frequencies moved by
/// `scale`, damped by the material, with their twins and the body; and the root of the sum
/// of the squares of the amplitudes of the modes without the point struck, which brings a
/// hit of few modes and one of many to about one level.
pub(super) fn modes(
    description: &ImpactDescription,
    scale: f32,
    random: &mut Random,
    rate: f32,
) -> (Vec<Mode>, f32) {
    let count = description.count as usize;
    let point = [between(random, 0.1, 0.9), between(random, 0.1, 0.9)];
    let partials = match description.modes {
        ModeShape::Plate => plate(description, point),
        ModeShape::Bar => bar(count, point[0]),
        ModeShape::Shell => shell(count, point[0]),
        ModeShape::Random => random_solid(description, random),
        ModeShape::Water => Vec::new(),
    };
    let highest = HIGHEST.min(0.47 * rate);
    let top = description.top / description.fundamental;
    // dB an octave as a power of the frequency: 20 log10(2) dB is a power of 1.
    let tilt = -description.rolloff / 6.020_6;
    let mut found = Vec::with_capacity(2 * count + 1);
    let mut sum = 0.0;
    for partial in partials.iter().filter(|p| p.ratio <= top).take(count) {
        let level = pow(partial.ratio, tilt);
        sum += level * level;
        let jitter = 1.0 + MODE_JITTER * random.signed();
        let freq = description.fundamental * partial.ratio * scale * jitter;
        if (LOWEST..highest).contains(&freq) {
            found.push(damped(description, freq, partial.shape * level));
        }
    }
    if description.twins > 0.0 {
        add_twins(&mut found, description.twins, random, highest);
    }
    if let Some(body) = description.body {
        let freq = body.frequency * scale;
        if (LOWEST..highest).contains(&freq) {
            found.push(Mode {
                freq,
                decay: body.damping,
                amplitude: body.level,
            });
        }
    }
    (found, sum.sqrt().max(f32::MIN_POSITIVE))
}

/// A mode at `freq` with the damping of the material of `description`.
fn damped(description: &ImpactDescription, freq: f32, amplitude: f32) -> Mode {
    Mode {
        freq,
        decay: description.damping + std::f32::consts::PI * freq * description.internal_friction,
        amplitude,
    }
}

/// Adds a twin a little above each mode: a symmetric object has pairs of modes at almost the
/// same frequency, which beat as a metal or a glass rings.
fn add_twins(modes: &mut Vec<Mode>, spread: f32, random: &mut Random, highest: f32) {
    let twins: Vec<Mode> = modes
        .iter()
        .map(|mode| Mode {
            freq: mode.freq * (1.0 + spread * between(random, 0.3, 1.0)),
            decay: mode.decay * between(random, 0.9, 1.1),
            amplitude: mode.amplitude * TWIN_LEVEL * between(random, 0.4, 1.0),
        })
        .filter(|twin| twin.freq < highest)
        .collect();
    modes.extend(twins);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratios(partials: &[Partial]) -> Vec<f32> {
        partials.iter().map(|p| p.ratio).collect()
    }

    #[test]
    fn a_square_plate_has_the_modes_of_m2_plus_n2() {
        let square = ImpactDescription {
            aspect: 1.0,
            stiffness_ratio: 1.0,
            ..ImpactDescription::default()
        };
        let found = ratios(&plate(&square, [0.3, 0.4]));
        // (1,1) = 2, (1,2) and (2,1) = 5, (2,2) = 8, (1,3) and (3,1) = 10: against 2.
        assert_eq!(&found[..6], &[1.0, 2.5, 2.5, 4.0, 5.0, 5.0]);
    }

    #[test]
    fn a_bar_has_the_modes_of_a_free_bar_and_its_middle_excites_no_odd_mode() {
        let found = bar(6, 0.5);
        let wanted = [1.0, 2.756, 5.404, 8.933, 13.344, 18.638];
        for (ratio, wanted) in ratios(&found).iter().zip(wanted) {
            assert!((ratio - wanted).abs() < 0.002 * wanted, "{ratio} {wanted}");
        }
        assert!(found[1].shape.abs() < 1e-6 && found[3].shape.abs() < 1e-6);
        assert!(found[0].shape > 0.99);
    }

    #[test]
    fn a_shell_has_the_bending_modes_of_a_ring_and_its_bottom() {
        let found = ratios(&shell(8, 0.5));
        assert_eq!(found.len(), 8);
        assert!((found[1] - 2.828).abs() < 0.01, "{}", found[1]);
        assert!((found[2] - 5.423).abs() < 0.01, "{}", found[2]);
        assert_eq!(&found[6..], &[1.71, 4.63]);
    }

    #[test]
    fn a_random_solid_is_the_same_object_at_every_hit() {
        let stone = ImpactDescription {
            modes: ModeShape::Random,
            fundamental: 700.0,
            top: 14_000.0,
            count: 40,
            ..ImpactDescription::default()
        };
        let one = random_solid(&stone, &mut Random::new(1));
        let other = random_solid(&stone, &mut Random::new(2));
        assert_eq!(ratios(&one), ratios(&other));
        assert_ne!(one[5].shape, other[5].shape);
        assert_eq!(one[0].ratio, 1.0);
        assert!(one.iter().all(|p| (1.0..=20.0).contains(&p.ratio)));
    }
}
