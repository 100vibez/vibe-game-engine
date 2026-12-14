//! The character: it walks where the keys say, and plays the list of its direction.

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::prelude::*;

use crate::{field, WALK};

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

/// Moves the character, and chooses its list and its side.
pub(crate) fn walk(
    time: Res<Time>,
    actions: Res<InputActions>,
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
    mut heroes: Query<(&mut Hero, &mut Transform, &mut Sprite, &mut SpriteAnimation)>,
) {
    let direction = Vec2::from(actions.vector(WALK, &keyboard, &mouse, &touches));
    for (mut hero, mut transform, mut sprite, mut animation) in &mut heroes {
        let way = direction * hero.speed * time.delta_secs();
        let foot = inside_field(transform.position.truncate() + way);
        transform.position = foot.extend(field::depth(foot.y));

        hero.facing = facing(direction, hero.facing);
        sprite.mirror_x = hero.facing == Facing::Left;
        animation.play(list_of(hero.facing, direction != Vec2::ZERO));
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
