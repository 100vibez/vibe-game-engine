//! What computed voices cost on the processor: alone, and through the mixer of the library
//! under `vibe-audio`, as the thread of the sound device would pull them.

use std::hint::black_box;
use std::num::NonZero;
use std::time::{Duration, Instant};

use rodio::{ChannelCount, Player, SampleRate, Source};

use crate::synth::{Effect, Envelope, Voice, Wave, RATE};

/// The voices of each measure, and the seconds of sound that each gives.
const VOICES: usize = 32;
const SECONDS: usize = 10;

/// A voice as a source of the library: one channel at [`RATE`].
pub struct Computed(pub Voice);

impl Iterator for Computed {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.0.next_sample()
    }
}

impl Source for Computed {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(RATE as u32).expect("not zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A source that gives a constant: what the mixer costs without any computing of the voice.
struct Constant;

impl Iterator for Constant {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        Some(0.01)
    }
}

impl Source for Constant {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(RATE as u32).expect("not zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// An instrument that sounds until it is stopped.
fn held(mut effect: Effect) -> Effect {
    effect.envelope = Envelope {
        attack: 0.01,
        decay: 0.1,
        sustain: 0.7,
        hold: f32::INFINITY,
        release: 0.1,
    };
    effect
}

/// The kinds of voice that are measured, from the cheapest to the dearest.
pub fn kinds() -> Vec<(&'static str, Effect)> {
    let square = held(Effect::plain(Wave::Square, 220.0));
    let triangle = held(Effect::plain(Wave::Triangle, 110.0));
    let saw = held(Effect::plain(Wave::Saw, 330.0));
    let mut noise = held(Effect::plain(Wave::Noise, 4000.0));
    noise.cutoff = 3000.0;
    noise.cutoff_slide = -0.05;
    let mut full = held(Effect::plain(Wave::Square, 440.0));
    full.duty_slide = -0.01;
    full.slide = 0.02;
    full.repeat = 0.5;
    full.jump = 1.5;
    full.jump_time = 0.1;
    full.vibrato_depth = 0.3;
    full.vibrato_rate = 5.5;
    full.cutoff = 2500.0;
    full.cutoff_slide = -0.3;
    full.resonance = 0.6;
    vec![
        ("square", square),
        ("triangle", triangle),
        ("saw", saw),
        ("noise, moving filter", noise),
        ("square, all of it", full),
    ]
}

/// The time to compute [`SECONDS`] of each of [`VOICES`] voices of `effect`, one after the
/// other, as plain calls.
pub fn alone(effect: Effect) -> Duration {
    let mut voices: Vec<Voice> = (0..VOICES)
        .map(|seed| Voice::new(effect, seed as u64))
        .collect();
    let samples = SECONDS * RATE as usize;
    let start = Instant::now();
    let mut sum = 0.0;
    for voice in &mut voices {
        for _ in 0..samples {
            sum += voice.next_sample().unwrap_or(0.0);
        }
    }
    black_box(sum);
    start.elapsed()
}

/// The time to pull [`SECONDS`] of a stereo mix of [`VOICES`] sources from the mixer of the
/// library, each in its own player, as the engine adds them. `None` gives sources of a
/// constant, which measure the mixer alone.
pub fn mixed(effect: Option<Effect>) -> Duration {
    let stereo = NonZero::new(2).expect("not zero");
    let rate = NonZero::new(RATE as u32).expect("not zero");
    let (mixer, mut mix) = rodio::mixer::mixer(stereo, rate);
    let mut players = Vec::new();
    for seed in 0..VOICES {
        let (player, queue) = Player::new();
        match effect {
            Some(effect) => player.append(Computed(Voice::new(effect, seed as u64))),
            None => player.append(Constant),
        }
        mixer.add(queue);
        players.push(player);
    }
    let samples = 2 * SECONDS * RATE as usize;
    let start = Instant::now();
    let mut sum = 0.0;
    for _ in 0..samples {
        sum += mix.next().unwrap_or(0.0);
    }
    black_box(sum);
    start.elapsed()
}

/// Microseconds of the processor for one voice and one second of sound.
pub fn per_voice_second(time: Duration) -> f64 {
    time.as_secs_f64() * 1e6 / (VOICES * SECONDS) as f64
}

/// The share of one core that [`VOICES`] voices take while they play.
pub fn share_of_a_core(time: Duration) -> f64 {
    time.as_secs_f64() / SECONDS as f64 * 100.0
}

pub const MEASURED_VOICES: usize = VOICES;
