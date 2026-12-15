//! What the game is doing: the title screen, the meadow, the pause, or the end after the last
//! star.
//!
//! While the game is paused, the lists of frames of the sprites stand still and the systems of
//! the game do nothing, so the picture stays as it was. On the title screen the character is
//! not shown, and the camera drifts over the meadow.

use vibe_engine::prelude::*;

use crate::field::depth;
use crate::hero::{Facing, Hero, START};
use crate::stars::{self, Score, StarSprite};

/// What the game is doing. The game starts on the title screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The title screen: the meadow and its stars behind it, without the character.
    #[default]
    Title,
    /// The character walks through the meadow.
    Playing,
    /// The pause menu is shown over the meadow, which stands still.
    Paused,
    /// The character took the last star: a call and a message, then the title screen.
    AllFound,
}
resource!(Mode);

/// The time of a round, which goes on only while it is played, and the time since the last
/// star.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Round {
    /// Seconds played since the start.
    pub played: f32,
    /// Seconds since the last star.
    pub since_found: f32,
}
resource!(Round);

/// How long the message after the last star is shown before the title screen comes back, in
/// seconds.
pub const ALL_FOUND_SECONDS: f32 = 4.0;

/// What a new round puts back: the stars and their sparks, and the character.
pub type Fresh<'w, 's> = (
    Query<'w, 's, Entity, With<StarSprite>>,
    Query<
        'w,
        's,
        (
            &'static mut Transform,
            &'static mut Hero,
            &'static mut SpriteAnimation,
        ),
    >,
);

/// Starts a round: the stars come back and the score counts from 0, the character stands at
/// the start and looks down, and the time is zero. Before the meadow is played, and before
/// the title screen, so that the meadow behind it has all its stars.
pub(crate) fn new_round(
    commands: &mut Commands,
    score: &mut Score,
    (stars, heroes): &mut Fresh<'_, '_>,
) {
    for star in stars.iter() {
        commands.despawn(star);
    }
    stars::put_stars(commands, score);
    for (mut transform, mut hero, mut animation) in heroes.iter_mut() {
        transform.position = START.extend(depth(START.y));
        hero.facing = Facing::Down;
        animation.play("stand_down");
    }
    commands.insert_resource(Round::default());
}

/// Stops the lists of frames while the game is paused, and hides the character on the title
/// screen.
pub(crate) fn hold_still(
    mode: Res<Mode>,
    mut animations: Query<&mut SpriteAnimation>,
    mut heroes: Query<&mut Sprite, With<Hero>>,
) {
    let paused = *mode == Mode::Paused;
    for mut animation in &mut animations {
        if animation.paused != paused {
            animation.paused = paused;
        }
    }
    let shown = *mode != Mode::Title;
    for mut sprite in &mut heroes {
        if sprite.visible != shown {
            sprite.visible = shown;
        }
    }
}

/// Counts the time played, and goes back to the title screen a while after the last star.
pub(crate) fn count_time(
    time: Res<Time>,
    (mut mode, mut round, mut score): (ResMut<Mode>, ResMut<Round>, ResMut<Score>),
    mut commands: Commands,
    mut fresh: Fresh<'_, '_>,
) {
    match *mode {
        Mode::Playing => round.played += time.delta_secs(),
        Mode::AllFound => round.since_found += time.delta_secs(),
        Mode::Title | Mode::Paused => {}
    }
    if *mode == Mode::AllFound && round.since_found >= ALL_FOUND_SECONDS {
        new_round(&mut commands, &mut score, &mut fresh);
        *mode = Mode::Title;
    }
}
