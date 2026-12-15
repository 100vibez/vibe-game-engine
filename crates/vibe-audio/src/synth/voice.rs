//! One computed sound while it plays: the samples of a [`SoundDescription`] and a seed, one
//! after the other, as the thread of the sound device pulls them.

use super::description::{SoundDescription, Wave};
use super::envelope::{finite, samples, EnvelopeLevels};
use super::filter::{Filter, FilterMode};
use super::math::{exp2, fract, sin_turns};
use super::random::Random;

/// The lowest pitch in Hz.
const LOWEST_PITCH: f32 = 1.0;

/// The highest pitch, as a share of the rate: a little below half of it.
const HIGHEST_PITCH: f32 = 0.45;

/// The narrowest and the widest duty of a square wave.
const DUTY: (f32, f32) = (0.05, 0.95);

/// The samples between two moves of the cutoff of a filter that slides: a power of two.
const FILTER_STEP: u64 = 16;

/// The numbers of a seed that vary a play, from -1 to 1: of the pitch, the slide, the length
/// and the cutoff.
type Draws = [f32; 4];

/// The values of a description after its variation, checked and in samples.
struct Shape {
    wave: Wave,
    rate: f32,
    /// The seconds of one sample.
    period: f32,
    pitch: f32,
    slide: f32,
    jump: f32,
    jump_at: u64,
    /// The depth in octaves, and the turns of the bend in one sample.
    vibrato: (f32, f32),
    duty: f32,
    duty_slide: f32,
    repeat: Option<u64>,
    volume: f32,
}

impl Shape {
    /// The shape of `description` with its variation, from the draws of its seed, and its
    /// cutoff.
    fn new(description: &SoundDescription, draws: &Draws, rate: f32) -> (Self, Option<f32>) {
        let vary = &description.vary;
        let pitch =
            finite(description.pitch, 440.0) * exp2(finite(vary.pitch, 0.0) / 12.0 * draws[0]);
        let slide = finite(description.slide, 0.0) * (1.0 + finite(vary.slide, 0.0) * draws[1]);
        let cutoff = description.cutoff.filter(|c| c.is_finite() && *c > 0.0);
        let cutoff = cutoff.map(|c| c * exp2(finite(vary.cutoff, 0.0) * draws[3]));
        let shape = Self {
            wave: description.wave,
            rate,
            period: 1.0 / rate,
            pitch,
            slide,
            jump: finite(description.jump, 1.0).max(0.0),
            jump_at: samples(description.jump_time, 0.0, rate, 0),
            vibrato: (
                finite(description.vibrato.depth, 0.0) / 12.0,
                finite(description.vibrato.rate, 0.0) / rate,
            ),
            duty: finite(description.duty, 0.5),
            duty_slide: finite(description.duty_slide, 0.0),
            repeat: description
                .repeat
                .filter(|r| r.is_finite() && *r > 0.0)
                .map(|r| samples(r, 0.0, rate, 1)),
            volume: finite(description.volume, 0.5).clamp(0.0, 1.0),
        };
        (shape, cutoff)
    }
}

/// A low-pass filter whose cutoff slides.
struct Sliding {
    filter: Filter,
    /// The cutoff at the start in Hz, and its slide in octaves per second.
    cutoff: f32,
    slide: f32,
}

/// The samples of a [`SoundDescription`] and a seed, one after the other, mono: the voice that
/// the engine computes while a sound plays.
///
/// [`SoundDescription::render`] collects them. A model of a sound that is made of several
/// voices sums them with a [`Mix`](super::Mix).
pub struct ComputedVoice {
    shape: Shape,
    levels: EnvelopeLevels,
    filter: Option<Sliding>,
    random: Random,
    /// The index of the next sample, and the samples since the start or the last repeat.
    index: u64,
    since_repeat: u64,
    /// The phase of the wave in turns, and the value of the noise in this period.
    phase: f32,
    noise: f32,
    /// The phase of the vibrato in turns.
    vibrato: f32,
}

impl ComputedVoice {
    /// The voice of `description` at `rate` samples a second, varied by `seed`. A rate of 0 is
    /// taken as 1.
    #[must_use]
    pub fn new(description: &SoundDescription, seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        // Always four draws, so that the noise after them does not depend on the variation.
        let draws: Draws = [(); 4].map(|()| random.signed());
        let (shape, cutoff) = Shape::new(description, &draws, rate.max(1) as f32);
        let mut envelope = description.envelope;
        envelope.hold *= 1.0 + finite(description.vary.length, 0.0) * draws[2];
        let filter = cutoff.map(|cutoff| Sliding {
            filter: Filter::new(
                FilterMode::LowPass,
                cutoff,
                finite(description.resonance, 0.0),
                rate,
            ),
            cutoff,
            slide: finite(description.cutoff_slide, 0.0),
        });
        let noise = random.signed();
        Self {
            shape,
            levels: EnvelopeLevels::new(&envelope, rate),
            filter,
            random,
            index: 0,
            since_repeat: 0,
            phase: 0.0,
            noise,
            vibrato: 0.0,
        }
    }

    /// The next sample through the filter, whose cutoff moves every few samples.
    fn filtered(&mut self, value: f32) -> f32 {
        let Some(sliding) = &mut self.filter else {
            return value;
        };
        if sliding.slide != 0.0 && self.index & (FILTER_STEP - 1) == 0 {
            let seconds = self.index as f32 * self.shape.period;
            let octaves = (sliding.slide * seconds).clamp(-40.0, 40.0);
            sliding.filter.set_cutoff(sliding.cutoff * exp2(octaves));
        }
        sliding.filter.process(value)
    }

    /// The pitch and the duty of the next sample.
    fn pitch_and_duty(&self) -> (f32, f32) {
        let shape = &self.shape;
        let seconds = self.since_repeat as f32 * shape.period;
        let mut octaves = shape.slide * seconds;
        let depth = shape.vibrato.0;
        if depth != 0.0 {
            octaves += depth * sin_turns(self.vibrato);
        }
        let mut pitch = shape.pitch;
        if self.since_repeat >= shape.jump_at {
            pitch *= shape.jump;
        }
        if octaves != 0.0 {
            pitch *= exp2(octaves);
        }
        let highest = shape.rate * HIGHEST_PITCH;
        let pitch = pitch.clamp(LOWEST_PITCH.min(highest), highest);
        let duty = (shape.duty + shape.duty_slide * seconds).clamp(DUTY.0, DUTY.1);
        (pitch, duty)
    }

    /// The value of the wave at the next sample, from -1 to 1.
    fn oscillator(&mut self) -> f32 {
        let (pitch, duty) = self.pitch_and_duty();
        let step = pitch * self.shape.period;
        self.vibrato = fract(self.vibrato + self.shape.vibrato.1);
        let t = self.phase;
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.noise = self.random.signed();
        }
        match self.shape.wave {
            Wave::Square => square(t, step, duty),
            Wave::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
            Wave::Saw => 2.0 * t - 1.0 - blep(t, step),
            Wave::Sine => sin_turns(t),
            Wave::Noise => self.noise,
        }
    }
}

impl Iterator for ComputedVoice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.index >= self.levels.sample_count() {
            return None;
        }
        if self.shape.repeat == Some(self.since_repeat) {
            self.since_repeat = 0;
        }
        let level = self.levels.level(self.index);
        let wave = self.oscillator();
        let value = self.filtered(wave);
        self.index += 1;
        self.since_repeat += 1;
        Some(value * level * self.shape.volume)
    }
}

/// A square wave whose two edges are smoothed over two samples with polynomial band-limited
/// steps (Välimäki and Huovilainen, "Antialiasing Oscillators in Subtractive Synthesis", IEEE
/// Signal Processing Magazine, 2007), so that a high note does not fold back into low tones.
fn square(t: f32, step: f32, duty: f32) -> f32 {
    let naive = if t < duty { 1.0 } else { -1.0 };
    // The phase from the falling edge, from 0 to below 1.
    let from_edge = t + 1.0 - duty;
    let from_edge = if from_edge >= 1.0 {
        from_edge - 1.0
    } else {
        from_edge
    };
    naive + blep(t, step) - blep(from_edge, step)
}

/// The correction of a step from 1 to -1 at the phase 0, for a phase `t` that moves by `step`
/// a sample.
fn blep(t: f32, step: f32) -> f32 {
    if t < step {
        let x = t / step;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - step {
        let x = (t - 1.0) / step;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}
