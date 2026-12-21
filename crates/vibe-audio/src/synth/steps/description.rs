//! The description of the steps on a surface: the `[steps]` table of a `.vsurface` file
//! (REQ-AUDIO-024). Its numbers default to those of the study of ADR-0124
//! (`tools/sound-study/steps.py`).

use serde::{Deserialize, Serialize};

/// A resonance of a surface: its centre in Hz, its quality and its gain.
pub type Band = [f32; 3];

/// What the steps on a surface sound like: one of three models, named by `model`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "lowercase")]
pub enum StepsDescription {
    /// Many small collisions under the foot: gravel, snow, sand.
    Grains(GrainSteps),
    /// Grass on soft ground: a thud of the soil, a swish of blades, a few dry stems.
    Grass(GrassSteps),
    /// A floor board under the heel and the toe, a scuff, and sometimes a creak.
    Board(BoardSteps),
}

/// Grains: bursts of noise whose rate follows the force and its rise, through a few
/// resonances, over a low thud of the weight (after Cook, "Physically informed sonic
/// modeling", 1997). The defaults are gravel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GrainSteps {
    /// Grains a second at a force of 1.
    pub rate: f32,
    /// Seconds in which a grain falls by e.
    pub grain: f32,
    /// How much the rate follows the rise of the force rather than the force, from 0 to 1.
    pub shape: f32,
    /// The resonances of the surface: `[centre, quality, gain]`, each moved by up to 10 %
    /// for each step.
    pub bands: Vec<Band>,
    /// The cutoff in Hz of the low-passes after the resonances.
    pub lowpass: f32,
    /// How many low-passes, from 0 to 4.
    pub lowpasses: u8,
    /// The cutoff in Hz of the thud of the weight.
    pub thud: f32,
    /// The level of the thud.
    pub thud_level: f32,
    /// The gain of the whole step: the default keeps the step of the default description
    /// below −1 dBFS at the force of 2.2.
    pub volume: f32,
}

impl Default for GrainSteps {
    fn default() -> Self {
        Self {
            rate: 2600.0,
            grain: 0.0012,
            shape: 0.55,
            bands: vec![
                [900.0, 1.6, 0.5],
                [2300.0, 2.2, 0.9],
                [4800.0, 2.5, 0.7],
                [8000.0, 2.0, 0.35],
            ],
            lowpass: 11_000.0,
            lowpasses: 1,
            thud: 140.0,
            thud_level: 1.4,
            volume: 0.085,
        }
    }
}

/// Grass on soft ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GrassSteps {
    /// The cutoff in Hz of the thud of the soil.
    pub thud: f32,
    /// The level of the thud.
    pub thud_level: f32,
    /// The band of the swish of the blades in Hz: `[low, high]`.
    pub swish: [f32; 2],
    /// The level of the swish.
    pub swish_level: f32,
    /// Stems a second at a force of 1.
    pub stems: f32,
    /// Seconds in which the snap of a stem falls by e.
    pub stem: f32,
    /// The resonances of the stems: `[centre, quality, gain]`.
    pub stem_bands: Vec<Band>,
    /// The cutoff in Hz of the low-pass of the whole step.
    pub lowpass: f32,
    /// The gain of the whole step: the default keeps the step of the default description
    /// below −1 dBFS at the force of 2.2.
    pub volume: f32,
}

impl Default for GrassSteps {
    fn default() -> Self {
        Self {
            thud: 180.0,
            thud_level: 1.6,
            swish: [2500.0, 9000.0],
            swish_level: 0.11,
            stems: 160.0,
            stem: 0.0009,
            stem_bands: vec![[2600.0, 2.0, 0.5], [5200.0, 2.0, 0.4]],
            lowpass: 12_000.0,
            volume: 0.2,
        }
    }
}

/// A floor board: the modes of a long plate on joists under the heel and the toe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoardSteps {
    /// The lowest mode of the board in Hz.
    pub fundamental: f32,
    /// The length of the board against its width.
    pub aspect: f32,
    /// The stiffness across the board against that along it.
    pub stiffness_ratio: f32,
    /// How many modes, at most.
    pub modes: u16,
    /// The highest mode in Hz.
    pub top: f32,
    /// The damping of every mode, per second.
    pub damping: f32,
    /// The damping that grows with the frequency (the loss factor of the wood).
    pub internal_friction: f32,
    /// How fast the higher modes are quieter.
    pub tilt: f32,
    /// The speed of the heel at a force of 1, drawn between the two.
    pub heel: [f32; 2],
    /// The speed of the toe at a force of 1, drawn between the two.
    pub toe: [f32; 2],
    /// Seconds of contact of the heel and of the toe.
    pub contact: [f32; 2],
    /// The centre in Hz of the scuff of the sole.
    pub scuff: f32,
    /// The level of the scuff.
    pub scuff_level: f32,
    /// The share of steps that creak, from 0 to 1.
    pub creak: f32,
    /// The resonances of the creak: `[centre, quality, gain]`.
    pub creak_bands: Vec<Band>,
    /// The level of the creak.
    pub creak_level: f32,
    /// The gain of the whole step: the default keeps the step of the default description
    /// below −1 dBFS at the force of 2.2.
    pub volume: f32,
}

impl Default for BoardSteps {
    fn default() -> Self {
        Self {
            fundamental: 88.0,
            aspect: 3.5,
            stiffness_ratio: 0.25,
            modes: 90,
            top: 7000.0,
            damping: 24.0,
            internal_friction: 0.02,
            tilt: 0.12,
            heel: [0.9, 1.1],
            toe: [0.35, 0.5],
            contact: [0.000_35, 0.0006],
            scuff: 1800.0,
            scuff_level: 0.04,
            creak: 0.3,
            creak_bands: vec![[620.0, 9.0, 1.0], [1150.0, 9.0, 0.7], [2300.0, 6.0, 0.3]],
            creak_level: 0.35,
            volume: 0.03,
        }
    }
}

/// One step: how hard, the gap from heel to toe, and the seed that draws everything random
/// in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// A factor of the force of the foot: 1 is the step of the study. Kept from 0 to 4.
    pub force: f32,
    /// Seconds from the heel to the ball of the foot. Kept from 0.02 to 0.3.
    pub gap: f32,
    /// Draws the grains, the level of the toe, the tuning of the resonances and the creak.
    pub seed: u64,
}
