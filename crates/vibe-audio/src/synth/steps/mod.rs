//! Steps on a surface (REQ-AUDIO-024, ADR-0124 step 5): the force of a foot over time, a
//! heel and then the ball of the foot after a gap, drives one of three models of the ground.
//! A step is computed whole, from its description, its force, its gap and its seed, the same
//! on every machine.

mod description;
mod kept;
mod models;
mod parts;

#[cfg(test)]
mod tests;

pub use description::{Band, BoardSteps, GrainSteps, GrassSteps, Step, StepsDescription};

use crate::synth::random::Random;

/// A step ends within this many seconds of its start.
const LONGEST: f32 = 0.6;
/// Its last 10 ms are silent.
const SILENT_END: f32 = 0.01;
/// Before them, it fades out over this many seconds when it would ring longer.
const FADE: f32 = 0.04;
/// A sample of a step is below this.
const CEILING: f32 = 0.999;

impl StepsDescription {
    /// The samples of one step: mono, `rate` samples a second, from its heel until it is
    /// silent, at most 0.6 s. The same description, step and rate give the same samples on
    /// every machine. Values out of range are kept in range.
    ///
    /// ```
    /// use vibe_audio::synth::{GrainSteps, Step, StepsDescription};
    ///
    /// let gravel = StepsDescription::Grains(GrainSteps::default());
    /// let step = Step { force: 1.0, gap: 0.105, seed: 7 };
    /// let samples = gravel.render(step, 48_000);
    /// assert!(samples.len() <= 28_800);
    /// ```
    #[must_use]
    pub fn render(&self, step: Step, rate: u32) -> Vec<f32> {
        let rate = rate.clamp(8_000, 192_000) as f32;
        let description = self.kept();
        let step = kept::step(step);
        let mut random = Random::new(step.seed);
        let toe = parts::toe_level(&mut random);
        let force = parts::force(step.gap, step.force, toe, rate);
        let (samples, volume) = match &description {
            Self::Grains(how) => (
                models::grain_steps(how, &force, &mut random, rate),
                how.volume,
            ),
            Self::Grass(how) => (
                models::grass_steps(how, &force, &mut random, rate),
                how.volume,
            ),
            Self::Board(how) => {
                let shaped = (&force[..], step.force, step.gap);
                (
                    models::board_steps(how, shaped, &mut random, rate),
                    how.volume,
                )
            }
        };
        ended(samples, volume, rate)
    }
}

/// The samples times `volume`, ended: cut to 0.6 s with a fade before its last 10 ms when it
/// would ring longer, then cut 10 ms after its last sample above 10^-4 of its peak.
fn ended(mut samples: Vec<f32>, volume: f32, rate: f32) -> Vec<f32> {
    let longest = (LONGEST * rate) as usize - 1;
    let silent = (SILENT_END * rate) as usize;
    let fade = (FADE * rate) as usize;
    samples.truncate(longest);
    for sample in &mut samples {
        *sample = if sample.is_finite() {
            *sample * volume
        } else {
            0.0
        };
    }
    let fade_from = longest - silent - fade;
    for (k, sample) in samples.iter_mut().enumerate().skip(fade_from) {
        let left = (longest - silent).saturating_sub(k) as f32 / fade as f32;
        *sample *= left * left;
    }
    for sample in &mut samples {
        *sample = sample.clamp(-CEILING, CEILING);
    }
    let peak = samples.iter().fold(0.0_f32, |top, s| top.max(s.abs()));
    let last = samples.iter().rposition(|s| s.abs() > 1e-4 * peak);
    let end = last.map_or(0, |last| (last + 1 + silent).min(longest));
    samples.resize(end, 0.0);
    samples
}
