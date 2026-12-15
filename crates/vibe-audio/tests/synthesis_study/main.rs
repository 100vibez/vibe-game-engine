//! The study of issue #930: sounds and music that the engine computes from a description,
//! beside sounds read from files. Its decision record is ADR-0118.
//!
//! These are measures, not tests of the engine: every test here is ignored and is run by
//! hand. The voice and the sequencer are a prototype in the tests, so they are no public
//! API of the crate. A release build gives the numbers of the record:
//!
//! ```text
//! cargo test -p vibe-audio --release --test synthesis_study -- --ignored --nocapture --test-threads 1
//! ```
//!
//! The rendered sounds go to `target/synthesis-study/` of the workspace.

#[path = "../common/mod.rs"]
mod common;
mod cpu;
mod latency;
mod sequencer;
mod sounds;
mod synth;

use std::path::PathBuf;

use rodio::cpal::BufferSize;
use sequencer::Sequencer;
use synth::{Voice, RATE, SHORTEST_RAMP};

/// The largest amplitude that a rendered sound may have: −1 dBFS.
const PEAK: f32 = 0.891;

/// The largest change of an envelope between two samples: from 0 to full in the shortest
/// ramp.
fn steepest_allowed() -> f32 {
    1.0 / (SHORTEST_RAMP * RATE) + 1e-4
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/synthesis-study");
    std::fs::create_dir_all(&dir).expect("the folder of the study");
    dir.canonicalize().expect("the folder of the study")
}

fn decibels(amplitude: f32) -> f32 {
    20.0 * amplitude.log10()
}

fn peak_of(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| sample.abs().max(peak))
}

/// The samples of a voice to its end, and the steepest change of its envelope.
fn render_voice(mut voice: Voice) -> (Vec<f32>, f32) {
    let mut samples = Vec::new();
    let mut steepest: f32 = 0.0;
    let mut before = voice.level();
    while let Some(sample) = voice.next_sample() {
        samples.push(sample);
        steepest = steepest.max((voice.level() - before).abs());
        before = voice.level();
    }
    (samples, steepest)
}

/// Checks a rendered sound: under −1 dBFS, silent at both ends, and without a step of its
/// envelope that would click. Writes it as a WAV file and says what it is.
fn check_and_write(name: &str, samples: &[f32], steepest: f32) {
    let peak = peak_of(samples);
    let path = out_dir().join(format!("{name}.wav"));
    std::fs::write(&path, common::wav(RATE as u32, samples)).expect("the WAV file");
    println!(
        "{name}: {:.2} s, peak {:.1} dBFS, steepest step of an envelope {:.4}, {}",
        samples.len() as f32 / RATE,
        decibels(peak),
        steepest,
        path.display()
    );
    assert!(peak < PEAK, "{name} peaks at {:.2} dBFS", decibels(peak));
    let (first, last) = (samples[0], samples[samples.len() - 1]);
    assert!(
        first.abs() < 0.01 && last.abs() < 0.01,
        "{name} starts or ends with a jump"
    );
    assert!(
        steepest <= steepest_allowed(),
        "{name} has a click: {steepest}"
    );
}

#[test]
#[ignore = "a measure of the study of issue #930, run by hand"]
fn effects_and_a_pattern_are_written_as_wav_files() {
    let gap = vec![0.0; (0.15 * RATE) as usize];
    for (name, effect, vary) in sounds::effects() {
        let mut all = Vec::new();
        let mut steepest: f32 = 0.0;
        for seed in 1..=3 {
            let (samples, steep) = render_voice(Voice::new(effect.varied(&vary, seed), seed));
            all.extend(samples);
            all.extend(&gap);
            steepest = steepest.max(steep);
        }
        check_and_write(name, &all, steepest);
    }
    let mut music = Sequencer::new(sounds::four_bars());
    music.start_layer_at(1, 0.0);
    let bar = sounds::bar_length();
    let mut samples = Vec::new();
    for bar_index in 0..4 {
        if bar_index == 1 {
            music.set_layer(1, 1.0);
        }
        samples.extend((0..bar).map(|_| music.next_sample()));
    }
    music.stop();
    samples.extend((0..(0.3 * RATE) as usize).map(|_| music.next_sample()));
    check_and_write("pattern", &samples, music.steepest);
}

#[test]
#[ignore = "a measure of the study of issue #930, run by hand"]
fn one_seed_gives_one_sound() {
    for (name, effect, vary) in sounds::effects() {
        let one = render_voice(Voice::new(effect.varied(&vary, 5), 5)).0;
        let again = render_voice(Voice::new(effect.varied(&vary, 5), 5)).0;
        let other = render_voice(Voice::new(effect.varied(&vary, 6), 6)).0;
        assert_eq!(one, again, "{name}");
        assert_ne!(one, other, "{name}");
    }
}

#[test]
#[ignore = "a measure of the study of issue #930, run by hand"]
fn notes_start_on_their_samples_through_a_change_of_tempo_and_a_loop() {
    let mut music = Sequencer::new(sounds::clicks(8, 4));
    let mut wanted = Vec::new();
    let mut at = 0.0_f64;
    for step in 0..12 {
        wanted.push((0, at.round() as u64));
        let tempo = if step < 5 { 120.0 } else { 137.0 };
        at += f64::from(RATE) * 60.0 / tempo / 4.0;
    }
    let mut sample = 0;
    while music.onsets.len() < 12 {
        // The game changes the tempo while the fifth step plays, in the middle of a buffer.
        if music.onsets.len() == 5 && sample % 512 == 100 {
            music.set_tempo(137.0);
        }
        music.next_sample();
        sample += 1;
    }
    assert_eq!(music.onsets, wanted);
}

#[test]
#[ignore = "a measure of the study of issue #930, run by hand"]
fn cpu_time_of_computed_voices() {
    let voices = cpu::MEASURED_VOICES;
    let base = cpu::mixed(None);
    println!(
        "The mixer alone, {voices} constant sources: {:.2} µs per voice and second, {:.2} % of a core",
        cpu::per_voice_second(base),
        cpu::share_of_a_core(base)
    );
    for (name, effect) in cpu::kinds() {
        let alone = cpu::alone(effect);
        let mixed = cpu::mixed(Some(effect));
        println!(
            "{name}: alone {:.2} µs per voice and second ({:.2} % of a core for {voices}); \
             through the mixer {:.2} µs ({:.2} %)",
            cpu::per_voice_second(alone),
            cpu::share_of_a_core(alone),
            cpu::per_voice_second(mixed),
            cpu::share_of_a_core(mixed)
        );
    }
}

#[test]
#[ignore = "a measure of the study of issue #930 that needs a sound device; it plays silence"]
fn latency_from_a_request_to_the_first_sample() {
    for buffer in [None, Some(BufferSize::Fixed(512))] {
        let Some(measured) = latency::measure(buffer, 40) else {
            println!("No sound device: the latency is not measured");
            return;
        };
        let pull = &measured.to_pull;
        let device = &measured.to_device;
        println!(
            "Buffer {} at {} Hz, {} frames a call: to the first pull, ms: min {:.1}, median {:.1}, 90 % {:.1}, max {:.1} \
             ({} requests); from the call to the device, ms: median {:.1}, max {:.1} ({} calls)",
            measured.buffer,
            measured.rate,
            measured.frames,
            latency::quantile(pull, 0.0),
            latency::quantile(pull, 0.5),
            latency::quantile(pull, 0.9),
            latency::quantile(pull, 1.0),
            pull.len(),
            latency::quantile(device, 0.5),
            latency::quantile(device, 1.0),
            device.len()
        );
    }
}
