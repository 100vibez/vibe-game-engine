//! The pattern sequencer of the study of issue #930: tracks of steps, each played by one
//! voice whose instrument is an effect, with a tempo and layers that the game changes while
//! the piece plays.

use crate::synth::{Effect, Voice, RATE};

/// What a track does at one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A note of this pitch in Hz starts.
    Note(f32),
    /// What sounds goes on.
    Hold,
    /// The note ends: the voice falls to silence in its release.
    Off,
}

/// The steps of a track from text: a note name with its octave (`C4`, `F#3`, `Bb2`), `x` for a
/// hit at the pitch of the instrument, `.` to hold, `-` to end the note. Bars may be split
/// by `|`, which counts for nothing.
pub fn steps(text: &str, instrument_pitch: f32) -> Vec<Step> {
    text.split_whitespace()
        .filter(|token| *token != "|")
        .map(|token| match token {
            "." => Step::Hold,
            "-" => Step::Off,
            "x" => Step::Note(instrument_pitch),
            name => Step::Note(pitch_of(name).expect("a note name")),
        })
        .collect()
}

/// The pitch of a note name in equal temperament, with A4 at 440 Hz.
fn pitch_of(name: &str) -> Option<f32> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (shift, octave) = match rest.chars().next()? {
        '#' => (1, &rest[1..]),
        'b' => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let octave: i32 = octave.parse().ok()?;
    let midi = 12 * (octave + 1) + base + shift;
    Some(440.0 * ((midi - 69) as f32 / 12.0).exp2())
}

/// One line of the piece: an instrument, its steps, its layer and its volume.
pub struct Track {
    pub instrument: Effect,
    pub steps: Vec<Step>,
    pub layer: usize,
}

/// A piece: tracks of the same number of steps, a tempo, and the step from which it loops.
pub struct Piece {
    pub tempo: f32,
    pub steps_per_beat: u32,
    pub tracks: Vec<Track>,
    pub loop_from: usize,
    pub layers: usize,
}

/// The time in which a layer moves about two thirds of the way to a new gain.
const LAYER_TIME: f32 = 0.02;

/// A piece that plays: one voice for each track.
pub struct Sequencer {
    piece: Piece,
    voices: Vec<Voice>,
    tempo: f32,
    step: usize,
    /// The sample at which the next step starts, exactly, as a fraction.
    next_step_at: f64,
    sample: u64,
    layer_gains: Vec<f32>,
    layer_targets: Vec<f32>,
    /// Each note that started: its track and its sample. For the tests of timing.
    pub onsets: Vec<(usize, u64)>,
    /// The largest change of the level of an envelope between two samples, of any voice.
    pub steepest: f32,
}

impl Sequencer {
    pub fn new(piece: Piece) -> Self {
        let voices = piece
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let mut voice = Voice::new(track.instrument, index as u64);
                voice.note_off();
                voice
            })
            .collect();
        let layers = piece.layers;
        Self {
            tempo: piece.tempo,
            piece,
            voices,
            step: 0,
            next_step_at: 0.0,
            sample: 0,
            layer_gains: vec![1.0; layers],
            layer_targets: vec![1.0; layers],
            onsets: Vec::new(),
            steepest: 0.0,
        }
    }

    /// The new tempo holds from the next step on; the step that plays keeps its length.
    pub fn set_tempo(&mut self, beats_per_minute: f32) {
        self.tempo = beats_per_minute.max(1.0);
    }

    /// A layer moves to its new gain within some tens of milliseconds.
    pub fn set_layer(&mut self, layer: usize, gain: f32) {
        self.layer_targets[layer] = gain;
    }

    /// Sets a layer at once, before the piece starts.
    pub fn start_layer_at(&mut self, layer: usize, gain: f32) {
        self.layer_targets[layer] = gain;
        self.layer_gains[layer] = gain;
    }

    /// The number of samples of one step at the tempo.
    fn step_length(&self) -> f64 {
        f64::from(RATE) * 60.0 / f64::from(self.tempo) / f64::from(self.piece.steps_per_beat)
    }

    /// The next sample of the mix of all tracks.
    pub fn next_sample(&mut self) -> f32 {
        if self.sample as f64 >= self.next_step_at.round() {
            self.start_step();
        }
        self.sample += 1;
        let step = 1.0 / (LAYER_TIME * RATE);
        for (gain, target) in self.layer_gains.iter_mut().zip(&self.layer_targets) {
            *gain += (target - *gain) * step;
        }
        let mut sum = 0.0;
        for (voice, track) in self.voices.iter_mut().zip(&self.piece.tracks) {
            let before = voice.level();
            let Some(sample) = voice.next_sample() else {
                continue;
            };
            self.steepest = self.steepest.max((voice.level() - before).abs());
            sum += sample * self.layer_gains[track.layer];
        }
        sum
    }

    fn start_step(&mut self) {
        let length = self.piece.tracks[0].steps.len();
        if self.step >= length {
            self.step = self.piece.loop_from;
        }
        for (index, (voice, track)) in self.voices.iter_mut().zip(&self.piece.tracks).enumerate() {
            match track.steps[self.step] {
                Step::Note(pitch) => {
                    voice.note_on(pitch);
                    self.onsets.push((index, self.sample));
                }
                Step::Off => voice.note_off(),
                Step::Hold => {}
            }
        }
        self.step += 1;
        self.next_step_at += self.step_length();
    }

    /// Ends every note, so that the piece falls silent.
    pub fn stop(&mut self) {
        for voice in &mut self.voices {
            voice.note_off();
        }
        self.next_step_at = f64::INFINITY;
    }
}
