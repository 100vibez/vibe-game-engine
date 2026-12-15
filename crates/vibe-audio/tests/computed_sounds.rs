//! Sounds computed from a description (REQ-AUDIO-009, ADR-0118): a jump, a pick-up and an
//! explosion, checked, written as WAV files to look at and listen to, and the processor time
//! of a voice.
//!
//! The files and the measure are ignored by default and run by hand:
//!
//! ```text
//! cargo test -p vibe-audio --release --test computed_sounds -- --ignored --nocapture --test-threads 1
//! ```
//!
//! The files go to `target/computed-sounds/` of the workspace.

#[path = "common/mod.rs"]
mod common;

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use vibe_audio::synth::ComputedVoice;
use vibe_audio::{Envelope, SoundDescription, Variation, Vibrato, Wave};

const RATE: u32 = 48_000;

/// The largest amplitude of the sounds: −1 dBFS.
const PEAK: f32 = 0.891;

/// A square wave that rises fast and gets thinner.
fn jump() -> SoundDescription {
    SoundDescription {
        wave: Wave::Square,
        pitch: 220.0,
        slide: 2.5,
        duty_slide: -0.6,
        cutoff: Some(6_000.0),
        envelope: Envelope {
            attack: 0.002,
            decay: 0.04,
            sustain: 0.7,
            hold: 0.12,
            release: 0.08,
        },
        volume: 0.45,
        vary: Variation {
            pitch: 1.5,
            slide: 0.15,
            length: 0.1,
            cutoff: 0.0,
        },
        ..SoundDescription::default()
    }
}

/// Two notes a fourth apart, high and short.
fn pick_up() -> SoundDescription {
    SoundDescription {
        wave: Wave::Square,
        duty: 0.25,
        pitch: 987.8,
        jump: 4.0 / 3.0,
        jump_time: 0.07,
        envelope: Envelope {
            attack: 0.002,
            decay: 0.02,
            sustain: 0.6,
            hold: 0.12,
            release: 0.15,
        },
        volume: 0.4,
        vary: Variation {
            pitch: 1.0,
            ..Variation::default()
        },
        ..SoundDescription::default()
    }
}

/// Noise that falls in pitch, through a filter that closes.
fn explosion() -> SoundDescription {
    SoundDescription {
        wave: Wave::Noise,
        pitch: 2_400.0,
        slide: -1.2,
        cutoff: Some(4_000.0),
        cutoff_slide: -2.0,
        resonance: 0.3,
        envelope: Envelope {
            attack: 0.003,
            decay: 0.15,
            sustain: 0.5,
            hold: 0.25,
            release: 0.5,
        },
        volume: 0.6,
        vary: Variation {
            pitch: 2.0,
            length: 0.2,
            cutoff: 0.3,
            ..Variation::default()
        },
        ..SoundDescription::default()
    }
}

fn effects() -> [(&'static str, SoundDescription); 3] {
    [
        ("jump", jump()),
        ("pickup", pick_up()),
        ("explosion", explosion()),
    ]
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn decibels(amplitude: f32) -> f32 {
    20.0 * amplitude.log10()
}

#[test]
fn req_audio_009_the_effects_stay_below_their_peak_and_end_at_silence() {
    for (name, effect) in effects() {
        for seed in 1..=20 {
            let samples = effect.render(seed, RATE);
            let peak = peak_of(&samples);
            assert!(
                peak < PEAK,
                "{name}, seed {seed}: {:.2} dBFS",
                decibels(peak)
            );
            assert!(peak > 0.1, "{name}, seed {seed}: silent");
            assert_eq!(samples[0], 0.0, "{name}, seed {seed}");
            assert_eq!(samples[samples.len() - 1], 0.0, "{name}, seed {seed}");
        }
    }
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/computed-sounds");
    std::fs::create_dir_all(&dir).expect("the folder of the sounds");
    dir.canonicalize().expect("the folder of the sounds")
}

#[test]
#[ignore = "writes WAV files to look at and listen to; run by hand"]
fn the_jump_the_pick_up_and_the_explosion_are_written_as_wav_files() {
    let gap = vec![0.0; (0.15 * RATE as f32) as usize];
    for (name, effect) in effects() {
        let mut all = Vec::new();
        for seed in 1..=3 {
            all.extend(effect.render(seed, RATE));
            all.extend(&gap);
        }
        let path = out_dir().join(format!("{name}.wav"));
        std::fs::write(&path, common::wav(RATE, &all)).expect("the WAV file");
        println!(
            "{name}: {:.2} s, peak {:.1} dBFS, {}",
            all.len() as f32 / RATE as f32,
            decibels(peak_of(&all)),
            path.display()
        );
    }
}

/// The voices of the measure, and the seconds of sound that each gives.
const VOICES: u64 = 32;
const SECONDS: u32 = 10;

/// A voice that sounds for [`SECONDS`].
fn held(wave: Wave, pitch: f32) -> SoundDescription {
    SoundDescription {
        wave,
        pitch,
        envelope: Envelope {
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            hold: SECONDS as f32,
            release: 0.1,
        },
        ..SoundDescription::default()
    }
}

/// The kinds of voice that are measured, from the cheapest to the dearest.
fn kinds() -> Vec<(&'static str, SoundDescription)> {
    let noise = SoundDescription {
        cutoff: Some(3_000.0),
        cutoff_slide: -0.05,
        ..held(Wave::Noise, 4_000.0)
    };
    let everything = SoundDescription {
        duty_slide: -0.01,
        slide: 0.02,
        repeat: Some(0.5),
        jump: 1.5,
        jump_time: 0.1,
        vibrato: Vibrato {
            depth: 0.3,
            rate: 5.5,
        },
        cutoff: Some(2_500.0),
        cutoff_slide: -0.3,
        resonance: 0.6,
        ..held(Wave::Square, 440.0)
    };
    vec![
        ("triangle", held(Wave::Triangle, 110.0)),
        ("saw", held(Wave::Saw, 330.0)),
        ("square", held(Wave::Square, 220.0)),
        ("noise, filter that slides", noise),
        ("square, everything", everything),
    ]
}

#[test]
#[ignore = "a measure of the processor time, run by hand in a release build"]
fn processor_time_of_computed_voices() {
    let samples = (SECONDS * RATE) as usize;
    for (name, description) in kinds() {
        let mut voices: Vec<ComputedVoice> = (0..VOICES)
            .map(|seed| ComputedVoice::new(&description, seed, RATE))
            .collect();
        let start = Instant::now();
        let mut sum = 0.0;
        for voice in &mut voices {
            sum += voice.by_ref().take(samples).sum::<f32>();
        }
        black_box(sum);
        let time = start.elapsed().as_secs_f64();
        println!(
            "{name}: {:.0} µs per voice and second of sound; {VOICES} voices take {:.1} % of a core",
            time * 1e6 / (VOICES as f64 * f64::from(SECONDS)),
            time / f64::from(SECONDS) * 100.0
        );
    }
}
