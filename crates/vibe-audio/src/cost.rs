//! The time that the thread of the sound device takes for one voice, through the whole path
//! of a sound: the voice with its gains, the player of the library, and the mixer. The default
//! of [`AudioSettings::max_voices`] is chosen from it (REQ-AUDIO-012). A step is computed
//! whole on the game thread when its voice starts, so the device thread only mixes its samples;
//! the time to compute one step is printed apart (REQ-AUDIO-024, ADR-0162).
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
use crate::synth::{ImpactVoice, Step};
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

/// A step at a walk of 1.4 m/s, computed before the measure, again at its end as the device
/// thread plays it: its samples alone.
struct Steps(Vec<f32>);

impl ComputedSource for Steps {
    type Samples = std::vec::IntoIter<f32>;

    fn samples(&self, _: u64, _: u32) -> Self::Samples {
        self.0.clone().into_iter()
    }
}

/// The samples of a step at a walk of 1.4 m/s on a shipped surface.
fn step(text: &str, seed: u64) -> Vec<f32> {
    let surface = SurfaceSounds::parse(text).expect("a shipped surface");
    let steps = surface.steps.expect("steps");
    let step = Step {
        force: 1.0,
        gap: 0.1,
        seed,
    };
    steps.render(step, RATE)
}

/// The shipped surfaces with steps.
const STEPS: [(&str, &str); 4] = [
    (
        "gravel",
        include_str!("../../../assets/surfaces/gravel.vsurface"),
    ),
    (
        "snow",
        include_str!("../../../assets/surfaces/snow.vsurface"),
    ),
    (
        "grass",
        include_str!("../../../assets/surfaces/grass.vsurface"),
    ),
    (
        "wood",
        include_str!("../../../assets/surfaces/wood.vsurface"),
    ),
];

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
        made: None,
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
        "impact water" => hits(include_str!("../../../assets/surfaces/water.vsurface")),
        _ => {
            let name = kind.strip_prefix("steps ").expect("a kind");
            let (_, text) = STEPS
                .iter()
                .find(|(surface, _)| *surface == name)
                .expect("steps");
            let steps = Steps(step(text, seed));
            Play::File(Box::new(Computed::new(steps, seed, rate, true)))
        }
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
        "impact water",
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
        "steps gravel",
        "steps snow",
        "steps grass",
        "steps wood",
        "drip 10",
        "stream 1",
        "pour 1 1",
        "fire 1",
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

#[test]
#[ignore = "a measure, run by hand in release"]
fn processor_time_of_computing_a_step_on_the_game_thread() {
    for (name, text) in STEPS {
        let times = (0..RUNS).map(|run| {
            let start = Instant::now();
            for seed in 0..VOICES {
                black_box(step(text, (run * VOICES + seed) as u64));
            }
            start.elapsed().as_secs_f64() / VOICES as f64
        });
        let length = step(text, 0).len() as f64 / f64::from(RATE);
        let time = median(times.collect());
        println!(
            "steps {name}: {:.2} ms to compute a step of {length:.2} s",
            time * 1e3
        );
    }
}

fn weather(name: &str) -> Option<(crate::weather::Kind, [f32; 2])> {
    let mut parts = name.split_whitespace();
    let kind = match parts.next()? {
        "rain" => crate::weather::Kind::Rain,
        "wind" => crate::weather::Kind::Wind,
        "drip" => crate::weather::Kind::Drip,
        "stream" => crate::weather::Kind::Stream,
        "pour" => crate::weather::Kind::Pour,
        "fire" => crate::weather::Kind::Fire,
        _ => return None,
    };
    let number = parts.next()?.parse().expect("rate or speed");
    let gusts = parts.next().unwrap_or("0").parse().expect("gustiness");
    Some((kind, [number, gusts]))
}
