//! The three models of steps of REQ-AUDIO-024, each from the force of the foot, as
//! `tools/sound-study/steps.py` makes them.

use crate::synth::math::{pow, sin_turns};
use crate::synth::random::Random;
use crate::synth::resonators::{Mode, Resonators};

use super::description::{BoardSteps, GrainSteps, GrassSteps};
use super::parts::{
    add_into, between, biquad, chance, grains, one_pole, resonate, thud, white, Grains, Kind,
};

/// The quality of the low-passes and high-passes of the models.
const BUTTERWORTH: f32 = 0.7;

/// Gravel, snow, sand: grains through the resonances of the surface, over a thud.
pub(crate) fn grain_steps(
    how: &GrainSteps,
    force: &[f32],
    random: &mut Random,
    rate: f32,
) -> Vec<f32> {
    let made = Grains {
        rate: how.rate,
        grain: how.grain,
        shape: how.shape,
    };
    let (started, _) = grains(force, made, random, rate);
    let mut out = resonate(&started, &how.bands, random, rate);
    for _ in 0..how.lowpasses {
        out = biquad(&out, Kind::Low, how.lowpass, BUTTERWORTH, rate);
    }
    let weight = thud(force, how.thud, how.thud_level, random, rate);
    add_into(&mut out, &weight, 0, 1.0);
    out
}

/// Grass: a thud of the soil, a swish of blades brushed as the shoe lands and lifts, and a
/// few dry stems that snap.
pub(crate) fn grass_steps(
    how: &GrassSteps,
    force: &[f32],
    random: &mut Random,
    rate: f32,
) -> Vec<f32> {
    let mut out = thud(force, how.thud, how.thud_level, random, rate);
    let brush = white(random, force.len());
    let lagged = one_pole(force, 12.0, rate);
    let swish: Vec<f32> = (brush.iter().zip(&lagged).zip(force))
        .map(|((b, l), f)| b * (0.6 * l + 0.4 * f))
        .collect();
    let swish = biquad(&swish, Kind::High, how.swish[0], BUTTERWORTH, rate);
    let swish = biquad(&swish, Kind::Low, how.swish[1], BUTTERWORTH, rate);
    add_into(&mut out, &swish, 0, how.swish_level);
    let stems = Grains {
        rate: how.stems,
        grain: how.stem,
        shape: 0.6,
    };
    let (snaps, _) = grains(force, stems, random, rate);
    let snaps = resonate(&snaps, &how.stem_bands, random, rate);
    add_into(&mut out, &snaps, 0, 1.0);
    biquad(&out, Kind::Low, how.lowpass, BUTTERWORTH, rate)
}

/// The speeds in m/s with which the heel and the toe strike the board in a step of `force`,
/// drawn from the seed: proportional to the force.
pub(crate) fn strikes(how: &BoardSteps, force: f32, random: &mut Random) -> [f32; 2] {
    [
        force * between(random, how.heel),
        force * between(random, how.toe),
    ]
}

/// A floor board: its modes under the heel and under the toe, a scuff of the sole shaped by
/// the force, and in some steps a creak just before the toe.
pub(crate) fn board_steps(
    how: &BoardSteps,
    (force, weight, gap): (&[f32], f32, f32),
    random: &mut Random,
    rate: f32,
) -> Vec<f32> {
    let length = force.len() + (0.25 * rate) as usize;
    let [heel, toe] = strikes(how, weight, random);
    let toe_at = (gap * rate) as usize;
    let mut out = board(how, (heel, how.contact[0]), random, (length, rate));
    let toe_sound = board(how, (toe, how.contact[1]), random, (length - toe_at, rate));
    add_into(&mut out, &toe_sound, toe_at, 1.0);
    let scuff = biquad(
        &white(random, force.len()),
        Kind::Band,
        how.scuff,
        0.8,
        rate,
    );
    let rolled: Vec<f32> = scuff.iter().zip(force).map(|(s, f)| s * f).collect();
    add_into(&mut out, &rolled, 0, how.scuff_level);
    if chance(random) < how.creak {
        let at = toe_at.saturating_sub((0.04 * rate) as usize);
        let sound = creak(how, random, rate);
        add_into(&mut out, &sound, at, how.creak_level);
    }
    out
}

/// The modes of the board under one strike of `speed` lasting `contact` seconds, struck at a
/// point drawn from the seed: `length` samples.
pub(crate) fn board(
    how: &BoardSteps,
    (speed, contact): (f32, f32),
    random: &mut Random,
    (length, rate): (usize, f32),
) -> Vec<f32> {
    let point = [between(random, [0.2, 0.8]), between(random, [0.2, 0.8])];
    let modes = plate_modes(how, point, random, rate);
    let width = ((contact * rate) as usize).max(2);
    // Half a sine of unit area, so the response does not depend on the width.
    let pulse: Vec<f32> = (0..width)
        .map(|i| 2.0 / width as f32 * sin_turns(f32::midpoint(i as f32, 0.5) / width as f32))
        .collect();
    let mut resonators = Resonators::new(modes, rate, width);
    (0..length)
        .map(|i| resonators.process(i, speed * pulse.get(i).copied().unwrap_or(0.0)))
        .collect()
}

/// The modes of a board on joists, a plate held at its edges, struck at `point`: each damped
/// by the wood, quieter higher up, and moved by up to 0.4 %.
fn plate_modes(how: &BoardSteps, point: [f32; 2], random: &mut Random, rate: f32) -> Vec<Mode> {
    let across = how.stiffness_ratio / (how.aspect * how.aspect);
    let base = 1.0 + across;
    let top = how.top.min(0.47 * rate);
    let mut found: Vec<(f32, f32)> = Vec::new();
    for m in 1..14_u8 {
        for n in 1..14_u8 {
            let (m, n) = (f32::from(m), f32::from(n));
            let freq = how.fundamental * (m * m + n * n * across) / base;
            if freq < top {
                let shape = sin_turns(0.5 * m * point[0]) * sin_turns(0.5 * n * point[1]);
                found.push((freq, shape));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(usize::from(how.modes));
    found
        .into_iter()
        .map(|(freq, shape)| {
            let freq = freq * (1.0 + between(random, [-0.004, 0.004]));
            Mode {
                freq,
                decay: how.damping + std::f32::consts::PI * freq * how.internal_friction,
                amplitude: shape * pow(how.fundamental / freq, how.tilt),
            }
        })
        .collect()
}

/// A board that slips against a nail: a train of pulses whose rate starts between 30 and 45
/// a second and wanders, never below 20, through the resonances of the board.
fn creak(how: &BoardSteps, random: &mut Random, rate: f32) -> Vec<f32> {
    let count = (between(random, [0.12, 0.22]) * rate) as usize;
    let mut train = vec![0.0; count];
    let (mut phase, mut pulses) = (0.0, between(random, [30.0, 45.0]));
    for (i, sample) in train.iter_mut().enumerate() {
        pulses += between(random, [-0.4, 0.5]);
        phase += pulses.max(20.0) / rate;
        if phase >= 1.0 {
            phase -= 1.0;
            *sample = sin_turns(0.5 * i as f32 / count as f32);
        }
    }
    resonate(&train, &how.creak_bands, random, rate)
}
