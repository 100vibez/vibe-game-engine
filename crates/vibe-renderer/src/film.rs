//! Film grain and the vignette that a scene sets (REQ-RND-101, ADR-0180).

use glam::Mat4;
use serde::{Deserialize, Serialize};

use crate::rounding::SceneDithering;

mod grain;
mod tile;

pub(crate) use grain::{FilmOfPass, Grain};

/// The grains that a scene can ask for, in lines of a picture that is 1080 lines high.
const SIZES: std::ops::RangeInclusive<f32> = 0.5..=4.0;

/// The film grain and the vignette of a scene: a setting that an entity of the scene carries,
/// as it carries the fog. The defaults change nothing, and a scene without it has neither.
///
/// A value outside of its range takes the nearest one in it. A value that is not a number is
/// the default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneFilm {
    /// How strong the film grain is, from 0, no grain, to 1. Good values for a game begin at
    /// about 0.1; at 0.25 the grain is clearly seen.
    pub grain: f32,
    /// How large a grain is, from 0.5 to 4: 1 is one line of a picture that is 1080 lines
    /// high. At another height the grains are the same part of the picture.
    pub grain_size: f32,
    /// How much of the natural darkening of a lens towards the corners the picture has, from
    /// 0, none, to 1. It follows from the field of view of the camera.
    pub vignette: f32,
    /// The noise before the picture is rounded to the steps of its target: that of the
    /// project, or another that the scene chooses (REQ-RND-108).
    pub dithering: SceneDithering,
    /// Whether the scene has the sharpness of the project or its own (REQ-RND-135).
    pub sharpening: SceneSharpening,
    /// How much the picture is sharpened, from 0 to 1, where `sharpening` is
    /// [`SceneSharpening::Own`]. See [`RenderChoices::sharpness`](crate::RenderChoices).
    pub sharpness: f32,
}
vibe_core::resource!(SceneFilm);

impl Default for SceneFilm {
    fn default() -> Self {
        Self {
            grain: 0.0,
            grain_size: 1.0,
            vignette: 0.0,
            dithering: SceneDithering::AsProject,
            sharpening: SceneSharpening::AsProject,
            sharpness: 0.0,
        }
    }
}

/// Which sharpness the picture of a scene has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SceneSharpening {
    /// What the project has chosen.
    #[default]
    AsProject,
    /// [`SceneFilm::sharpness`], whatever the project has.
    Own,
}

impl SceneSharpening {
    /// Every choice of a scene, in the order in which an editor offers them.
    pub const ALL: [Self; 2] = [Self::AsProject, Self::Own];
}

/// How much of the grain a value in the middle has at full strength: its spread, in parts of
/// white.
const GRAIN_SPREAD: f32 = 0.06;
/// How many patterns of grain a second has, as many as a film has frames.
const PATTERNS: f64 = 24.0;
/// The field of view, up and down and in degrees, whose vignette a camera without perspective
/// has.
const FLAT_VIEW: f32 = 40.0;

/// Which parts of a [`SceneFilm`] the frame has passes for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilmParts {
    /// Whether the last pass adds grain.
    pub grain: bool,
    /// Whether tone mapping darkens the corners.
    pub vignette: bool,
    /// The noise before the rounding that the scene chooses.
    pub dithering: SceneDithering,
}

/// The film of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilmFrame {
    film: SceneFilm,
    /// The number of the pattern.
    pattern: u64,
}

impl SceneFilm {
    /// The same with each value in its range.
    fn in_range(self) -> Self {
        let default = Self::default();
        let within = |value: f32, default: f32, low: f32, high: f32| {
            let value = if value.is_nan() { default } else { value };
            value.clamp(low, high)
        };
        Self {
            grain: within(self.grain, default.grain, 0.0, 1.0),
            grain_size: within(
                self.grain_size,
                default.grain_size,
                *SIZES.start(),
                *SIZES.end(),
            ),
            vignette: within(self.vignette, default.vignette, 0.0, 1.0),
            dithering: self.dithering,
            sharpening: self.sharpening,
            sharpness: within(self.sharpness, default.sharpness, 0.0, 1.0),
        }
    }

    /// What the frame needs for these values.
    #[must_use]
    pub fn parts(&self) -> FilmParts {
        let film = self.in_range();
        FilmParts {
            grain: film.grain > 0.0,
            vignette: film.vignette > 0.0,
            dithering: film.dithering,
        }
    }

    /// The film of a frame that is `seconds` of the game after its start.
    #[must_use]
    pub fn frame(&self, seconds: f64) -> FilmFrame {
        FilmFrame {
            film: self.in_range(),
            pattern: (seconds * PATTERNS) as u64,
        }
    }
}

impl FilmFrame {
    /// The sharpness of the scene, from 0 to 1, in a project with the sharpness `project`.
    pub(crate) fn sharpness(&self, project: f32) -> f32 {
        match self.film.sharpening {
            SceneSharpening::AsProject => project,
            SceneSharpening::Own => self.film.sharpness,
        }
    }

    /// The vignette of a camera with `projection`: its strength, and the squares of the
    /// tangents of half the view, to the side and up.
    pub(crate) fn vignette(&self, projection: &Mat4) -> [f32; 3] {
        // The last row of a perspective has a 0 there, that of a flat view a 1.
        let perspective = projection.w_axis.w == 0.0;
        let (side, up) = if perspective {
            (projection.x_axis.x.recip(), projection.y_axis.y.recip())
        } else {
            let up = (FLAT_VIEW.to_radians() / 2.0).tan();
            (up * projection.y_axis.y / projection.x_axis.x, up)
        };
        [self.film.vignette, side * side, up * up]
    }
}

#[cfg(test)]
mod tests;
