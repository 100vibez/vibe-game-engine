//! The description of a computed sound: a few numbers from which the engine computes its
//! samples (ADR-0118).

use serde::{Deserialize, Serialize};
use vibe_assets::{read_toml, TomlError};

use super::voice::ComputedVoice;

/// The form of one period of the wave of a [`SoundDescription`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wave {
    /// High for [`duty`](SoundDescription::duty) of the period and low for the rest: bright
    /// and hollow. The default.
    #[default]
    Square,
    /// Soft, with few overtones: basses and flutes.
    Triangle,
    /// Bright, with every overtone: brass and buzzes.
    Saw,
    /// A pure tone.
    Sine,
    /// A new random value at each period of the pitch, held until the next: noise whose
    /// colour follows the pitch, a hiss when high and a rumble when low.
    Noise,
}

/// How the loudness of a computed sound rises and falls, in seconds and a level.
///
/// The sound rises from silence to full in `attack`, falls to `sustain` in `decay`, stays
/// there for `hold` and falls to silence in `release`. Attack, decay and release take at
/// least 1 ms each, so that a sound never starts, stops or changes with a click.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Envelope {
    /// Seconds from silence to full loudness. Default 0.005.
    pub attack: f32,
    /// Seconds from full loudness to `sustain`. Default 0.05.
    pub decay: f32,
    /// The level after the decay, from 0 to 1. Default 0.6.
    pub sustain: f32,
    /// Seconds at `sustain`. Default 0.1.
    pub hold: f32,
    /// Seconds from `sustain` to silence. Default 0.05.
    pub release: f32,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            attack: 0.005,
            decay: 0.05,
            sustain: 0.6,
            hold: 0.1,
            release: 0.05,
        }
    }
}

/// A periodic bend of the pitch. A depth of 0, the default, is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vibrato {
    /// How far the pitch moves up and down, in semitones.
    pub depth: f32,
    /// How often it moves, in Hz.
    pub rate: f32,
}

/// How much each play of a sound may differ from its description, at most, up and down.
/// Each play draws its changes from its seed. All 0, the default, is no variation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Variation {
    /// Of the pitch, in semitones.
    pub pitch: f32,
    /// Of the slide, as a share of it: 0.1 is up to 10 % more or less.
    pub slide: f32,
    /// Of the hold of the envelope, as a share of it.
    pub length: f32,
    /// Of the cutoff of the filter, in octaves.
    pub cutoff: f32,
}

/// A sound that the engine computes from a few numbers, a little different at each play: a
/// wave at a pitch that can slide, jump and wave, through an envelope and a low-pass filter
/// (ADR-0118).
///
/// It is the content of a `.vsound` file, TOML ([`parse`](Self::parse)), which an
/// [`AudioSource`](crate::AudioSource) names and plays as it plays a file. Every field has a
/// default, so a description in a file names only what it changes.
/// [`render`](Self::render) gives its samples for a seed, without a sound device; the same
/// description and seed give the same samples on every machine.
///
/// ```
/// use vibe_audio::{Envelope, SoundDescription, Variation, Wave};
///
/// // A jump: a square wave that rises fast and gets thinner, a little different each time.
/// let jump = SoundDescription {
///     wave: Wave::Square,
///     pitch: 220.0,
///     slide: 2.5,
///     duty_slide: -0.6,
///     cutoff: Some(6000.0),
///     envelope: Envelope { attack: 0.002, decay: 0.04, sustain: 0.7, hold: 0.12, release: 0.08 },
///     vary: Variation { pitch: 1.5, slide: 0.15, length: 0.1, cutoff: 0.0 },
///     volume: 0.45,
///     ..SoundDescription::default()
/// };
/// let samples = jump.render(1, 48_000);
/// assert_eq!(samples, jump.render(1, 48_000));
/// assert_ne!(samples, jump.render(2, 48_000));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundDescription {
    /// The form of the wave. Default `Square`.
    pub wave: Wave,
    /// The share of the period that a square wave is high, from 0.05 to 0.95: 0.5, the
    /// default, is hollow, 0.125 thin. The other waves ignore it.
    pub duty: f32,
    /// The change of `duty` per second.
    pub duty_slide: f32,
    /// The pitch at the start, in Hz. Default 440. For noise, how often its value changes.
    pub pitch: f32,
    /// The slide of the pitch, in octaves per second: 1 doubles the pitch each second, -2
    /// falls by two octaves.
    pub slide: f32,
    /// A factor on the pitch from `jump_time` on: 1.5 is a fifth up, 2 an octave. Default 1,
    /// no jump.
    pub jump: f32,
    /// Seconds from the start, or from a repeat, to the jump.
    pub jump_time: f32,
    /// A periodic bend of the pitch.
    pub vibrato: Vibrato,
    /// How the loudness rises and falls, and so how long the sound is.
    pub envelope: Envelope,
    /// The cutoff of the low-pass filter in Hz. `None`, the default, is no filter.
    pub cutoff: Option<f32>,
    /// The slide of the cutoff, in octaves per second.
    pub cutoff_slide: f32,
    /// How much the filter rings at its cutoff, from 0, the default, to 0.95. At 0.9 a tone
    /// at the cutoff comes out 5 times louder.
    pub resonance: f32,
    /// Every `repeat` seconds the pitch, its slide, the jump and the duty start again: an
    /// effect that trills or climbs in steps. `None`, the default, is never.
    pub repeat: Option<f32>,
    /// The factor on the amplitude, whose largest value is 1. Default 0.5.
    pub volume: f32,
    /// How much each play differs.
    pub vary: Variation,
}

impl Default for SoundDescription {
    fn default() -> Self {
        Self {
            wave: Wave::Square,
            duty: 0.5,
            duty_slide: 0.0,
            pitch: 440.0,
            slide: 0.0,
            jump: 1.0,
            jump_time: 0.0,
            vibrato: Vibrato::default(),
            envelope: Envelope::default(),
            cutoff: None,
            cutoff_slide: 0.0,
            resonance: 0.0,
            repeat: None,
            volume: 0.5,
            vary: Variation::default(),
        }
    }
}

impl SoundDescription {
    /// The description that `text`, the content of a `.vsound` file, gives. A field that is
    /// left out takes its default; a value out of its range is kept within it when the sound
    /// is computed.
    ///
    /// ```
    /// use vibe_audio::{SoundDescription, Wave};
    ///
    /// let text = "wave = 'triangle'\npitch = 110.0\n\n[envelope]\nhold = 0.3\n";
    /// let bass = SoundDescription::parse(text).expect("a description");
    /// assert_eq!(bass.wave, Wave::Triangle);
    /// assert_eq!(bass.envelope.hold, 0.3);
    /// assert_eq!(bass.volume, SoundDescription::default().volume);
    /// ```
    ///
    /// # Errors
    ///
    /// A [`TomlError`] with the line, when the text is not TOML, names a field that a
    /// description does not have, or gives a value of the wrong kind.
    pub fn parse(text: &str) -> Result<Self, TomlError> {
        read_toml(text)
    }

    /// The samples of one play: mono, `rate` samples per second, from silence at the start
    /// to silence at the end of the release. `seed` draws the variation and the noise: the
    /// same description, seed and rate give the same samples on every machine.
    ///
    /// A value that is not a finite number is taken as its default, and each value is kept
    /// within its range. A rate of 0 is taken as 1.
    #[must_use]
    pub fn render(&self, seed: u64, rate: u32) -> Vec<f32> {
        ComputedVoice::new(self, seed, rate).collect()
    }
}
