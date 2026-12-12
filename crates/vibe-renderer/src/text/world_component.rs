//! The component that puts a text at an entity in the world (REQ-TEXT-006,
//! `docs/decisions/ADR-0021-text-in-the-world.md`).

use serde::{Deserialize, Serialize};

use super::{ScreenPlace, TextLook};

/// A text in the 3D world, at the place of its entity.
///
/// It follows the position, the rotation and the scale of the entity and its parents. Without
/// a rotation it is read from +Z: to the right is +X, and up is +Y. Exposure, tone mapping and
/// fog change it as they change any surface.
///
/// The lengths of the look are in the units of the world, so a size of 0.3 gives lines that
/// are 0.3 units high. With [`TextUnits::Screen`] they are those of the window size, as for a
/// [`TextOnScreen`](super::TextOnScreen).
///
/// ```
/// use vibe_renderer::{ScreenPlace, TextInWorld, TextLook};
///
/// // A sign, lit by the scene.
/// let sign = TextInWorld::new("Harbour").with_look(TextLook::new(0.3));
///
/// // The name above a character: 18 units of the window high at every distance.
/// let look = TextLook::new(18.0).with_outline(1.5, [0.0, 0.0, 0.0, 1.0]);
/// let name = TextInWorld::new("Ada")
///     .with_look(look)
///     .with_anchor(ScreenPlace::Bottom)
///     .facing_camera()
///     .sized_on_screen()
///     .shining(1.0);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextInWorld {
    /// The text. `\n` starts a new line.
    pub text: String,
    /// What the text looks like. An outline is at most [`MAX_WORLD_TEXT_OUTLINE`] times as
    /// wide as the size of the font.
    pub look: TextLook,
    /// The point of the box around the text that is at the place of the entity: at `Bottom`,
    /// the text stands on it.
    pub anchor: ScreenPlace,
    /// Where the text is turned to.
    pub facing: TextFacing,
    /// What the lengths of the look are measured in.
    pub units: TextUnits,
    /// Where the light of the text comes from.
    pub light: TextLight,
    /// Whether solid objects in front of the text hide it. A text that they do not hide is in
    /// front of every text that they do.
    pub hidden_by_objects: bool,
    /// Whether the text is drawn. A text that is not drawn costs nothing.
    pub visible: bool,
}
vibe_core::component!(TextInWorld);

/// The widest outline of a text in the world, as a part of the size of its font.
pub const MAX_WORLD_TEXT_OUTLINE: f32 = 0.15;

/// Where a text in the world is turned to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextFacing {
    /// Where its entity is turned to. From behind, it is seen mirrored.
    #[default]
    Entity,
    /// To the camera, upright on the screen. The rotation of its entity does not matter.
    Camera,
}

/// What the lengths of a text in the world are measured in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextUnits {
    /// In the units of the world: the text is smaller on the screen when it is farther away.
    #[default]
    World,
    /// In the units of the window size, times the scale of the display: the text has the same
    /// size on the screen at every distance. The scale of the entity multiplies it.
    Screen,
}

/// Where the light of a text in the world comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TextLight {
    /// From the lights, the sky and the surroundings of the scene, as that of a matt surface.
    #[default]
    Scene,
    /// From itself: the colour times this strength, in the dark too. More than 1 is brighter
    /// than white and glows when bloom is on. It does not light the objects around it.
    Own(f32),
}

impl Default for TextInWorld {
    fn default() -> Self {
        Self {
            text: String::new(),
            look: TextLook::default(),
            anchor: ScreenPlace::Center,
            facing: TextFacing::default(),
            units: TextUnits::default(),
            light: TextLight::default(),
            hidden_by_objects: true,
            visible: true,
        }
    }
}

impl TextInWorld {
    /// A text whose middle is at its entity, with the default [`TextLook`]: give it one with
    /// [`Self::with_look`], as the default size of 20 is very large in the world.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Sets what the text looks like.
    #[must_use]
    pub fn with_look(mut self, look: TextLook) -> Self {
        self.look = look;
        self
    }

    /// Sets the point of the text that is at the place of the entity.
    #[must_use]
    pub fn with_anchor(mut self, anchor: ScreenPlace) -> Self {
        self.anchor = anchor;
        self
    }

    /// Turns the text to the camera.
    #[must_use]
    pub fn facing_camera(mut self) -> Self {
        self.facing = TextFacing::Camera;
        self
    }

    /// Gives the text the same size on the screen at every distance.
    #[must_use]
    pub fn sized_on_screen(mut self) -> Self {
        self.units = TextUnits::Screen;
        self
    }

    /// Lets the text shine on its own, with a strength.
    #[must_use]
    pub fn shining(mut self, strength: f32) -> Self {
        self.light = TextLight::Own(strength);
        self
    }

    /// Draws the text also where objects are in front of it.
    #[must_use]
    pub fn over_objects(mut self) -> Self {
        self.hidden_by_objects = false;
        self
    }
}
