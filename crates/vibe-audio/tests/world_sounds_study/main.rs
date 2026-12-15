//! The study of issue #973: sounds of the world made by models (impacts, rain). Its
//! decision record is ADR-0123; the sounds themselves are made by the Python prototype in
//! `tools/sound-study/`.
//!
//! These are measures, not tests of the engine: every test here is ignored and is run by
//! hand. The models are ported here only to measure what they cost on the processor, so
//! they are no public API of the crate. A release build gives the numbers of the record:
//!
//! ```text
//! cargo test -p vibe-audio --release --test world_sounds_study -- --ignored --nocapture --test-threads 1
//! ```

mod modal;
mod rain;
mod random;

use std::hint::black_box;
use std::time::{Duration, Instant};

use modal::{Impact, MATERIALS, RATE};
use rain::Rain;

/// Impacts measured for each material, and the speed of each, in metres a second.
const IMPACTS: u64 = 64;
const SPEED: f32 = 2.0;

/// Seconds of rain for each measure.
const RAIN_SECONDS: usize = 10;

/// The median of three runs of a measure, by its first value: the machine is shared.
fn median_of_three<T>(mut measure: impl FnMut() -> (Duration, T)) -> (Duration, T) {
    let mut runs: Vec<(Duration, T)> = (0..3).map(|_| measure()).collect();
    runs.sort_by_key(|run| run.0);
    runs.swap_remove(1)
}

/// Microseconds of the processor for each second of sound.
fn per_second(time: Duration, seconds: f64) -> f64 {
    time.as_secs_f64() * 1e6 / seconds
}

/// The time to compute the first 0.1 s of `IMPACTS` impacts of one material, while all their
/// modes sound: the dearest part of an impact.
fn measure_starts(index: usize) -> Duration {
    let material = &MATERIALS[index];
    let mut impacts: Vec<Impact> = (0..IMPACTS)
        .map(|seed| Impact::new(material, SPEED, seed))
        .collect();
    let start = Instant::now();
    let mut sum = 0.0;
    for impact in &mut impacts {
        for _ in 0..(0.1 * RATE) as usize {
            sum += impact.next_sample().unwrap_or(0.0);
        }
    }
    black_box(sum);
    start.elapsed()
}

/// Runs `IMPACTS` impacts of one material to their ends: the time to make them, the time
/// to compute their samples, the seconds of sound, and the modes of the first.
fn measure_impacts(index: usize) -> (Duration, Duration, f64, usize) {
    let material = &MATERIALS[index];
    let start = Instant::now();
    let mut impacts: Vec<Impact> = (0..IMPACTS)
        .map(|seed| Impact::new(material, SPEED, seed))
        .collect();
    let made = start.elapsed();
    let modes = impacts[0].modes;
    let samples: usize = impacts.iter().map(Impact::length).sum();
    let start = Instant::now();
    let mut sum = 0.0;
    for impact in &mut impacts {
        while let Some(sample) = impact.next_sample() {
            sum += sample;
        }
    }
    black_box(sum);
    (
        made,
        start.elapsed(),
        samples as f64 / f64::from(RATE),
        modes,
    )
}

#[test]
#[ignore = "a measure of the study of issue #973, run by hand"]
fn cpu_time_of_an_impact() {
    for (index, material) in MATERIALS.iter().enumerate() {
        let (computed, (made, seconds, modes)) = median_of_three(|| {
            let (made, computed, seconds, modes) = measure_impacts(index);
            (computed, (made, seconds, modes))
        });
        let cost = per_second(computed, seconds);
        let (starts, ()) = median_of_three(|| (measure_starts(index), ()));
        let start_cost = per_second(starts, 0.1 * IMPACTS as f64);
        println!(
            "{}: {modes} modes at {SPEED} m/s, {:.2} s long; {:.0} µs per second of sound \
             ({:.2} % of a core for one voice, {:.0} voices in a core); in its first 0.1 s \
             {:.0} µs per second; made in {:.1} µs",
            material.name,
            seconds / IMPACTS as f64,
            cost,
            cost / 1e4,
            1e6 / cost,
            start_cost,
            made.as_secs_f64() * 1e6 / IMPACTS as f64
        );
    }
}

#[test]
#[ignore = "a measure of the study of issue #973, run by hand"]
fn cpu_time_of_rain() {
    for drops in [70.0, 300.0, 1000.0, 2200.0, 5000.0, 10_000.0] {
        let (time, most_at_once) = median_of_three(|| {
            let mut rain = Rain::new(drops, 0.05, 7);
            let start = Instant::now();
            let mut sum = 0.0;
            for _ in 0..RAIN_SECONDS * RATE as usize {
                sum += rain.next_sample();
            }
            black_box(sum);
            (start.elapsed(), rain.most_at_once)
        });
        let cost = per_second(time, RAIN_SECONDS as f64);
        println!(
            "Rain of {drops} drops a second: {:.0} µs per second of sound ({:.2} % of a core), \
             at most {} drops at once",
            cost,
            cost / 1e4,
            most_at_once
        );
    }
}

#[test]
#[ignore = "a measure of the study of issue #973, run by hand"]
fn one_seed_gives_one_sound_and_it_ends() {
    for material in &MATERIALS {
        let render = |seed| {
            let mut impact = Impact::new(material, SPEED, seed);
            std::iter::from_fn(|| impact.next_sample()).collect::<Vec<f32>>()
        };
        let (one, again, other) = (render(3), render(3), render(4));
        assert_eq!(one, again, "{}", material.name);
        assert_ne!(one, other, "{}", material.name);
        let peak = one.iter().fold(0.0_f32, |top, v| top.max(v.abs()));
        let last = one.last().copied().unwrap_or(0.0).abs();
        assert!(peak.is_finite() && peak > 0.0, "{}", material.name);
        assert!(
            last < peak * 1e-4,
            "{} does not die away: {last} of {peak}",
            material.name
        );
    }
    let rain = |seed| {
        let mut rain = Rain::new(500.0, 0.05, seed);
        (0..RATE as usize)
            .map(|_| rain.next_sample())
            .collect::<Vec<f32>>()
    };
    assert_eq!(rain(1), rain(1));
    assert_ne!(rain(1), rain(2));
}
