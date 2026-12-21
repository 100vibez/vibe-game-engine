//! The description of the impact of a surface: the `[impact]` table of a `.vsurface` file
//! (ADR-0124).

use serde::{Deserialize, Serialize};

use super::voice::ImpactVoice;

/// The shape whose modes a surface rings with, the modes of an [`ImpactDescription`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeShape {
    /// A rectangular plate held at its edges: a board, a panel, a lid, a floor. Its modes
    /// crowd together upwards. The default.
    #[default]
    Plate,
    /// A bar free at both ends: a beam, a pipe, a rail, a stick. Few modes, far apart.
    Bar,
    /// A cylindrical shell with a bottom: a bottle, a glass, a can, a bell-like pot. A few
    /// strong modes, with twins that beat.
    Shell,
    /// A solid of no regular shape: a rock, a lump, a brick. Modes at random places, the same
    /// for every hit of one description, more of them higher up.
    Random,
    /// A water splash with rising bubbles instead of solid modes.
    Water,
}

/// The sound of the contact itself: a short burst of noise in a band, which grows faster with
/// the force than the ringing does.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImpactClick {
    /// The level at 2 m/s against the ringing: at 1 the peaks of its noise are about half
    /// those of the modes. 0 is no click. Default 0.3.
    pub level: f32,
    /// The middle of its band in Hz at 2 m/s; a harder hit moves it up with its shorter
    /// contact. Default 3000.
    pub frequency: f32,
    /// Seconds until it is 60 dB down at 2 m/s; a harder hit is shorter. Default 0.003.
    pub length: f32,
}

impl Default for ImpactClick {
    fn default() -> Self {
        Self {
            level: 0.3,
            frequency: 3_000.0,
            length: 0.003,
        }
    }
}

/// One low resonance under the modes that does not depend on the point struck: the air in a
/// crate, the thump of a floor under a stone.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImpactBody {
    /// Hz at the reference size. Default 110.
    pub frequency: f32,
    /// Its decay per second: its amplitude falls by e in `1 / damping` seconds. Default 50.
    pub damping: f32,
    /// Its amplitude against the loudest mode at the fundamental. Default 0.5.
    pub level: f32,
}

impl Default for ImpactBody {
    fn default() -> Self {
        Self {
            frequency: 110.0,
            damping: 50.0,
            level: 0.5,
        }
    }
}

/// What a hit on a surface sounds like. Solids use modes at a fundamental for a reference
/// size, damping and the contact that excites them (ADR-0124). Water uses its reference
/// size, volume, a splash and ringing bubbles (ADR-0163).
///
/// Every field has a default, so a description in a file names only what it changes.
/// [`render`](Self::render) gives the samples of one hit without a sound device; the same
/// description and [`Hit`] give the same samples on every machine.
///
/// A mode at `f` Hz decays at `damping + π f internal_friction` per second (van den Doel, Kry
/// and Pai, "FoleyAutomatic", SIGGRAPH 2001): the higher modes of a material with a large
/// internal friction, as wood, die fast, and those of a small one, as metal and glass, ring.
///
/// ```
/// use vibe_audio::{Hit, ImpactDescription, ModeShape};
///
/// // A pine board of 40 cm, struck at 3 m/s.
/// let board = ImpactDescription {
///     modes: ModeShape::Plate,
///     fundamental: 210.0,
///     size: 0.4,
///     aspect: 1.6,
///     stiffness_ratio: 0.35,
///     damping: 30.0,
///     internal_friction: 0.015,
///     ..ImpactDescription::default()
/// };
/// let hit = Hit { speed: 3.0, size: 0.4, seed: 1 };
/// let samples = board.render(hit, 48_000);
/// assert_eq!(samples, board.render(hit, 48_000));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImpactDescription {
    /// The shape of the modes. Default `Plate`.
    pub modes: ModeShape,
    /// The lowest mode in Hz, for an object of [`size`](Self::size). Default 200.
    pub fundamental: f32,
    /// The size in metres at which `fundamental` and `contact` hold. An object twice as large
    /// rings an octave lower and its contact lasts twice as long. A mode that moves below
    /// 20 Hz or above 20 kHz is left out. Default 0.4.
    pub size: f32,
    /// How many modes, from 1 to 128, before their twins. A shell counts its two modes of the
    /// bottom among them. Default 32.
    pub count: u32,
    /// The highest mode in Hz, at the reference size. Default 16000.
    pub top: f32,
    /// A plate's length over its width, from 1 to 8. Default 1.4.
    pub aspect: f32,
    /// A plate's stiffness across against along, from 0.05 to 1: wood is stiffer along its
    /// grain. Default 1.
    pub stiffness_ratio: f32,
    /// The decay of every mode per second, from the supports and the air. Default 20.
    pub damping: f32,
    /// The loss factor of the material: the share of a mode's frequency, times π, added to
    /// its decay. Default 0.005.
    pub internal_friction: f32,
    /// How much weaker each octave of modes is, in dB. Default 1.5.
    pub rolloff: f32,
    /// A twin a little above each mode, at most this share above it, which beats with it as a
    /// symmetric object does. 0, the default, is none.
    pub twins: f32,
    /// Seconds of contact at 2 m/s and the reference size. A harder hit is shorter (speed to
    /// the power -0.2), so it excites higher modes. Default 0.0003.
    pub contact: f32,
    /// How much a hit may be out of tune, up and down, in semitones. Default 0.15.
    pub detune: f32,
    /// The factor on the amplitude. Default 1.
    pub volume: f32,
    /// The sound of the contact itself.
    pub click: ImpactClick,
    /// A low resonance under the modes. `None`, the default, is none.
    pub body: Option<ImpactBody>,
}

impl Serialize for ImpactDescription {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let water = self.modes == ModeShape::Water;
        let mut fields =
            serializer.serialize_struct("ImpactDescription", if water { 3 } else { 16 })?;
        fields.serialize_field("modes", &self.modes)?;
        if water {
            fields.serialize_field("size", &self.size)?;
            fields.serialize_field("volume", &self.volume)?;
        } else {
            fields.serialize_field("fundamental", &self.fundamental)?;
            fields.serialize_field("size", &self.size)?;
            fields.serialize_field("count", &self.count)?;
            fields.serialize_field("top", &self.top)?;
            fields.serialize_field("aspect", &self.aspect)?;
            fields.serialize_field("stiffness_ratio", &self.stiffness_ratio)?;
            fields.serialize_field("damping", &self.damping)?;
            fields.serialize_field("internal_friction", &self.internal_friction)?;
            fields.serialize_field("rolloff", &self.rolloff)?;
            fields.serialize_field("twins", &self.twins)?;
            fields.serialize_field("contact", &self.contact)?;
            fields.serialize_field("detune", &self.detune)?;
            fields.serialize_field("volume", &self.volume)?;
            fields.serialize_field("click", &self.click)?;
            fields.serialize_field("body", &self.body)?;
        }
        fields.end()
    }
}

impl Default for ImpactDescription {
    fn default() -> Self {
        Self {
            modes: ModeShape::Plate,
            fundamental: 200.0,
            size: 0.4,
            count: 32,
            top: 16_000.0,
            aspect: 1.4,
            stiffness_ratio: 1.0,
            damping: 20.0,
            internal_friction: 0.005,
            rolloff: 1.5,
            twins: 0.0,
            contact: 0.0003,
            detune: 0.15,
            volume: 1.0,
            click: ImpactClick::default(),
            body: None,
        }
    }
}

/// One hit on a surface: how fast, how large the object, and the seed that draws the point
/// struck and the tuning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The speed along the normal of the contact in m/s, kept from 0 to [`Hit::FASTEST`]. The ringing grows
    /// as the speed to the power 0.85, and the click as the power 1.5.
    pub speed: f32,
    /// The size of the object in metres: against the description's
    /// [`size`](ImpactDescription::size), it moves every mode.
    pub size: f32,
    /// Draws the point struck, the tuning and the noise of the click.
    pub seed: u64,
}

impl Hit {
    /// The fastest hit in m/s: a faster one sounds as this one (REQ-AUDIO-010, criterion 3).
    pub const FASTEST: f32 = super::voice::FASTEST;
}

impl ImpactDescription {
    /// The samples of one hit: mono, `rate` samples a second. A solid ends when its slowest
    /// mode is 100 dB down; a water splash ends within one second. The same description,
    /// hit and rate give the same samples on every machine.
    ///
    /// A value that is not a finite number is taken as its default, and each value is kept
    /// within its range. A rate of 0 is taken as 1.
    #[must_use]
    pub fn render(&self, hit: Hit, rate: u32) -> Vec<f32> {
        ImpactVoice::new(self, hit, rate).collect()
    }
}
