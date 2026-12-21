//! Sounds that the engine computes instead of reading them from a file (ADR-0118), and the
//! parts they are made of.
//!
//! A [`SoundDescription`](crate::SoundDescription) describes one voice: a wave, a pitch and
//! its slide, an envelope, a filter, and a variation drawn for each play from a seed.
//! [`ComputedVoice`] computes its samples one at a time, as the thread of the sound device
//! pulls them, and [`SoundDescription::render`](crate::SoundDescription::render) collects
//! them without a device, for tests and tools.
//!
//! The parts of the voice are types of their own, so that models of the sounds of a world
//! (an impact, rain, wind, fire) can be built from them: [`Noise`] of a colour, a resonant
//! [`Filter`] that is a low-pass, high-pass or band-pass, the levels of an envelope in
//! [`EnvelopeLevels`], and the sum of a few sounds in a [`Mix`]. Each gives or takes one
//! sample at a time.
//!
//! [`ImpactVoice`] is one hit on a surface (ADR-0124): a bank of damped resonators, one for
//! each mode of the object, driven by the force of the contact. [`StepsDescription`] makes
//! one step on a surface from the force of a foot: grains, grass or a floor board.
//!
//! All their arithmetic is exact to the bit on every machine: no function of the system's
//! math library is called, so a seed gives the same samples everywhere.

pub(crate) mod description;
mod envelope;
mod filter;
pub(crate) mod impact;
mod math;
mod mix;
mod noise;
pub(crate) mod random;
mod resonators;
pub(crate) mod steps;
mod voice;
pub(crate) mod water;
pub(crate) mod weather;

#[cfg(test)]
mod tests;

pub use envelope::EnvelopeLevels;
pub use filter::{Filter, FilterMode};
pub use impact::ImpactVoice;
pub use mix::Mix;
pub use noise::{Noise, NoiseColour};
pub use steps::{Band, BoardSteps, GrainSteps, GrassSteps, Step, StepsDescription};
pub use voice::ComputedVoice;
