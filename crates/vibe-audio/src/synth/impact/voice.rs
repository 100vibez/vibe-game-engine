//! One impact while it sounds: the modes of a hit, made when the hit is reported, and their
//! samples one after the other.

use super::description::{Hit, ImpactClick, ImpactDescription};
use super::modes::modes;
use crate::synth::envelope::finite;
use crate::synth::filter::{Filter, FilterMode};
use crate::synth::math::{exp, exp2, pow, sin_turns};
use crate::synth::noise::{Noise, NoiseColour};
use crate::synth::random::Random;
use crate::synth::resonators::{Mode, Resonators};

/// The speed in m/s at which `contact` and the levels of a description hold.
const REFERENCE_SPEED: f32 = 2.0;

/// The fastest hit: a faster one sounds as this one.
pub(crate) const FASTEST: f32 = 15.0;

/// The level of the ringing of a hit at [`REFERENCE_SPEED`], against the sum of its modes:
/// the hardest hit of the four materials shipped stays below −1 dBFS.
const LEVEL: f32 = 0.05;

/// A mode that the contact excites less than this share of the loudest mode is not computed.
const SKIP: f32 = 1e-3;

/// The resonance of the band of the click: about an octave and a half wide.
const CLICK_RESONANCE: f32 = 0.35;

/// `ln(1000)`: 60 dB.
const LN_60_DB: f32 = 6.907_755;

/// How much a force of half a sine over `width` seconds excites a mode at `freq` Hz, against
/// a force as short as an impulse: `|cos(π f w)| / |1 - (2 f w)²|`.
fn excited(freq: f32, width: f32) -> f32 {
    let x = 2.0 * freq * width;
    if (1.0 - x * x).abs() < 1e-4 {
        return std::f32::consts::FRAC_PI_4;
    }
    (sin_turns(0.5 * freq * width + 0.25) / (1.0 - x * x)).abs()
}

/// The force of a contact of `width` seconds: half a sine, sampled where it is not 0, with a
/// sum of 1, so that it moves a mode as much as an impulse does, less in its high modes.
fn half_sine(width: f32, rate: f32) -> Vec<f32> {
    let span = (width * rate).max(1.0);
    let values: Vec<f32> = (0..span.ceil() as usize)
        .map(|i| sin_turns(0.5 * ((i as f32 + 0.5) / span).min(1.0)))
        .collect();
    let total: f32 = values.iter().sum();
    values.iter().map(|value| value / total).collect()
}

/// The burst of noise of the contact: it rises within the contact and falls by 60 dB in its
/// length, through a band.
struct Click {
    noise: Noise,
    band: Filter,
    level: f32,
    /// The factors of the fall and of the rise at each sample, and their values now.
    fall: (f32, f32),
    rise: (f32, f32),
    length: usize,
}

impl Click {
    /// The click of `click` at `level` for a contact of `width` seconds, which is `shorter`
    /// times shorter than at the reference: higher and shorter.
    fn new(
        click: &ImpactClick,
        level: f32,
        (width, shorter): (f32, f32),
        seed: u64,
        rate: f32,
    ) -> Self {
        let length = click.length / shorter;
        Self {
            noise: Noise::new(NoiseColour::White, seed),
            band: Filter::new(
                FilterMode::BandPass,
                click.frequency * shorter,
                CLICK_RESONANCE,
                rate as u32,
            ),
            level,
            fall: (exp(-LN_60_DB / (length * rate)), 1.0),
            // Within the contact: a time constant of a third of it.
            rise: (exp(-3.0 / (width * rate).max(1.0)), 1.0),
            // Until it is 80 dB down.
            length: if level > 0.0 {
                (4.0 / 3.0 * length * rate) as usize
            } else {
                0
            },
        }
    }

    fn sample(&mut self, at: usize) -> f32 {
        if at >= self.length {
            return 0.0;
        }
        let noise = self.noise.next().unwrap_or(0.0);
        let value = self.band.process(noise) * self.fall.1 * (1.0 - self.rise.1);
        self.fall.1 *= self.fall.0;
        self.rise.1 *= self.rise.0;
        self.level * value
    }
}

/// One hit on a surface while it sounds. A solid uses its damped modes and contact click;
/// water uses a short splash and rising bubbles (ADR-0124, ADR-0163).
///
/// [`new`](Self::new) makes the parts of the sound when the voice starts; the voice then
/// gives its samples on the thread of the sound device.
///
/// ```
/// use vibe_audio::synth::ImpactVoice;
/// use vibe_audio::{Hit, ImpactDescription};
///
/// let hit = Hit { speed: 2.0, size: 0.4, seed: 7 };
/// let voice = ImpactVoice::new(&ImpactDescription::default(), hit, 48_000);
/// assert!(voice.modes() > 0);
/// let samples: Vec<f32> = voice.collect();
/// assert!(samples.iter().all(|s| s.abs() < 1.0));
/// ```
pub struct ImpactVoice(VoiceKind);

enum VoiceKind {
    Solid(SolidVoice),
    Water(crate::synth::water::Splash),
}

impl ImpactVoice {
    /// The voice of a hit at the given sample rate.
    #[must_use]
    pub fn new(description: &ImpactDescription, hit: Hit, rate: u32) -> Self {
        if description.modes == super::description::ModeShape::Water {
            Self(VoiceKind::Water(crate::synth::water::Splash::new(
                description,
                hit,
                rate,
            )))
        } else {
            Self(VoiceKind::Solid(SolidVoice::new(description, hit, rate)))
        }
    }

    /// The number of solid modes computed in this voice.
    #[must_use]
    pub fn modes(&self) -> usize {
        match &self.0 {
            VoiceKind::Solid(voice) => voice.modes(),
            VoiceKind::Water(_) => 0,
        }
    }
}

impl Iterator for ImpactVoice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        match &mut self.0 {
            VoiceKind::Solid(voice) => voice.next(),
            VoiceKind::Water(voice) => voice.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.0 {
            VoiceKind::Solid(voice) => voice.size_hint(),
            VoiceKind::Water(voice) => voice.size_hint(),
        }
    }
}

impl ExactSizeIterator for ImpactVoice {}

struct SolidVoice {
    bank: Resonators,
    force: Vec<f32>,
    click: Click,
    gain: f32,
    at: usize,
    length: usize,
}

impl SolidVoice {
    /// The voice of `hit` on `description` at `rate` samples a second.
    #[must_use]
    pub fn new(description: &ImpactDescription, hit: Hit, rate: u32) -> Self {
        let description = description.checked();
        let rate = rate.max(1) as f32;
        let mut random = Random::new(hit.seed);
        let speed = finite(hit.speed, 0.0).clamp(0.0, FASTEST);
        let larger = finite(hit.size, description.size).clamp(0.01, 100.0) / description.size;
        let tune = exp2(description.detune / 12.0 * random.signed());
        let harder = speed.max(0.01) / REFERENCE_SPEED;
        let width = description.contact * larger * pow(harder, -0.2);
        let (all, sum) = modes(&description, tune / larger, &mut random, rate);
        let force = half_sine(width, rate);
        let bank = Resonators::new(excited_enough(all, width), rate, force.len());
        let loudness = pow(speed / REFERENCE_SPEED, 0.85);
        // Against the ringing, which the gain brings to its level.
        let click_level = description.click.level * pow(speed / REFERENCE_SPEED, 0.65) * sum;
        let click = Click::new(
            &description.click,
            click_level,
            (width, description.contact * larger / width),
            hit.seed ^ 0xC1C4_C1C4_C1C4_C1C4,
            rate,
        );
        let length = bank.length().max(click.length);
        Self {
            bank,
            force,
            click,
            gain: description.volume * LEVEL * loudness / sum,
            at: 0,
            length,
        }
    }

    /// The number of modes that the contact excites enough to be computed.
    #[must_use]
    pub fn modes(&self) -> usize {
        self.bank.count()
    }
}

/// The modes that a contact of `width` seconds excites enough to be heard.
fn excited_enough(all: Vec<Mode>, width: f32) -> Vec<Mode> {
    let loudest = all
        .iter()
        .fold(0.0_f32, |top, m| top.max(m.amplitude.abs()));
    all.into_iter()
        .filter(|mode| mode.amplitude.abs() * excited(mode.freq, width) > SKIP * loudest)
        .collect()
}

impl Iterator for SolidVoice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at >= self.length {
            return None;
        }
        let force = self.force.get(self.at).copied().unwrap_or(0.0);
        let ring = self.bank.process(self.at, force);
        let click = self.click.sample(self.at);
        self.at += 1;
        Some(self.gain * (ring + click))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.length - self.at;
        (left, Some(left))
    }
}

impl ExactSizeIterator for SolidVoice {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_force_of_a_contact_has_a_sum_of_one_and_follows_its_width() {
        for width in [0.000_05, 0.000_09, 0.000_45, 0.003] {
            let force = half_sine(width, 48_000.0);
            let sum: f32 = force.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "{width}: {sum}");
            assert_eq!(force.len(), (width * 48_000.0).max(1.0).ceil() as usize);
        }
    }

    #[test]
    fn a_short_contact_excites_high_modes_more_than_a_long_one() {
        assert!((excited(0.0, 0.001) - 1.0).abs() < 1e-6);
        assert!(excited(5_000.0, 0.000_1) > 10.0 * excited(5_000.0, 0.000_5));
        // At f w = 1/2 the formula is 0/0; its limit is π/4.
        assert!((excited(1_000.0, 0.000_5) - std::f32::consts::FRAC_PI_4).abs() < 1e-3);
    }
}
