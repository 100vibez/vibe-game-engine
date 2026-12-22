//! REQ-AUDIO-024, criteria 1 to 6 and 8: the steps of the shipped surfaces, rendered alone at
//! 48 kHz.

use super::models::strikes;
use super::parts::{force, toe_alone, toe_level};
use super::*;
use crate::synth::random::Random;
use crate::SurfaceSounds;

const RATE: u32 = 48_000;
const GAP: f32 = 0.105;

/// The steps of a shipped `.vsurface` file.
fn parsed(text: &str) -> StepsDescription {
    let surface = SurfaceSounds::parse(text).expect("a surface");
    surface.steps.expect("a description of steps")
}

/// The four shipped steps, by name.
pub(crate) fn shipped() -> [(&'static str, StepsDescription); 4] {
    [
        (
            "gravel",
            parsed(include_str!(
                "../../../../../assets/surfaces/gravel.vsurface"
            )),
        ),
        (
            "snow",
            parsed(include_str!("../../../../../assets/surfaces/snow.vsurface")),
        ),
        (
            "grass",
            parsed(include_str!(
                "../../../../../assets/surfaces/grass.vsurface"
            )),
        ),
        (
            "wood",
            parsed(include_str!("../../../../../assets/surfaces/wood.vsurface")),
        ),
    ]
}

fn named(name: &str) -> StepsDescription {
    let found = shipped().into_iter().find(|(shipped, _)| *shipped == name);
    found.expect("a shipped step").1
}

fn step(force: f32, gap: f32, seed: u64) -> Step {
    Step { force, gap, seed }
}

fn rms(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / samples.len().max(1) as f64).sqrt() as f32
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |top, s| top.max(s.abs()))
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        f32::midpoint(values[middle - 1], values[middle])
    } else {
        values[middle]
    }
}

/// The power of each bin of the spectrum, zero-padded to the next power of two, with the
/// width of a bin in Hz.
fn spectrum(samples: &[f32]) -> (Vec<f64>, f64) {
    let size = samples.len().next_power_of_two();
    let mut re: Vec<f64> = samples.iter().map(|s| f64::from(*s)).collect();
    re.resize(size, 0.0);
    let mut im = vec![0.0; size];
    fft(&mut re, &mut im);
    let power = (0..size / 2)
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .collect();
    (power, f64::from(RATE) / size as f64)
}

/// An iterative radix-2 Fourier transform, in place.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut length = 2;
    while length <= n {
        let angle = -std::f64::consts::TAU / length as f64;
        for start in (0..n).step_by(length) {
            for k in 0..length / 2 {
                let (sin, cos) = (angle * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + length / 2);
                let (tr, ti) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        length <<= 1;
    }
}

/// The share of the power from 20 Hz to 20 kHz that lies in [`low`, `high`] Hz.
fn share(samples: &[f32], low: f64, high: f64) -> f64 {
    let (power, width) = spectrum(samples);
    let band = |from: f64, to: f64| -> f64 {
        (power.iter().enumerate())
            .filter(|(k, _)| (from..=to).contains(&(*k as f64 * width)))
            .map(|(_, p)| p)
            .sum()
    };
    band(low.max(20.0), high.min(20_000.0)) / band(20.0, 20_000.0)
}

/// The mean frequency from 20 Hz to 20 kHz, weighted by the power.
fn centroid(samples: &[f32]) -> f64 {
    let (power, width) = spectrum(samples);
    let heard = (power.iter().enumerate())
        .filter(|(k, _)| (20.0..=20_000.0).contains(&(*k as f64 * width)));
    let (weighted, total) = heard.fold((0.0, 0.0), |(w, t), (k, p)| {
        (w + k as f64 * width * p, t + p)
    });
    weighted / total
}

#[test]
fn req_audio_024_a_step_gives_the_same_samples_and_another_seed_others() {
    for (name, steps) in shipped() {
        let first = steps.render(step(1.0, GAP, 3), RATE);
        let bits: Vec<u32> = first.iter().map(|s| s.to_bits()).collect();
        let again: Vec<u32> = (steps.render(step(1.0, GAP, 3), RATE).iter())
            .map(|s| s.to_bits())
            .collect();
        assert_eq!(bits, again, "{name}");
        for other in [step(1.0, GAP, 4), step(1.2, GAP, 3), step(1.0, 0.09, 3)] {
            assert_ne!(first, steps.render(other, RATE), "{name} {other:?}");
        }
    }
}

#[test]
fn req_audio_024_the_force_has_a_heel_and_a_toe_after_the_gap() {
    let rate = RATE as f32;
    for (gap, weight) in [(0.085, 1.0), (0.105, 0.5), (0.125, 2.2)] {
        let toe = toe_level(&mut Random::new(1));
        let force = force(gap, weight, toe, rate);
        let (top, at) =
            (force.iter().enumerate()).fold(
                (0.0, 0),
                |(top, at), (i, f)| if *f > top { (*f, i) } else { (top, at) },
            );
        assert!((top / weight - 1.0).abs() < 0.01, "{top}");
        assert!(at.abs_diff((0.012 * rate) as usize) <= 1, "{at}");
        let alone = toe_alone(gap, rate);
        let start = alone.iter().position(|f| *f > 0.0).expect("a toe");
        assert!(start.abs_diff((gap * rate) as usize) <= 1, "{start}");
        assert_eq!(
            force.len(),
            ((gap + 0.22) * rate) as usize,
            "0 after the gap and 220 ms"
        );
    }
}

#[test]
fn req_audio_024_a_harder_step_is_louder() {
    for (name, steps) in shipped() {
        let level = |force: f32| {
            median(
                (1..=20)
                    .map(|seed| rms(&steps.render(step(force, GAP, seed), RATE)))
                    .collect(),
            )
        };
        let (half, one, two) = (level(0.5), level(1.0), level(2.0));
        assert!(
            two >= 1.5 * one && one >= 1.5 * half,
            "{name}: {half} {one} {two}"
        );
    }
    let StepsDescription::Board(wood) = named("wood") else {
        panic!("wood is a board");
    };
    for seed in 1..=20 {
        let at_one = strikes(&wood, 1.0, &mut Random::new(seed));
        let at_two = strikes(&wood, 2.0, &mut Random::new(seed));
        assert_eq!(at_two, at_one.map(|speed| 2.0 * speed));
    }
}

#[test]
fn req_audio_024_the_models_keep_their_character() {
    let centroids = |name| {
        let steps = named(name);
        median(
            (1..=20)
                .map(|seed| centroid(&steps.render(step(1.0, GAP, seed), RATE)) as f32)
                .collect(),
        )
    };
    assert!(centroids("gravel") > centroids("snow"));
    for seed in 1..=20 {
        let snow = named("snow").render(step(1.0, GAP, seed), RATE);
        assert!(share(&snow, 20.0, 4000.0) >= 0.9, "snow {seed}");
        let grass = named("grass").render(step(1.0, GAP, seed), RATE);
        assert!(share(&grass, 2500.0, 20_000.0) >= 0.2, "grass {seed}");
    }
    let StepsDescription::Board(wood) = named("wood") else {
        panic!("wood is a board");
    };
    for (gap, seed) in [(0.085, 1), (0.105, 2), (0.125, 3)] {
        let start = toe_modes_start(&wood, gap, seed);
        let at = (gap * RATE as f32) as usize;
        assert!(
            start.abs_diff(at) <= 1,
            "gap {gap}: the toe at {start}, not {at}"
        );
    }
}

/// The first sample of the modes of the toe alone on the board: the step rendered with a
/// heel that strikes at no speed, no scuff and no creak.
fn toe_modes_start(wood: &BoardSteps, gap: f32, seed: u64) -> usize {
    let toe_alone = BoardSteps {
        heel: [0.0, 0.0],
        scuff_level: 0.0,
        creak: 0.0,
        ..wood.clone()
    };
    let samples = StepsDescription::Board(toe_alone).render(step(1.0, gap, seed), RATE);
    samples
        .iter()
        .position(|s| *s != 0.0)
        .expect("the toe sounds")
}

/// Apart from the other models, because its 200 steps take most of the time of criterion 4.
#[test]
fn req_audio_024_three_in_ten_steps_on_wood_creak() {
    let StepsDescription::Board(wood) = named("wood") else {
        panic!("wood is a board");
    };
    let creak = creak_alone(&wood);
    let creaks = (1..=200)
        .filter(|seed| {
            let samples = creak.render(step(1.0, GAP, *seed), RATE);
            samples.iter().any(|s| *s != 0.0)
        })
        .count();
    assert!((40..=80).contains(&creaks), "{creaks} of 200 creak");
}

/// The creak of the steps on the board alone: they strike at no speed and do not scuff, so
/// a step without a creak is silent. The modes, silent too, are damped the most, so that they
/// are not computed for long; their number stays, and with it the numbers drawn from the seed
/// before the creak.
fn creak_alone(wood: &BoardSteps) -> StepsDescription {
    StepsDescription::Board(BoardSteps {
        heel: [0.0, 0.0],
        toe: [0.0, 0.0],
        scuff_level: 0.0,
        damping: 1000.0,
        ..wood.clone()
    })
}

#[test]
fn req_audio_024_a_step_ends() {
    let silent = (0.01 * RATE as f32) as usize;
    for (name, steps) in shipped() {
        for seed in 1..=20 {
            for (force, gap) in [(0.3825, 0.085), (0.3825, 0.125), (2.2, 0.085), (2.2, 0.125)] {
                let samples = steps.render(step(force, gap, seed), RATE);
                assert!(
                    samples.len() <= (0.6 * RATE as f32) as usize,
                    "{name} {seed}"
                );
                let top = peak(&samples);
                let tail = &samples[samples.len() - silent..];
                assert!(peak(tail) < 1e-4 * top, "{name} {seed} {force} {gap}");
            }
        }
    }
}

#[test]
fn req_audio_024_the_shipped_steps_stay_below_full_scale() {
    let most = 10.0_f32.powf(-1.0 / 20.0);
    for (name, steps) in shipped() {
        for seed in 1..=20 {
            for gap in [0.085, 0.105, 0.125] {
                let top = peak(&steps.render(step(2.2, gap, seed), RATE));
                assert!(top < most, "{name} {seed} {gap}: {top}");
            }
        }
    }
}

#[test]
fn req_audio_024_values_out_of_range_give_finite_samples() {
    let wild = [f32::NAN, f32::INFINITY, -1.0e9, 1.0e9, 0.0];
    for value in wild {
        let grains = GrainSteps {
            rate: value,
            grain: value,
            shape: value,
            bands: vec![[value; 3]; 20],
            lowpass: value,
            lowpasses: 255,
            thud: value,
            thud_level: value,
            volume: value,
        };
        let grass = GrassSteps {
            thud: value,
            swish: [value; 2],
            stems: value,
            stem: value,
            lowpass: value,
            ..GrassSteps::default()
        };
        let board = BoardSteps {
            fundamental: value,
            aspect: value,
            modes: u16::MAX,
            top: value,
            damping: value,
            heel: [value; 2],
            contact: [value; 2],
            creak: value,
            ..BoardSteps::default()
        };
        for steps in [
            StepsDescription::Grains(grains),
            StepsDescription::Grass(grass),
            StepsDescription::Board(board),
        ] {
            let samples = steps.render(step(value, value, 1), RATE);
            assert!(
                samples.iter().all(|s| s.is_finite() && s.abs() < 1.0),
                "{value}"
            );
            assert!(samples.len() <= (0.6 * RATE as f32) as usize);
        }
    }
}

/// The description with its volume times `factor`.
fn scaled(steps: &StepsDescription, factor: f32) -> StepsDescription {
    let mut steps = steps.clone();
    match &mut steps {
        StepsDescription::Grains(how) => how.volume *= factor,
        StepsDescription::Grass(how) => how.volume *= factor,
        StepsDescription::Board(how) => how.volume *= factor,
    }
    steps
}

/// Prints the measures of the shipped steps, to tune their files: run by hand. The levels
/// are those of the files; the peak is found at a hundredth of the volume, below the ceiling.
#[test]
#[ignore = "prints the measures of the shipped steps; run by hand"]
fn measures_of_the_shipped_steps() {
    for (name, steps) in shipped() {
        let quiet = scaled(&steps, 0.01);
        let level = |force: f32| {
            median(
                (1..=20)
                    .map(|seed| rms(&quiet.render(step(force, GAP, seed), RATE)))
                    .collect(),
            ) * 100.0
        };
        let top = (1..=20)
            .flat_map(|seed| {
                [0.085, 0.105, 0.125].map(|gap| peak(&quiet.render(step(2.2, gap, seed), RATE)))
            })
            .fold(0.0, f32::max)
            * 100.0;
        let centre = median(
            (1..=20)
                .map(|seed| centroid(&steps.render(step(1.0, GAP, seed), RATE)) as f32)
                .collect(),
        );
        println!("{name}: rms {:.4} {:.4} {:.4} (ratios {:.2} {:.2}), peak at 2.2 {top:.3}, centroid {centre:.0}", level(0.5), level(1.0), level(2.0), level(1.0) / level(0.5), level(2.0) / level(1.0));
    }
}
