//! The lens of a camera: what is sharp, and how soft the rest is (REQ-RND-099,
//! `docs/decisions/ADR-0179-the-lens-of-the-camera.md`).

use serde::{Deserialize, Serialize};
use vibe_renderer::LensSettings;
use vibe_scene::EntityRef;

/// Gives the camera of its entity a lens: things at the distance of the focus are sharp, and
/// what is nearer or farther gets soft. Bright lamps far behind become discs.
///
/// Without it everything is sharp, and nothing is computed. A camera without perspective has
/// no blur either. The size of the blur is that of a real lens in front of film 24 mm high, so
/// a wide view blurs almost nothing and a narrow one much. The aperture does not change how
/// bright the picture is: [`CameraExposure`](vibe_renderer::CameraExposure) does that.
///
/// Only the picture that the camera of the game draws has the blur. The free view of the
/// editor stays sharp.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_camera(mut commands: Commands) {
///     // A close-up: a narrow view, wide open, a metre and a half before the camera.
///     commands.spawn((
///         Transform::from_xyz(0.0, 1.6, 5.0),
///         Camera::perspective(40.0, 0.1, 500.0),
///         CameraLens { focus_distance: 1.5, aperture: 1.4, ..CameraLens::default() },
///     ));
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "CameraLens": { "aperture": 1.4, "focus_on": "<id of an entity>" }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraLens {
    /// How far from the camera, along its view, things are sharp, in metres. A new number
    /// counts at once, so a game can move it as it likes.
    pub focus_distance: f32,
    /// The f-number of the lens. A lower one blurs more: 1.4 is wide open, 16 nearly closed.
    pub aperture: f32,
    /// An entity that stays sharp wherever it goes. `focus_distance` does not count then. When
    /// the entity is gone, or behind the camera, the focus stays where it was.
    pub focus_on: Option<EntityRef>,
    /// How long the focus takes to go to another thing, in seconds, when `focus_on` changes.
    /// 0 is at once.
    pub pull_seconds: f32,
    /// The largest blur, as a part of the height of the picture: 0.04, and at most 0.08. For a
    /// game that sets it in its code; a scene file does not hold it.
    #[serde(skip, default = "largest_blur")]
    pub largest_blur: f32,
}
vibe_core::component!(CameraLens);

fn largest_blur() -> f32 {
    LensSettings::LARGEST_BLUR
}

impl Default for CameraLens {
    fn default() -> Self {
        Self {
            focus_distance: 5.0,
            aperture: 2.8,
            focus_on: None,
            pull_seconds: 0.3,
            largest_blur: largest_blur(),
        }
    }
}
