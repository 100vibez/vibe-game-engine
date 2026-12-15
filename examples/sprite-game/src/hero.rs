//! The character: it walks where the keys say, plays the list of its direction, and is heard
//! at each footfall.

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::prelude::*;

use crate::mode::Mode;
use crate::sound::{self, Effect};
use crate::{field, WALK};

/// Where the character stands at the start of a round: where the scene puts it.
pub const START: Vec2 = Vec2::new(19.5, 11.0);

/// The frames of a list of walking at which a foot comes down: the frames 0 and 2 of four.
const FOOTFALLS: [usize; 2] = [0, 2];

/// How near the middle of its feet comes to the left and right edge of the field, to the
/// lower edge and to the upper edge, in units of the world: up to the trees and bushes there.
const EDGE_X: f32 = 2.0;
const EDGE_LOW: f32 = 0.75;
const EDGE_HIGH: f32 = 2.0;

/// The character. The scene gives it to an entity, with its speed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct Hero {
    /// Units of the world in a second.
    pub speed: f32,
    /// Where it looks. The scene does not have it.
    #[serde(skip)]
    pub facing: Facing,
    /// The frame of a list of walking that the sprite showed in the last frame, to hear each
    /// footfall once. The scene does not have it.
    #[serde(skip)]
    pub footfall: Option<usize>,
}
component!(Hero);

/// The direction in which the character looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Facing {
    Up,
    #[default]
    Down,
    Left,
    Right,
}

/// Moves the character, and chooses its list and its side. Only while the meadow is played;
/// after the last star the character stands.
pub(crate) fn walk(
    (time, mode): (Res<Time>, Res<Mode>),
    actions: Res<InputActions>,
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
    mut heroes: Query<(&mut Hero, &mut Transform, &mut Sprite, &mut SpriteAnimation)>,
) {
    if matches!(*mode, Mode::Title | Mode::Paused) {
        return;
    }
    let keys = Vec2::from(actions.vector(WALK, &keyboard, &mouse, &touches));
    let direction = if *mode == Mode::Playing {
        keys
    } else {
        Vec2::ZERO
    };
    for (mut hero, mut transform, mut sprite, mut animation) in &mut heroes {
        let way = direction * hero.speed * time.delta_secs();
        let foot = inside_field(transform.position.truncate() + way);
        transform.position = foot.extend(field::depth(foot.y));

        hero.facing = facing(direction, hero.facing);
        sprite.mirror_x = hero.facing == Facing::Left;
        animation.play(list_of(hero.facing, direction != Vec2::ZERO));
    }
}

/// A step is heard when a foot comes down while the character walks.
pub(crate) fn hear_the_feet(
    mut commands: Commands,
    mut heroes: Query<(&mut Hero, &SpriteAnimation)>,
) {
    for (mut hero, animation) in &mut heroes {
        let walks = animation.list.starts_with("walk");
        let frame = walks.then(|| animation.frame()).flatten();
        if frame == hero.footfall {
            continue;
        }
        if frame.is_some_and(|frame| FOOTFALLS.contains(&frame)) {
            sound::play(&mut commands, Effect::Step);
        }
        hero.footfall = frame;
    }
}

/// The nearest place in the field where the character can stand.
fn inside_field(foot: Vec2) -> Vec2 {
    let low = Vec2::new(EDGE_X, EDGE_LOW);
    let high = field::SIZE - Vec2::new(EDGE_X, EDGE_HIGH);
    foot.clamp(low, high)
}

/// Where the character looks when it walks in a direction. On a diagonal it looks to the side,
/// and without a direction where it looked `before`.
fn facing(direction: Vec2, before: Facing) -> Facing {
    if direction.x > 0.0 {
        Facing::Right
    } else if direction.x < 0.0 {
        Facing::Left
    } else if direction.y > 0.0 {
        Facing::Up
    } else if direction.y < 0.0 {
        Facing::Down
    } else {
        before
    }
}

/// The list of `hero.vsheet` for a direction. Left is the mirrored picture of right.
fn list_of(facing: Facing, walks: bool) -> &'static str {
    match (facing, walks) {
        (Facing::Up, false) => "stand_up",
        (Facing::Up, true) => "walk_up",
        (Facing::Down, false) => "stand_down",
        (Facing::Down, true) => "walk_down",
        (Facing::Left | Facing::Right, false) => "stand_side",
        (Facing::Left | Facing::Right, true) => "walk_side",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_character_stays_inside_the_field() {
        let middle = field::SIZE / 2.0;
        assert_eq!(inside_field(middle), middle);
        assert_eq!(inside_field(Vec2::splat(-5.0)), Vec2::new(2.0, 0.75));
        assert_eq!(inside_field(Vec2::splat(500.0)), Vec2::new(38.0, 22.0));
    }

    #[test]
    fn it_looks_where_it_walks_and_stays_so_when_it_stands() {
        let before = Facing::Up;
        assert_eq!(facing(Vec2::X, before), Facing::Right);
        assert_eq!(facing(Vec2::new(-0.7, 0.7), before), Facing::Left);
        assert_eq!(facing(Vec2::NEG_Y, before), Facing::Down);
        assert_eq!(facing(Vec2::ZERO, before), before);
    }
}
