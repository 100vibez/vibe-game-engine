//! The parts that the models of steps are made of, on whole buffers of samples: the force of
//! the foot, noise, filters and grains, as `tools/sound-study/steps.py` and `dsp.py` make
//! them. Every function of them is exact to the bit on every machine.

use crate::synth::math::{exp, pow, sin_turns};
use crate::synth::random::Random;

use super::description::Band;

/// The heel rises in 12 ms and falls by e in 70 ms.
const HEEL: [f32; 2] = [0.012, 0.07];
/// The ball of the foot rises in 40 ms, as half a cosine, and falls by e in 90 ms.
const TOE: [f32; 2] = [0.04, 0.09];
/// A step lasts its gap plus this.
pub(crate) const AFTER_GAP: f32 = 0.22;
/// The level of the ball of the foot against the heel, drawn between the two.
const TOE_LEVEL: [f32; 2] = [0.55, 0.8];

/// A number in [`low`, `high`).
pub(crate) fn between(random: &mut Random, [low, high]: [f32; 2]) -> f32 {
    low + (high - low) * f32::midpoint(random.signed(), 1.0)
}

/// A number in [0, 1).
pub(crate) fn chance(random: &mut Random) -> f32 {
    f32::midpoint(random.signed(), 1.0)
}

/// The force of the foot over time: the heel, then the ball of the foot from `gap` seconds,
/// at `toe` of the heel, the larger of the two at each sample, times `weight`.
pub(crate) fn force(gap: f32, weight: f32, toe: f32, rate: f32) -> Vec<f32> {
    let length = ((gap + AFTER_GAP) * rate) as usize;
    let toe_at = gap * rate;
    (0..length)
        .map(|i| {
            let i = i as f32;
            weight * heel_at(i, rate).max(toe * toe_at_sample(i - toe_at, rate))
        })
        .collect()
}

/// The force of the ball of the foot alone, as [`force`] uses it, before its level.
#[cfg(test)]
pub(crate) fn toe_alone(gap: f32, rate: f32) -> Vec<f32> {
    let length = ((gap + AFTER_GAP) * rate) as usize;
    (0..length)
        .map(|i| toe_at_sample(i as f32 - gap * rate, rate))
        .collect()
}

/// The level of the ball of the foot of one step, drawn from its seed.
pub(crate) fn toe_level(random: &mut Random) -> f32 {
    between(random, TOE_LEVEL)
}

fn heel_at(i: f32, rate: f32) -> f32 {
    let rise = HEEL[0] * rate;
    if i < rise {
        i / rise
    } else {
        exp(-(i - rise) / (HEEL[1] * rate))
    }
}

fn toe_at_sample(j: f32, rate: f32) -> f32 {
    let rise = TOE[0] * rate;
    if j < 0.0 {
        0.0
    } else if j < rise {
        0.5 - 0.5 * sin_turns(0.5 * j / rise + 0.25)
    } else {
        exp(-(j - rise) / (TOE[1] * rate))
    }
}

/// `count` samples of white noise in [-1, 1).
pub(crate) fn white(random: &mut Random, count: usize) -> Vec<f32> {
    (0..count).map(|_| random.signed()).collect()
}

/// A low-pass of one pole at `cutoff` Hz.
pub(crate) fn one_pole(signal: &[f32], cutoff: f32, rate: f32) -> Vec<f32> {
    let a = exp(-std::f32::consts::TAU * cutoff / rate);
    let mut y = 0.0;
    signal
        .iter()
        .map(|x| {
            y = (1.0 - a) * x + a * y;
            y
        })
        .collect()
}

/// The kinds of filters of two poles of the cookbook of Robert Bristow-Johnson ("Cookbook
/// formulae for audio EQ biquad filter coefficients").
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Low,
    High,
    /// A band-pass whose gain at its centre is 1.
    Band,
}

/// `signal` through a filter of two poles of `kind` at `freq` Hz with the quality `q`.
pub(crate) fn biquad(signal: &[f32], kind: Kind, freq: f32, q: f32, rate: f32) -> Vec<f32> {
    let freq = freq.clamp(10.0, 0.49 * rate);
    let turns = freq / rate;
    let (sin, cos) = (sin_turns(turns), sin_turns(turns + 0.25));
    let alpha = sin / (2.0 * q.max(0.05));
    let b = match kind {
        Kind::Low => [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
        Kind::High => [
            f32::midpoint(1.0, cos),
            -(1.0 + cos),
            f32::midpoint(1.0, cos),
        ],
        Kind::Band => [alpha, 0.0, -alpha],
    };
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = (b[0] / a0, b[1] / a0, b[2] / a0);
    let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    signal
        .iter()
        .map(|&x| {
            let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
        .collect()
}

/// `signal` through the resonances of a surface in parallel, each moved by up to 10 %.
pub(crate) fn resonate(signal: &[f32], bands: &[Band], random: &mut Random, rate: f32) -> Vec<f32> {
    let mut out = vec![0.0; signal.len()];
    for &[centre, q, gain] in bands {
        let centre = centre * between(random, [0.9, 1.1]);
        let band = biquad(signal, Kind::Band, centre, q, rate);
        add_into(&mut out, &band, 0, gain);
    }
    out
}

/// Adds `source` times `gain` into `target` from `at`, as far as `target` goes.
pub(crate) fn add_into(target: &mut [f32], source: &[f32], at: usize, gain: f32) {
    let Some(target) = target.get_mut(at..) else {
        return;
    };
    for (t, s) in target.iter_mut().zip(source) {
        *t += gain * s;
    }
}

/// How the grains of [`grains`] come: their rate at a force of 1, the seconds in which each
/// falls by e, and how much the rate follows the rise of the force.
#[derive(Clone, Copy)]
pub(crate) struct Grains {
    pub rate: f32,
    pub grain: f32,
    pub shape: f32,
}

/// Many small collisions: their rate follows the force and its rise, each a burst of noise
/// that falls by e in `grain` seconds, with sizes from a power law (Pareto 2.2), so a few are
/// much louder than the rest. Returns the samples and how many grains started.
pub(crate) fn grains(
    force: &[f32],
    how: Grains,
    random: &mut Random,
    rate: f32,
) -> (Vec<f32>, usize) {
    let mut out = vec![0.0; force.len() + (10.0 * how.grain * rate) as usize];
    let decay = exp(-1.0 / (how.grain * rate));
    let (mut before, mut started) = (0.0, 0);
    for (i, &f) in force.iter().enumerate() {
        let rise = (f - before).max(0.0) * rate * 0.02;
        before = f;
        let density = how.rate * ((1.0 - how.shape) * f + how.shape * rise.min(3.0)) / rate;
        if chance(random) >= density {
            continue;
        }
        started += 1;
        let size = pow(1.0 - chance(random), -1.0 / 2.2) - 1.0;
        let sign = if random.signed() < 0.0 { -1.0 } else { 1.0 };
        let mut amplitude = size.min(6.0) * (0.3 + f) * sign;
        for sample in &mut out[i..] {
            if amplitude.abs() <= 1e-4 {
                break;
            }
            *sample += amplitude * random.signed();
            amplitude *= decay;
        }
    }
    (out, started)
}

/// The low thud of the weight landing: noise shaped by the square of the force, through two
/// low-passes of one pole at `cutoff`.
pub(crate) fn thud(
    force: &[f32],
    cutoff: f32,
    level: f32,
    random: &mut Random,
    rate: f32,
) -> Vec<f32> {
    let shaped: Vec<f32> = force
        .iter()
        .map(|f| level * f * f * random.signed())
        .collect();
    one_pole(&one_pole(&shaped, cutoff, rate), cutoff, rate)
}
