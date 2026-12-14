//! The stars: the character takes them, the score counts them, and all of them end the game.

use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;

use crate::field::{self, depth, sprite};
use crate::{hero::Hero, START_AGAIN};

/// The size of what touches, from the middle of the lower edge of a sprite, in units of the
/// world: the feet and the skirt of the character, and a star without its points.
const HERO_SIZE: Vec2 = Vec2::new(0.6, 0.6);
const STAR_SIZE: Vec2 = Vec2::new(0.7, 0.7);

/// A star that nobody has taken.
pub struct Star;
component!(Star);

/// How many stars the character has, and how many there were.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Score {
    pub taken: usize,
    pub all: usize,
}
resource!(Score);

impl Score {
    /// Whether the game is over.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.taken == self.all
    }
}

/// Puts the stars into the world, and starts counting from 0.
pub(crate) fn drop_stars(mut commands: Commands, mut score: ResMut<Score>) {
    put_stars(&mut commands, &mut score);
}

/// Starts the game again when it is over and its key goes down. The character goes on from
/// where it is.
pub(crate) fn start_again(
    mut commands: Commands,
    mut score: ResMut<Score>,
    actions: Res<InputActions>,
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
) {
    if score.is_complete() && actions.just_pressed(START_AGAIN, &keyboard, &mouse, &touches) {
        put_stars(&mut commands, &mut score);
    }
}

fn put_stars(commands: &mut Commands, score: &mut Score) {
    *score = Score::default();
    for foot in field::stars() {
        commands.spawn((Star, sprite("star", foot, depth(foot.y))));
        score.all += 1;
    }
}

/// Takes the stars that the character touches. What is left of one is a spark.
pub(crate) fn take_stars(
    mut commands: Commands,
    mut score: ResMut<Score>,
    heroes: Query<&Transform, With<Hero>>,
    mut stars: Query<(Entity, &Transform, &mut SpriteAnimation), With<Star>>,
) {
    let Some(hero) = heroes.single() else {
        return;
    };
    let hero = Area::on(hero.position.truncate(), HERO_SIZE);
    for (entity, star, mut animation) in &mut stars {
        if hero.overlaps(Area::on(star.position.truncate(), STAR_SIZE)) {
            commands.remove::<Star>(entity);
            animation.play_once("spark");
            score.taken += 1;
        }
    }
}

/// Removes each spark when its list has ended.
pub(crate) fn remove_sparks(mut commands: Commands, mut ended: EventReader<SpriteAnimationEnded>) {
    for spark in ended.read() {
        commands.despawn(spark.entity);
    }
}

/// Writes the score, and shows the message when the game is over.
pub(crate) fn show_score(score: Res<Score>, mut texts: Query<(&Name, &mut TextOnScreen)>) {
    if !score.is_changed() {
        return;
    }
    for (name, mut text) in &mut texts {
        match name.as_str() {
            "Score" => text.text = format!("Stars {} / {}", score.taken, score.all),
            "Message" => text.visible = score.is_complete(),
            _ => {}
        }
    }
}

/// A rectangle in the field.
#[derive(Debug, Clone, Copy)]
struct Area {
    low: Vec2,
    high: Vec2,
}

impl Area {
    /// A rectangle with the middle of its lower edge at `foot`.
    fn on(foot: Vec2, size: Vec2) -> Self {
        let low = foot - Vec2::new(size.x / 2.0, 0.0);
        Self {
            low,
            high: low + size,
        }
    }

    /// Whether the two have a part in common. Edges that only touch are not enough.
    fn overlaps(self, other: Self) -> bool {
        self.low.cmplt(other.high).all() && other.low.cmplt(self.high).all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32) -> Area {
        Area::on(Vec2::new(x, y), Vec2::ONE)
    }

    #[test]
    fn rectangles_overlap_when_they_have_a_part_in_common() {
        let here = square(5.0, 5.0);
        for (x, y) in [(5.0, 5.0), (5.9, 5.0), (4.1, 5.9), (5.0, 4.1)] {
            assert!(here.overlaps(square(x, y)), "{x} {y}");
            assert!(square(x, y).overlaps(here), "{x} {y}");
        }
        for (x, y) in [(6.0, 5.0), (3.9, 5.0), (5.0, 6.0), (5.9, 6.1)] {
            assert!(!here.overlaps(square(x, y)), "{x} {y}");
            assert!(!square(x, y).overlaps(here), "{x} {y}");
        }
    }

    #[test]
    fn a_small_rectangle_inside_a_large_one_overlaps_it() {
        let large = Area::on(Vec2::ZERO, Vec2::splat(10.0));
        let small = Area::on(Vec2::new(1.0, 3.0), Vec2::splat(0.1));
        assert!(large.overlaps(small) && small.overlaps(large));
    }
}
