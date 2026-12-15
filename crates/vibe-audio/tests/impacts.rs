//! Impacts of the four surfaces shipped in `assets/surfaces/` (REQ-AUDIO-010, ADR-0124):
//! their levels and ends, WAV files to look at and listen to, and the processor time of a
//! voice.
//!
//! The files and the measures are ignored by default and run by hand:
//!
//! ```text
//! cargo test -p vibe-audio --release --test impacts -- --ignored --nocapture --test-threads 1
//! ```
//!
//! The files go to `target/impacts/` of the workspace, named `new-<surface>-<force>-<size>.wav`;
//! `python3 tools/sound-study/compare_impacts.py` then renders the prototype's same hits
//! beside them, draws their pictures and writes the page `target/impacts/index.html`.

#[path = "common/mod.rs"]
mod common;

use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use vibe_audio::synth::{Filter, FilterMode, ImpactVoice};
use vibe_audio::{Hit, ImpactDescription, SurfaceSounds};

const RATE: u32 = 48_000;

/// The surfaces shipped, with the seconds between the hits of a file (as in the study).
const SURFACES: [(&str, &str, f32); 4] = [
    (
        "wood",
        include_str!("../../../assets/surfaces/wood.vsurface"),
        0.55,
    ),
    (
        "metal",
        include_str!("../../../assets/surfaces/metal.vsurface"),
        2.0,
    ),
    (
        "stone",
        include_str!("../../../assets/surfaces/stone.vsurface"),
        0.5,
    ),
    (
        "glass",
        include_str!("../../../assets/surfaces/glass.vsurface"),
        1.4,
    ),
];

/// The forces of the study, as speeds in m/s.
const FORCES: [(&str, f32); 3] = [("soft", 0.6), ("medium", 2.0), ("hard", 6.0)];

/// The sizes of the files, against the reference size of a surface.
const SIZES: [(&str, f32); 2] = [("reference", 1.0), ("double", 2.0)];

/// −1 dBFS.
const PEAK: f32 = 0.891;

fn impact(text: &str) -> ImpactDescription {
    SurfaceSounds::parse(text)
        .expect("a shipped surface")
        .impact
        .expect("an impact")
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn decibels(amplitude: f32) -> f32 {
    20.0 * amplitude.max(1e-12).log10()
}

#[test]
fn req_audio_010_the_shipped_surfaces_stay_below_their_peak_and_end_at_silence() {
    for (name, text, _) in SURFACES {
        let impact = impact(text);
        for size in [0.25, 1.0, 4.0] {
            for seed in 1..=20 {
                // The fastest hit: a faster one sounds as this one.
                let hit = Hit {
                    speed: 15.0,
                    size: impact.size * size,
                    seed,
                };
                let samples = impact.render(hit, RATE);
                let peak = peak_of(&samples);
                let what = format!("{name}, size {size}, seed {seed}");
                assert!(peak < PEAK, "{what}: {:.2} dBFS", decibels(peak));
                assert!(peak > 0.1, "{what}: {:.2} dBFS", decibels(peak));
                let end = peak_of(&samples[samples.len() - 48..]);
                assert!(end < 1e-4 * peak, "{what}: ends at {end} of {peak}");
            }
        }
    }
}

#[test]
fn req_audio_010_a_harder_hit_on_a_shipped_surface_is_louder_and_brighter() {
    for (name, text, _) in SURFACES {
        let impact = impact(text);
        let measured: Vec<(f32, Measured)> = FORCES
            .iter()
            .map(|(_, speed)| {
                let hit = Hit {
                    speed: *speed,
                    size: impact.size,
                    seed: 4,
                };
                let samples = impact.render(hit, RATE);
                (peak_of(&samples), measure(&samples))
            })
            .collect();
        for pair in measured.windows(2) {
            let ((soft_peak, soft), (hard_peak, hard)) = (&pair[0], &pair[1]);
            assert!(*hard_peak > 2.0 * soft_peak, "{name}");
            assert!(hard.above_2k > 1.05 * soft.above_2k, "{name}");
        }
    }
}

/// What a hit measures: its length, its share of energy above 2 kHz (through a high-pass of
/// 12 dB an octave), and the seconds in which its energy falls by 60 dB (twice the fall from
/// −5 to −35 dB of the energy that is left, after Schroeder).
struct Measured {
    seconds: f32,
    above_2k: f32,
    t60: f32,
}

fn measure(samples: &[f32]) -> Measured {
    let mut high = Filter::new(FilterMode::HighPass, 2_000.0, 0.0, RATE);
    let total: f64 = samples.iter().map(|s| f64::from(s * s)).sum();
    let above: f64 = samples
        .iter()
        .map(|s| f64::from(high.process(*s)).powi(2))
        .sum();
    let mut left = total;
    let (mut at_5, mut at_35) = (None, None);
    for (i, s) in samples.iter().enumerate() {
        left -= f64::from(s * s);
        let db = 10.0 * (left.max(1e-30) / total).log10();
        if at_5.is_none() && db < -5.0 {
            at_5 = Some(i);
        }
        if at_35.is_none() && db < -35.0 {
            at_35 = Some(i);
            break;
        }
    }
    let fall = at_35.unwrap_or(samples.len()) - at_5.unwrap_or(0);
    Measured {
        seconds: samples.len() as f32 / RATE as f32,
        above_2k: (above / total) as f32,
        t60: 2.0 * fall as f32 / RATE as f32,
    }
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/impacts");
    std::fs::create_dir_all(&dir).expect("the folder of the impacts");
    dir.canonicalize().expect("the folder of the impacts")
}

/// Three hits of one surface, force and size, each from another seed, `gap` seconds apart.
fn three_hits(impact: &ImpactDescription, speed: f32, size: f32, gap: f32) -> Vec<f32> {
    let mut all = Vec::new();
    for (k, seed) in [11_u64, 12, 13].into_iter().enumerate() {
        let at = ((0.05 + k as f32 * gap) * RATE as f32) as usize;
        let hit = Hit {
            speed,
            size: impact.size * size,
            seed,
        };
        let samples = impact.render(hit, RATE);
        if all.len() < at + samples.len() {
            all.resize(at + samples.len(), 0.0);
        }
        for (i, s) in samples.iter().enumerate() {
            all[at + i] += s;
        }
    }
    all.resize(all.len() + RATE as usize / 20, 0.0);
    all
}

#[test]
#[ignore = "writes WAV files to look at and listen to; run by hand"]
fn the_shipped_surfaces_are_written_as_wav_files() {
    println!("| File | Peak before the gain of its group | Modes | Above 2 kHz | T60 |");
    println!("|---|---|---|---|---|");
    for (name, text, gap) in SURFACES {
        let impact = impact(text);
        let mut files = Vec::new();
        for (force, speed) in FORCES {
            for (size_name, size) in SIZES {
                let samples = three_hits(&impact, speed, size, gap);
                let hit = Hit {
                    speed,
                    size: impact.size * size,
                    seed: 11,
                };
                let one = impact.render(hit, RATE);
                let modes = ImpactVoice::new(&impact, hit, RATE).modes();
                let m = measure(&one);
                println!(
                    "| {name}-{force}-{size_name} | {:.1} dBFS | {modes} | {:.1} % | {:.2} s ({:.2} s long) |",
                    decibels(peak_of(&one)),
                    100.0 * m.above_2k,
                    m.t60,
                    m.seconds
                );
                files.push((format!("new-{name}-{force}-{size_name}"), samples));
            }
        }
        // One gain for the files of a surface, as in the study: their levels compare.
        let loudest = files.iter().map(|(_, s)| peak_of(s)).fold(0.0, f32::max);
        let gain = 0.841 / loudest;
        for (file, samples) in files {
            let scaled: Vec<f32> = samples.iter().map(|s| s * gain).collect();
            let path = out_dir().join(format!("{file}.wav"));
            std::fs::write(&path, common::wav(RATE, &scaled)).expect("the WAV file");
        }
    }
}

/// Impacts measured for each surface, at 2 m/s.
const IMPACTS: u64 = 64;

/// The median of three runs of a measure, by its time: the machine is shared.
fn median_of_three<T>(mut measure: impl FnMut() -> (Duration, T)) -> (Duration, T) {
    let mut runs: Vec<(Duration, T)> = (0..3).map(|_| measure()).collect();
    runs.sort_by_key(|run| run.0);
    runs.swap_remove(1)
}

/// Makes `IMPACTS` voices of one surface and runs them to their ends: the time to make them,
/// the time of their samples, the seconds of sound, and the modes of the first.
fn run_impacts(impact: &ImpactDescription) -> (Duration, (Duration, f64, usize)) {
    let start = Instant::now();
    let mut voices: Vec<ImpactVoice> = (0..IMPACTS)
        .map(|seed| {
            let hit = Hit {
                speed: 2.0,
                size: impact.size,
                seed,
            };
            ImpactVoice::new(impact, hit, RATE)
        })
        .collect();
    let made = start.elapsed();
    let modes = voices[0].modes();
    let samples: usize = voices.iter().map(ExactSizeIterator::len).sum();
    let start = Instant::now();
    let mut sum = 0.0;
    for voice in &mut voices {
        sum += voice.by_ref().sum::<f32>();
    }
    black_box(sum);
    let seconds = samples as f64 / f64::from(RATE);
    (start.elapsed(), (made, seconds, modes))
}

/// The time of the first 0.1 s of `IMPACTS` voices, while all their modes sound.
fn run_starts(impact: &ImpactDescription) -> (Duration, ()) {
    let mut voices: Vec<ImpactVoice> = (0..IMPACTS)
        .map(|seed| {
            let hit = Hit {
                speed: 2.0,
                size: impact.size,
                seed,
            };
            ImpactVoice::new(impact, hit, RATE)
        })
        .collect();
    let start = Instant::now();
    let mut sum = 0.0;
    for voice in &mut voices {
        sum += voice.by_ref().take(RATE as usize / 10).sum::<f32>();
    }
    black_box(sum);
    (start.elapsed(), ())
}

#[test]
#[ignore = "a measure of the processor time, run by hand in a release build"]
fn processor_time_of_an_impact() {
    println!("| Surface | Modes | Length | µs per second of sound | In its first 0.1 s | Made |");
    println!("|---|---|---|---|---|---|");
    for (name, text, _) in SURFACES {
        let impact = impact(text);
        let (time, (made, seconds, modes)) = median_of_three(|| run_impacts(&impact));
        let (starts, ()) = median_of_three(|| run_starts(&impact));
        println!(
            "| {name} | {modes} | {:.2} s | {:.0} | {:.0} | {:.1} µs |",
            seconds / IMPACTS as f64,
            time.as_secs_f64() * 1e6 / seconds,
            starts.as_secs_f64() * 1e6 / (0.1 * IMPACTS as f64),
            made.as_secs_f64() * 1e6 / IMPACTS as f64
        );
    }
}
