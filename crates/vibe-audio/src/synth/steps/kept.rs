//! Values of a description of steps and of a step kept within their ranges, so that any
//! value gives finite samples that end (REQ-AUDIO-024, criterion 8).

use super::description::{Band, BoardSteps, GrainSteps, GrassSteps, Step, StepsDescription};

/// The most resonances of one kind that a step computes.
const MOST_BANDS: usize = 8;

/// `value` within [`low`, `high`], or `default` when it is not a finite number.
fn keep(value: f32, low: f32, high: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        default
    }
}

fn frequency(value: f32, default: f32) -> f32 {
    keep(value, 20.0, 20_000.0, default)
}

fn level(value: f32) -> f32 {
    keep(value, 0.0, 4.0, 0.0)
}

fn bands(bands: &[Band]) -> Vec<Band> {
    (bands.iter().take(MOST_BANDS))
        .map(|&[centre, q, gain]| {
            [
                frequency(centre, 1000.0),
                keep(q, 0.1, 50.0, 1.0),
                level(gain),
            ]
        })
        .collect()
}

fn pair(values: [f32; 2], low: f32, high: f32) -> [f32; 2] {
    values.map(|value| keep(value, low, high, low))
}

/// The step with its force from 0 to 4 and its gap from 0.02 to 0.3 s.
pub(super) fn step(step: Step) -> Step {
    Step {
        force: keep(step.force, 0.0, 4.0, 0.0),
        gap: keep(step.gap, 0.02, 0.3, 0.105),
        seed: step.seed,
    }
}

impl StepsDescription {
    /// The description with every value in its range.
    pub(super) fn kept(&self) -> Self {
        match self {
            Self::Grains(how) => Self::Grains(GrainSteps {
                rate: keep(how.rate, 0.0, 20_000.0, 0.0),
                grain: keep(how.grain, 0.000_1, 0.01, 0.001),
                shape: keep(how.shape, 0.0, 1.0, 0.5),
                bands: bands(&how.bands),
                lowpass: frequency(how.lowpass, 11_000.0),
                lowpasses: how.lowpasses.min(4),
                thud: keep(how.thud, 10.0, 2000.0, 140.0),
                thud_level: level(how.thud_level),
                volume: level(how.volume),
            }),
            Self::Grass(how) => Self::Grass(GrassSteps {
                thud: keep(how.thud, 10.0, 2000.0, 180.0),
                thud_level: level(how.thud_level),
                swish: how.swish.map(|edge| frequency(edge, 5000.0)),
                swish_level: level(how.swish_level),
                stems: keep(how.stems, 0.0, 2000.0, 0.0),
                stem: keep(how.stem, 0.000_1, 0.01, 0.001),
                stem_bands: bands(&how.stem_bands),
                lowpass: frequency(how.lowpass, 12_000.0),
                volume: level(how.volume),
            }),
            Self::Board(how) => Self::Board(board(how)),
        }
    }
}

fn board(how: &BoardSteps) -> BoardSteps {
    BoardSteps {
        fundamental: keep(how.fundamental, 20.0, 2000.0, 88.0),
        aspect: keep(how.aspect, 0.1, 10.0, 1.0),
        stiffness_ratio: keep(how.stiffness_ratio, 0.01, 10.0, 1.0),
        modes: how.modes.min(200),
        top: frequency(how.top, 7000.0),
        damping: keep(how.damping, 1.0, 1000.0, 24.0),
        internal_friction: keep(how.internal_friction, 0.0, 0.2, 0.02),
        tilt: keep(how.tilt, 0.0, 2.0, 0.0),
        heel: pair(how.heel, 0.0, 4.0),
        toe: pair(how.toe, 0.0, 4.0),
        contact: pair(how.contact, 0.000_05, 0.01),
        scuff: frequency(how.scuff, 1800.0),
        scuff_level: level(how.scuff_level),
        creak: keep(how.creak, 0.0, 1.0, 0.0),
        creak_bands: bands(&how.creak_bands),
        creak_level: level(how.creak_level),
        volume: level(how.volume),
    }
}
