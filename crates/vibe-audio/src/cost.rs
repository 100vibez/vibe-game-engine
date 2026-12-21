//! The time that the thread of the sound device takes for one voice, through the whole path
//! of a sound: the voice with its gains, the player of the library, and the mixer. The default
//! of [`AudioSettings::max_voices`] is chosen from it (REQ-AUDIO-012).
//!
//! Ignored by default; run by hand on a quiet machine, in release:
//!
//! ```text
//! cargo test -p vibe-audio --release --lib cost -- --ignored --nocapture --test-threads 1
//! ```

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use vibe_core::ecs::World;

use crate::computed::{Computed, ComputedSource};
use crate::output::{AudioOutput, AudioOutputKind, AudioSettings, DEFAULT_DEVICE_BUFFER};
use crate::sound::Sound;
use crate::sounds::Play;
use crate::synth::ImpactVoice;
use crate::voice::Samples;
use crate::{AudioSource, Hit, ImpactDescription, SoundDescription, SurfaceSounds};

const RATE: u32 = 48_000;
/// The voices of each measure, and the seconds of sound that they give.
const VOICES: usize = 32;
const SECONDS: f32 = 2.0;
const RUNS: usize = 5;

/// A hit on a surface at 2 m/s, again with a new seed at its end, as a computed source.
struct Hits(ImpactDescription);

impl ComputedSource for Hits {
    type Samples = ImpactVoice;

    fn samples(&self, seed: u64, rate: u32) -> ImpactVoice {
        let hit = Hit {
            speed: 2.0,
            size: self.0.size,
            seed,
        };
        ImpactVoice::new(&self.0, hit, rate)
    }
}

fn surface(text: &str) -> ImpactDescription {
    let surface = SurfaceSounds::parse(text).expect("a shipped surface");
    surface.impact.expect("an impact")
}

fn description(text: &str) -> SoundDescription {
    SoundDescription::parse(text).expect("a shipped sound")
}

/// A WAV file decoded: one second of a sine, mono, at the rate of the output.
fn wav() -> Arc<Sound> {
    let samples = (0..RATE).map(|i| (i as f32 * 0.0576).sin() * 0.5).collect();
    Arc::new(Sound {
        samples,
        channels: std::num::NonZero::new(1).expect("one"),
        rate: std::num::NonZero::new(RATE).expect("a rate"),
    })
}

/// What one voice of a kind plays, looped, for the seed `seed`.
fn play(kind: &str, seed: u64) -> Play {
    let rate = std::num::NonZero::new(RATE).expect("a rate");
    let computed =
        |source: SoundDescription| Play::File(Box::new(Computed::new(source, seed, rate, true)));
    let hits = |text| {
        Play::File(Box::new(Computed::new(
            Hits(surface(text)),
            seed,
            rate,
            true,
        )))
    };
    match kind {
        "wav" => Play::File(Box::new(Samples::new(wav(), true))),
        "vsound jump" => computed(description(include_str!(
            "../../../assets/sounds/jump.vsound"
        ))),
        "vsound pickup" => computed(description(include_str!(
            "../../../assets/sounds/pickup.vsound"
        ))),
        "impact wood" => hits(include_str!("../../../assets/surfaces/wood.vsurface")),
        "impact metal" => hits(include_str!("../../../assets/surfaces/metal.vsurface")),
        _ => panic!("no kind {kind}"),
    }
}

/// The seconds of the processor that the output takes to mix `seconds` of `voices` voices
/// of `kind`, each placed in the world at its own side.
fn mix(kind: &str, voices: usize) -> f64 {
    let mut output = AudioOutput::default();
    output.open(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        max_voices: voices,
        ..AudioSettings::default()
    });
    let mut world = World::new();
    let source = AudioSource::new("measure");
    for seed in 0..voices {
        if let Some((kind, values)) = weather(kind) {
            output.measure_weather((world.spawn(()), kind), values);
            continue;
        }
        let pan = seed as f32 / voices as f32;
        output.start(
            world.spawn(()),
            &source,
            (play(kind, seed as u64), false),
            (pan, 1.0 - pan),
        );
    }
    let frames = (SECONDS * RATE as f32) as usize;
    let buffer = DEFAULT_DEVICE_BUFFER as usize;
    let start = Instant::now();
    for _ in 0..frames / buffer {
        black_box(output.render(buffer));
    }
    start.elapsed().as_secs_f64()
}

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[test]
#[ignore = "a measure, run by hand in release"]
fn processor_time_of_a_voice_on_the_device_thread() {
    let empty = median((0..RUNS).map(|_| mix("wav", 0)).collect());
    let period = f64::from(DEFAULT_DEVICE_BUFFER) / f64::from(RATE);
    println!(
        "The mixer alone: {:.0} µs a second",
        empty * 1e6 / f64::from(SECONDS)
    );
    for kind in [
        "wav",
        "vsound jump",
        "vsound pickup",
        "impact wood",
        "impact metal",
        "rain 70",
        "rain 300",
        "rain 1000",
        "rain 2200",
        "rain 5000",
        "rain 10000",
        "wind 5 0",
        "wind 5 1",
        "wind 20 0",
        "wind 20 1",
    ] {
        let time = median((0..RUNS).map(|_| mix(kind, VOICES)).collect()) - empty;
        let per_second = time / f64::from(SECONDS);
        let voice = per_second * 1e6 / VOICES as f64;
        println!(
            "{kind}: {voice:.0} µs per voice and second of sound; {VOICES} voices take {:.1} % \
             of a core, {:.2} ms of each buffer of {:.1} ms",
            per_second * 100.0,
            per_second * period * 1e3,
            period * 1e3
        );
    }
}

fn weather(name: &str) -> Option<(crate::weather::Kind, [f32; 2])> {
    let mut parts = name.split_whitespace();
    let kind = match parts.next()? {
        "rain" => crate::weather::Kind::Rain,
        "wind" => crate::weather::Kind::Wind,
        _ => return None,
    };
    let number = parts.next()?.parse().expect("rate or speed");
    let gusts = parts.next().unwrap_or("0").parse().expect("gustiness");
    Some((kind, [number, gusts]))
}
