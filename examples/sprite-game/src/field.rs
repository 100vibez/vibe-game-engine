//! The field: a map of letters, and the sprites that it stands for.
//!
//! The map is here and not in the scene, because a scene would need an entity with a
//! transform and two components for each of its 960 squares.

use vibe_engine::prelude::*;

/// Pixels of the pictures in a unit of the world. One square of the map is one unit.
pub const PIXELS_PER_UNIT: f32 = 16.0;

/// The sheet of everything in the field.
pub const SHEET: &str = "sprites/meadow.vsheet";

/// The field from above, its far edge first.
///
/// `T` tree, `P` pine, `b` bush, `B` bush with berries, `r` rock, `m` mushroom, `o` brighter
/// grass, `d` daisies, `a` asters, `*` star, `.` grass.
pub const MAP: [&str; 24] = [
    "T.P.T.T.P.T.P.T.T.P.T.T.P.T.T.P.T.P.T.T.",
    ".P.T.P.T.T.P.T.T.P.T.P.T.T.P.T.P.T.P.T.P",
    "T..............................b.......T",
    ".......*.......d..........r......aa.....",
    "P....o.........d....b..............a*..P",
    ".........T......o...............o.......",
    "T....a........*........d....P..........T",
    "....aa......b......B...dd..b....m.......",
    "P..m.......P.......aa...........d......P",
    "...................a.......*...dd.......",
    "T......o......T........o.............r.T",
    ".....*......d......................*....",
    "P..........dd..*.........m...T.........P",
    ".....b..............................b...",
    "T..........o......d.r....a.......o.....T",
    ".......P..........dd....aa..P...........",
    "P..d.......*....b............*.....B...P",
    "...dd.........T......o......d...........",
    "T....m...............*...........P.....T",
    ".........r......aa........b.....d.......",
    "P...o.......b...a.......T......dd......P",
    "......*...................*.......m.....",
    "T.............r....m...................T",
    "bBbbBbbBbbbBbbBbbBbbbBbbBbbbBbbBbbBbbbBb",
];

/// The width and the height of the field, in units of the world. It begins at 0, 0.
pub const SIZE: Vec2 = Vec2::new(MAP[0].len() as f32, MAP.len() as f32);

/// How far behind all that stands the grass is, and the brighter grass on it.
const GRASS_Z: f32 = -2.0;
const BRIGHT_GRASS_Z: f32 = -1.0;

/// Puts the grass and what stands on it into the world. The stars are not part of it.
pub(crate) fn grow_field(mut commands: Commands) {
    for (letter, column, row) in squares() {
        let foot = foot_of(column, row);
        commands.spawn(sprite(ground_list(letter, column, row), foot, GRASS_Z));
        if letter == 'o' {
            commands.spawn(sprite("bright", foot, BRIGHT_GRASS_Z));
        }
        if let Some(list) = standing_list(letter) {
            commands.spawn(sprite(list, foot, depth(foot.y)));
        }
    }
}

/// A sprite that plays a list of [`SHEET`] and stands with the middle of its lower edge on
/// `foot`.
pub(crate) fn sprite(list: &str, foot: Vec2, z: f32) -> (Transform, Sprite, SpriteAnimation) {
    (
        Transform::from_position(foot.extend(z)),
        Sprite::default()
            .with_pixels_per_unit(PIXELS_PER_UNIT)
            .with_anchor([0.5, 1.0]),
        SpriteAnimation::new(SHEET, list),
    )
}

/// The Z of what stands at this height of the field: what is lower on the screen is nearer to
/// the camera, and so drawn in front. The whole field is less than one unit deep.
#[must_use]
pub fn depth(y: f32) -> f32 {
    -y / SIZE.y
}

/// Every square of the map: its letter, its column and its row.
fn squares() -> impl Iterator<Item = (char, usize, usize)> {
    let rows = MAP.iter().enumerate();
    rows.flat_map(|(row, line)| {
        let letters = line.chars().enumerate();
        letters.map(move |(column, letter)| (letter, column, row))
    })
}

/// The places of the stars.
pub fn stars() -> impl Iterator<Item = Vec2> {
    squares()
        .filter(|(letter, ..)| *letter == '*')
        .map(|(_, column, row)| foot_of(column, row))
}

/// The middle of the lower edge of a square, in the world. The first row of the map is the
/// highest one.
fn foot_of(column: usize, row: usize) -> Vec2 {
    Vec2::new(column as f32 + 0.5, SIZE.y - 1.0 - row as f32)
}

/// The list of what stands on a square.
fn standing_list(letter: char) -> Option<&'static str> {
    match letter {
        'T' => Some("tree"),
        'P' => Some("pine"),
        'b' => Some("bush"),
        'B' => Some("berries"),
        'r' => Some("rock"),
        'm' => Some("mushroom"),
        _ => None,
    }
}

/// The list of the ground of a square. Plain grass has four pictures, mixed by the place.
fn ground_list(letter: char, column: usize, row: usize) -> &'static str {
    match letter {
        'd' => return "daisies",
        'a' => return "asters",
        _ => {}
    }
    match ((column * 31) ^ (row * 57) ^ (column * row)) % 13 {
        0..=5 => "grass",
        6..=8 => "blades",
        9..=11 => "more_blades",
        _ => "tufts",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_as_wide_as_the_field_and_has_known_letters() {
        for (row, line) in MAP.iter().enumerate() {
            assert_eq!(line.len() as f32, SIZE.x, "row {row}");
            let unknown = line
                .chars()
                .find(|c| !".oda*".contains(*c) && standing_list(*c).is_none());
            assert_eq!(unknown, None, "row {row}");
        }
    }

    #[test]
    fn the_first_row_of_the_map_is_the_far_edge() {
        assert_eq!(foot_of(0, 0), Vec2::new(0.5, 23.0));
        assert_eq!(foot_of(39, 23), Vec2::new(39.5, 0.0));
        let first_star = stars().next();
        assert_eq!(first_star, Some(Vec2::new(7.5, 20.0)));
    }

    #[test]
    fn what_is_lower_on_the_screen_is_in_front() {
        assert!(depth(3.0) > depth(3.01));
        assert!(depth(SIZE.y) > BRIGHT_GRASS_Z - f32::EPSILON);
    }
}
