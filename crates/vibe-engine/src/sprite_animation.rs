//! Sprites that play the lists of frames of a sheet (REQ-RND-050,
//! `docs/decisions/ADR-0044-sheets-and-frame-lists.md`).
//!
//! [`SpriteAnimation`] is the component. [`play_sprites`] writes the picture and the rectangle
//! of the [`Sprite`](vibe_renderer::Sprite) beside it.

mod play;

use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;

use play::Playing;
pub(crate) use play::{play_sprites, show_first_frames};

/// Plays a list of frames of a sheet on the [`Sprite`](vibe_renderer::Sprite) of its entity.
///
/// The engine writes `Sprite::picture` and `Sprite::rect`, and nothing else of the sprite: its
/// size, its anchor, its colour and its mirroring are those of the game. The picture is that of
/// the sheet, because the rectangles of a sheet mean nothing in another one. Until the sheet is
/// loaded, the sprite shows the picture that it has, and one without a picture is not drawn.
///
/// A list starts from its first frame when the component appears, and when [`sheet`](Self::sheet)
/// or [`list`](Self::list) changes. A change that a system of the phase `Update` makes is seen
/// in the same frame. The time is that of [`Time`](vibe_core::Time).
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_hero(mut commands: Commands) {
///     commands.spawn((
///         Transform::default(),
///         Sprite::default().with_pixels_per_unit(16.0),
///         SpriteAnimation::new("sprites/hero.vsheet", "stand"),
///     ));
/// }
///
/// fn choose_list(keyboard: Res<Keyboard>, mut heroes: Query<&mut SpriteAnimation>) {
///     for mut hero in &mut heroes {
///         if keyboard.just_pressed(KeyCode::Space) {
///             hero.play_once("attack");
///         } else if hero.looped || hero.has_ended() {
///             let walks = keyboard.pressed(KeyCode::ArrowRight);
///             hero.play(if walks { "walk" } else { "stand" });
///         }
///     }
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "SpriteAnimation": { "sheet": "sprites/hero.vsheet", "list": "walk" }
/// ```
///
/// Where the list is and whether it has ended is not written into a scene file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteAnimation {
    /// The sheet, as the path of its file against the asset root. Nothing plays without one.
    pub sheet: String,
    /// The name of the list in the sheet. Nothing plays without one.
    pub list: String,
    /// Whether the list starts again after its last frame. Otherwise the last frame stays, and
    /// [`SpriteAnimationEnded`] is sent once. Default: yes.
    pub looped: bool,
    /// The factor on the speed: with 2 the list takes half its time. With 0, a number below it
    /// or one that is not finite, the list stands still. Default: 1.
    pub speed: f32,
    /// Whether the list stands still at the frame that it shows. Default: no.
    pub paused: bool,
    #[serde(skip)]
    playing: Playing,
}
vibe_core::component!(SpriteAnimation);

impl Default for SpriteAnimation {
    fn default() -> Self {
        Self {
            sheet: String::new(),
            list: String::new(),
            looped: true,
            speed: 1.0,
            paused: false,
            playing: Playing::default(),
        }
    }
}

impl SpriteAnimation {
    /// Plays a list of a sheet again and again.
    #[must_use]
    pub fn new(sheet: impl Into<String>, list: impl Into<String>) -> Self {
        Self {
            sheet: sheet.into(),
            list: list.into(),
            ..Self::default()
        }
    }

    /// The same, but the list plays once.
    #[must_use]
    pub fn once(mut self) -> Self {
        self.looped = false;
        self
    }

    /// Sets the factor on the speed.
    #[must_use]
    pub fn with_speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Plays a list of the sheet again and again. A list that plays already goes on, so a
    /// system can call this in every frame.
    pub fn play(&mut self, list: &str) {
        if self.list != list {
            list.clone_into(&mut self.list);
        }
        self.looped = true;
    }

    /// Plays a list of the sheet once, from its first frame, also when it plays already.
    pub fn play_once(&mut self, list: &str) {
        if self.list != list {
            list.clone_into(&mut self.list);
        }
        self.looped = false;
        self.restart();
    }

    /// Starts the list again from its first frame.
    pub fn restart(&mut self) {
        self.playing.restart();
    }

    /// The frame that the sprite shows, counted from 0 in the list. `None` while nothing plays:
    /// the sheet is not loaded, or has no such list.
    #[must_use]
    pub fn frame(&self) -> Option<usize> {
        self.playing.frame()
    }

    /// Whether a list that plays once has come to its end.
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.playing.has_ended()
    }
}

/// Sent when a list of a [`SpriteAnimation`] that plays once has come to its end.
///
/// The engine sends it in the phase `Derive`, so a system of `Update` reads it in the next
/// frame. It is sent once for each time that the list plays. A list that is changed, started
/// again or removed before its end sends none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteAnimationEnded {
    /// The entity of the sprite.
    pub entity: Entity,
    /// The name of the list.
    pub list: String,
}
vibe_core::event!(SpriteAnimationEnded);
