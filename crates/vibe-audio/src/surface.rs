//! Surfaces of the world (ADR-0124): what a thing sounds like when it is hit, in a file
//! `.vsurface`, and the component that names that file.

use serde::{Deserialize, Serialize};
use vibe_assets::TomlError;

mod file;

use crate::synth::StepsDescription;
use crate::ImpactDescription;

/// What a surface of the world sounds like: the content of a `.vsurface` file, TOML.
///
/// Many entities share one file: the planks of a floor, the crates of a level. It describes
/// the impact and the steps of characters on it.
///
/// ```
/// use vibe_audio::{Hit, ModeShape, SurfaceSounds};
///
/// let glass = SurfaceSounds::parse(
///     "[impact]\nmodes = 'shell'\nfundamental = 1650.0\nsize = 0.08\ncount = 8\n",
/// )
/// .expect("a surface");
/// let impact = glass.impact.expect("an impact");
/// assert_eq!(impact.modes, ModeShape::Shell);
/// let samples = impact.render(Hit { speed: 1.5, size: 0.08, seed: 3 }, 48_000);
/// assert!(!samples.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SurfaceSounds {
    /// What a hit on it sounds like: the table `[impact]`. `None`, the default, is silence.
    pub impact: Option<ImpactDescription>,
    /// What a step on it sounds like: the table `[steps]`, with its `model`. `None`, the
    /// default, is silence (REQ-AUDIO-024, REQ-AUDIO-026).
    pub steps: Option<StepsDescription>,
}

impl SurfaceSounds {
    /// The surface that `text`, the content of a `.vsurface` file, describes. A field that is
    /// left out takes its default; a value out of its range is kept within it when a hit is
    /// computed.
    ///
    /// # Errors
    ///
    /// A [`TomlError`] with the line, when the text is not TOML, names a field that a surface
    /// or its model of steps does not have, or gives a value of the wrong kind.
    pub fn parse(text: &str) -> Result<Self, TomlError> {
        file::read(text)
    }
}

/// Names the `.vsurface` file of what an entity is made of, against the asset root.
///
/// The engine loads the file into `Assets<SurfaceSounds>`. A collider's entity that has one
/// sounds when it is hit: the impact events of the physics that its collider asks for are
/// played on it (REQ-AUDIO-014), unless the entity has [`ImpactsByGame`](crate::ImpactsByGame).
///
/// ```
/// use vibe_audio::Surface;
///
/// let crate_lid = Surface::new("surfaces/wood.vsurface");
/// assert_eq!(crate_lid.file, "surfaces/wood.vsurface");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Surface {
    /// The path of the `.vsurface` file against the asset root.
    pub file: String,
}
vibe_core::component!(Surface);

impl Surface {
    /// The surface of the file at `file`.
    #[must_use]
    pub fn new(file: impl Into<String>) -> Self {
        Self { file: file.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImpactBody, ModeShape};

    #[test]
    fn a_surface_names_only_what_it_changes() {
        let wood = SurfaceSounds::parse(
            "[impact]\nfundamental = 210.0\n\n[impact.body]\nfrequency = 118.0\n",
        )
        .expect("a surface");
        let impact = wood.impact.expect("an impact");
        assert_eq!(impact.fundamental, 210.0);
        assert_eq!(impact.modes, ModeShape::Plate);
        assert_eq!(impact.count, ImpactDescription::default().count);
        assert_eq!(
            impact.body,
            Some(ImpactBody {
                frequency: 118.0,
                ..ImpactBody::default()
            })
        );
        assert_eq!(SurfaceSounds::parse(""), Ok(SurfaceSounds::default()));
    }

    #[test]
    fn a_wrong_surface_fails_with_its_line() {
        for (text, line, words) in [
            (
                "[impact]\nfundamental = 210.0\nloudness = 2\n",
                3,
                "unknown field",
            ),
            ("[impact]\nmodes = 'sphere'\n", 2, "unknown variant"),
            ("[impact]\ncount = 'many'\n", 2, "invalid type"),
            ("[impact\n", 1, ""),
            ("[steps]\nmodel = 'sand'\n", 2, "unknown variant"),
            ("[steps]\nrate = 900.0\n", 1, "missing field `model`"),
            (
                "[steps]\nmodel = 'board'\nmodes = 'many'\n",
                3,
                "invalid type",
            ),
            (
                "[impact]\nsize = 0.4\n\n[steps]\nrate = 900.0\nmodel = 'board'\n",
                5,
                "unknown field `rate`",
            ),
            ("[steps]\nmodel = 'grains'\n[extra]\n", 3, "unknown field"),
        ] {
            let error = SurfaceSounds::parse(text).expect_err(text);
            assert_eq!(error.line(), line, "{text}: {error}");
            assert!(error.to_string().contains(words), "{text}: {error}");
        }
    }

    /// REQ-AUDIO-024, criterion 7: a `[steps]` table names its model and the numbers that it
    /// changes; a field of another model fails with its line; a file without steps loads, and
    /// one with only steps has no impact; the shipped steps have the numbers of the study.
    #[test]
    fn req_audio_024_a_surface_file_describes_its_steps() {
        use crate::synth::{GrainSteps, StepsDescription};

        let text = "[steps]\nmodel = 'grains'\nrate = 9000.0\n";
        let only_steps = SurfaceSounds::parse(text).expect("steps");
        let rate = GrainSteps {
            rate: 9000.0,
            ..GrainSteps::default()
        };
        assert_eq!(only_steps.steps, Some(StepsDescription::Grains(rate)));
        assert_eq!(only_steps.impact, None, "a hit on it is silent");
        let text = "[steps]\nmodel = 'grass'\nfundamental = 88.0\n";
        let error = SurfaceSounds::parse(text).expect_err("a field of another model");
        assert_eq!(error.line(), 3, "{error}");
        assert!(error.to_string().contains("unknown field"), "{error}");

        for text in [
            include_str!("../../../assets/surfaces/glass.vsurface"),
            include_str!("../../../assets/surfaces/metal.vsurface"),
            include_str!("../../../assets/surfaces/stone.vsurface"),
        ] {
            let surface = SurfaceSounds::parse(text).expect("a shipped surface");
            assert!(surface.impact.is_some() && surface.steps.is_none());
        }

        the_shipped_steps_have_the_numbers_of_the_study();
    }

    /// The four shipped steps: the defaults of their models, which are the numbers of the
    /// study, and those of snow.
    fn the_shipped_steps_have_the_numbers_of_the_study() {
        use crate::synth::{BoardSteps, GrainSteps, GrassSteps, StepsDescription};

        let steps = |text| SurfaceSounds::parse(text).expect("a shipped surface").steps;
        let snow = GrainSteps {
            rate: 9000.0,
            grain: 0.0006,
            shape: 0.75,
            bands: vec![[700.0, 1.2, 0.6], [1700.0, 1.6, 0.8], [3200.0, 1.8, 0.4]],
            lowpass: 3800.0,
            lowpasses: 2,
            thud: 90.0,
            thud_level: 0.6,
            volume: 0.08,
        };
        for (text, expected) in [
            (
                include_str!("../../../assets/surfaces/gravel.vsurface"),
                StepsDescription::Grains(GrainSteps::default()),
            ),
            (
                include_str!("../../../assets/surfaces/snow.vsurface"),
                StepsDescription::Grains(snow),
            ),
            (
                include_str!("../../../assets/surfaces/grass.vsurface"),
                StepsDescription::Grass(GrassSteps::default()),
            ),
            (
                include_str!("../../../assets/surfaces/wood.vsurface"),
                StepsDescription::Board(BoardSteps::default()),
            ),
        ] {
            assert_eq!(steps(text), Some(expected));
        }
    }
}
