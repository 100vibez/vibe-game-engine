//! The sounds of the study, as a game would describe them: three effects with their
//! variation, and four bars of music.

use crate::sequencer::{steps, Piece, Track};
use crate::synth::{Effect, Envelope, Vary, Wave, RATE};

/// The tempo of the four bars, and their steps.
const TEMPO: f32 = 128.0;
const STEPS_PER_BEAT: u32 = 4;

/// A jump, a pick-up and an explosion, each with how much it varies.
pub fn effects() -> Vec<(&'static str, Effect, Vary)> {
    vec![
        (
            "jump",
            jump(),
            Vary {
                pitch: 1.5,
                slide: 0.15,
                length: 0.1,
                cutoff: 0.0,
            },
        ),
        (
            "pickup",
            pickup(),
            Vary {
                pitch: 1.0,
                ..Vary::default()
            },
        ),
        (
            "explosion",
            explosion(),
            Vary {
                pitch: 2.0,
                length: 0.2,
                cutoff: 0.3,
                ..Vary::default()
            },
        ),
    ]
}

/// A square wave that rises fast and gets thinner.
fn jump() -> Effect {
    let mut effect = Effect::plain(Wave::Square, 220.0);
    effect.slide = 2.5;
    effect.duty_slide = -0.6;
    effect.cutoff = 6000.0;
    effect.envelope = Envelope {
        attack: 0.002,
        decay: 0.04,
        sustain: 0.7,
        hold: 0.12,
        release: 0.08,
    };
    effect.volume = 0.45;
    effect
}

/// Two notes a fourth apart, high and short.
fn pickup() -> Effect {
    let mut effect = Effect::plain(Wave::Square, 987.8);
    effect.duty = 0.25;
    effect.jump = 4.0 / 3.0;
    effect.jump_time = 0.07;
    effect.envelope = Envelope {
        attack: 0.002,
        decay: 0.02,
        sustain: 0.6,
        hold: 0.12,
        release: 0.15,
    };
    effect.volume = 0.4;
    effect
}

/// Noise that falls in pitch, through a filter that closes.
fn explosion() -> Effect {
    let mut effect = Effect::plain(Wave::Noise, 2400.0);
    effect.slide = -1.2;
    effect.cutoff = 4000.0;
    effect.cutoff_slide = -2.0;
    effect.resonance = 0.3;
    effect.envelope = Envelope {
        attack: 0.003,
        decay: 0.15,
        sustain: 0.5,
        hold: 0.25,
        release: 0.5,
    };
    effect.volume = 0.6;
    effect
}

/// An instrument that holds its note until the next step that ends it.
fn instrument(wave: Wave, volume: f32, release: f32) -> Effect {
    let mut effect = Effect::plain(wave, 440.0);
    effect.envelope = Envelope {
        attack: 0.004,
        decay: 0.08,
        sustain: 0.7,
        hold: f32::INFINITY,
        release,
    };
    effect.volume = volume;
    effect
}

/// A hit that ends by itself.
fn drum(wave: Wave, pitch: f32, slide: f32, length: f32, volume: f32) -> Effect {
    let mut effect = Effect::plain(wave, pitch);
    effect.slide = slide;
    effect.envelope = Envelope {
        attack: 0.001,
        decay: length,
        sustain: 0.0,
        hold: 0.0,
        release: 0.005,
    };
    effect.volume = volume;
    effect
}

/// The samples of one bar.
pub fn bar_length() -> usize {
    (RATE * 60.0 / TEMPO * 4.0).round() as usize
}

/// Four bars in A minor: a lead and a bass in layer 0, and drums in layer 1.
pub fn four_bars() -> Piece {
    let mut lead = instrument(Wave::Square, 0.12, 0.06);
    lead.duty = 0.25;
    lead.vibrato_depth = 0.12;
    lead.vibrato_rate = 5.5;
    lead.cutoff = 5000.0;
    let bass = instrument(Wave::Triangle, 0.24, 0.03);
    let kick = drum(Wave::Sine, 160.0, -6.0, 0.12, 0.4);
    let mut snare = drum(Wave::Noise, 7000.0, -1.0, 0.1, 0.16);
    snare.cutoff = 5000.0;
    let hat = drum(Wave::Noise, 20_000.0, 0.0, 0.03, 0.06);
    let track = |instrument: Effect, text: &str, layer| Track {
        instrument,
        steps: steps(text, instrument.pitch),
        layer,
    };
    Piece {
        tempo: TEMPO,
        steps_per_beat: STEPS_PER_BEAT,
        tracks: vec![
            track(lead, LEAD, 0),
            track(bass, BASS, 0),
            track(kick, &KICK.repeat(4), 1),
            track(snare, &SNARE.repeat(4), 1),
            track(hat, &HAT.repeat(4), 1),
        ],
        loop_from: 0,
        layers: 2,
    }
}

const LEAD: &str = "E5 . . . C5 . A4 . B4 . C5 . E5 . . - \
                    F5 . . . E5 . C5 . A4 . . . C5 . . - \
                    G5 . . . E5 . C5 . E5 . G5 . C6 . . - \
                    B5 . . . A5 . G5 . D5 . . . . . . -";
const BASS: &str = "A2 - A3 - A2 - A3 - A2 - A3 - A2 - A3 - \
                    F2 - F3 - F2 - F3 - F2 - F3 - F2 - F3 - \
                    C3 - C4 - C3 - C4 - C3 - C4 - C3 - C4 - \
                    G2 - G3 - G2 - G3 - G2 - G3 - G2 - G3 -";
const KICK: &str = "x . . . . . . . x . . x . . . . ";
const SNARE: &str = ". . . . x . . . . . . . x . . . ";
const HAT: &str = ". . x . . . x . . . x . . . x x ";

/// One track of `length` clicks, one at each step, that loops from `loop_from`, at 120 beats
/// a minute and four steps a beat.
pub fn clicks(length: usize, loop_from: usize) -> Piece {
    let click = drum(Wave::Square, 1000.0, 0.0, 0.01, 0.3);
    Piece {
        tempo: 120.0,
        steps_per_beat: 4,
        tracks: vec![Track {
            instrument: click,
            steps: steps(&"x ".repeat(length), click.pitch),
            layer: 0,
        }],
        loop_from,
        layers: 1,
    }
}
