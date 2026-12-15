//! What the colliders of a large map cost, and how a body slides over the seams of other
//! shapes (ADR-0107). A measurement, not a check:
//!
//! `cargo test -p vibe-engine --features physics-2d --lib -- --ignored --nocapture tile_collider_cost`

use std::time::{Duration, Instant};

use glam::Vec2;
use vibe_assets::Tile;
use vibe_core::{App, Transform};
use vibe_physics_2d::{Collider, ColliderShape, RigidBodyType};

use super::{app, colliders, grid, place, push, segments, spawn_body, spawn_layer, steps, HALF};
use crate::tile_layer::TileLayer;

/// The columns and the rows of the maps.
const SIZE: u32 = 256;

/// Which tiles of a map are solid.
type Solid = fn(u32, u32) -> bool;

/// A number from a column and a row that looks random.
fn hash(column: u32, row: u32) -> u32 {
    let mut x = column.wrapping_mul(0x9E37_79B1) ^ row.wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^ (x >> 12)
}

/// A level: hills of ground with caves, and platforms in the air.
fn level(column: u32, row: u32) -> bool {
    let c = column as f32;
    let top = 150.0 + 20.0 * (c / 17.0).sin() + 6.0 * (c / 5.3).sin();
    let cave = hash(column / 6, row / 4).is_multiple_of(5);
    let ground = row as f32 >= top && !cave;
    let platform =
        row % 12 == 5 && hash(column / 7, row).is_multiple_of(3) && (row as f32) < top - 4.0;
    ground || platform
}

/// Half of the tiles, at random.
fn noise(column: u32, row: u32) -> bool {
    hash(column, row).is_multiple_of(2)
}

fn text_of(solid: Solid) -> String {
    let rows: Vec<String> = (0..SIZE)
        .map(|row| {
            let tiles = (0..SIZE).map(|column| if solid(column, row) { "0" } else { "." });
            tiles.collect::<Vec<_>>().join(" ")
        })
        .collect();
    rows.join("\n")
}

/// A box: column, row, columns, rows.
type Block = [u32; 4];

/// The boxes that join the solid tiles of each row and grow down while the row below has
/// the same columns, as `examples/platformer` made them before ADR-0107, inside squares of
/// `block` tiles.
fn boxes(solid: Solid, block: u32) -> Vec<Block> {
    let corners = (0..SIZE).step_by(block as usize);
    let squares = corners
        .clone()
        .flat_map(|top| corners.clone().map(move |left| (top, left)));
    squares
        .flat_map(|(top, left)| boxes_in(solid, top, left..left + block, block))
        .collect()
}

/// The boxes of the square whose upper row is `top` and whose columns are `columns`.
fn boxes_in(solid: Solid, top: u32, columns: std::ops::Range<u32>, rows: u32) -> Vec<Block> {
    let mut done = Vec::new();
    let mut open: Vec<Block> = Vec::new();
    for row in top..top + rows {
        let reaching = runs(solid, row, columns.clone())
            .into_iter()
            .map(|(first, width)| {
                let same = open.iter().position(|b| b[0] == first && b[2] == width);
                let grown = same.map(|index| open.swap_remove(index));
                grown.map_or([first, row, width, 1], |b| [b[0], b[1], b[2], b[3] + 1])
            });
        let reaching: Vec<Block> = reaching.collect();
        done.append(&mut open);
        open = reaching;
    }
    done.append(&mut open);
    done
}

/// The solid tiles of a row that touch, as their first column and their number.
fn runs(solid: Solid, row: u32, columns: std::ops::Range<u32>) -> Vec<(u32, u32)> {
    let mut found: Vec<(u32, u32)> = Vec::new();
    for column in columns.filter(|&column| solid(column, row)) {
        match found.last_mut() {
            Some((first, width)) if *first + *width == column => *width += 1,
            _ => found.push((column, 1)),
        }
    }
    found
}

/// The median of some times, in milliseconds.
fn median(mut times: Vec<Duration>) -> f64 {
    times.sort_unstable();
    times[times.len() / 2].as_secs_f64() * 1000.0
}

/// The time of one frame with one fixed step.
fn timed(app: &mut App) -> Duration {
    let start = Instant::now();
    steps(app, 1);
    start.elapsed()
}

/// 200 balls over the map, which fall onto it.
fn spawn_balls(app: &mut App) {
    for index in 0..200 {
        let x = 1.0 + (hash(index, 7) % (SIZE - 2)) as f32;
        app.world_mut().spawn((
            Transform::from_xyz(x, SIZE as f32 + 2.0, 0.0),
            RigidBodyType::Dynamic,
            Collider::circle(0.3),
        ));
    }
}

/// The times of the frame that makes the colliders and of the next one, in which the
/// physics makes its colliders, and the median of a frame with 200 balls on the map, in
/// milliseconds.
fn first_frames_and_still(app: &mut App) -> (f64, f64, f64) {
    let made = timed(app).as_secs_f64() * 1000.0;
    let taken = timed(app).as_secs_f64() * 1000.0;
    spawn_balls(app);
    steps(app, 300);
    let still = median((0..60).map(|_| timed(app)).collect());
    (made, taken, still)
}

fn measure_outline(name: &str, solid: Solid) {
    let mut app = app();
    steps(&mut app, 1);
    let empty = median((0..30).map(|_| timed(&mut app)).collect());
    let layer = spawn_layer(&mut app, grid(&text_of(solid)), Vec2::new(0.0, SIZE as f32));
    let (made, taken, still) = first_frames_and_still(&mut app);
    let lines = colliders(&mut app, layer).len();
    let pieces = segments(&mut app, layer).len();
    // One tile in each frame, made solid or empty, at places all over the map.
    let changing = (0..60u32).map(|index| {
        let (column, row) = (hash(index, 1) % SIZE, hash(index, 2) % SIZE);
        let tile = (!solid(column, row)).then_some(Tile::new(0));
        let world = app.world_mut();
        let mut tiles = world.get_mut::<TileLayer>(layer).expect("a layer");
        tiles.set_tile(column, row, tile);
        timed(&mut app)
    });
    let changing = median(changing.collect());
    println!(
        "{name}, outline: {pieces} segments in {lines} colliders. Frames: empty {empty:.3} ms, making them \
         {made:.2} ms, the next {taken:.2} ms, with the balls {still:.3} ms, with a tile \
         changed in each {changing:.3} ms"
    );
}

fn measure_boxes(name: &str, solid: Solid) {
    let start = Instant::now();
    let found = boxes(solid, SIZE);
    let joined = start.elapsed().as_secs_f64() * 1000.0;
    let mut app = app();
    steps(&mut app, 1);
    for [column, row, columns, rows] in &found {
        let half = Vec2::new(*columns as f32, *rows as f32) / 2.0;
        let middle = Vec2::new(*column as f32 + half.x, SIZE as f32 - *row as f32 - half.y);
        let collider = Collider::cuboid(half.x, half.y).with_friction(0.0);
        app.world_mut()
            .spawn((Transform::from_position(middle.extend(0.0)), collider));
    }
    let (taken, _, still) = first_frames_and_still(&mut app);
    let tiles = (0..SIZE * SIZE)
        .filter(|i| solid(i % SIZE, i / SIZE))
        .count();
    let in_blocks = boxes(solid, 16).len();
    println!(
        "{name}: {tiles} solid tiles. Boxes of rows: {} boxes, found in {joined:.2} ms, frame \
         that makes them {taken:.2} ms, with the balls {still:.3} ms. In blocks of 16: \
         {in_blocks} boxes",
        found.len()
    );
}

/// How many of the steps in which a body is pushed at `speed` over a floor of 40 tiles at
/// y = 0, made by `floor`, it moves less than 90% of its way.
fn slowed(floor: fn(&mut App), speed: f32) -> u32 {
    let mut app = app();
    floor(&mut app);
    let body = spawn_body(&mut app, Vec2::new(0.5, HALF.y + 0.001));
    steps(&mut app, 10);
    let mut before = place(&app, body);
    let mut count = 0;
    for _ in 0..(30.0 * 60.0 / speed) as u32 {
        push(&mut app, body, speed);
        steps(&mut app, 1);
        let now = place(&app, body);
        count += u32::from(now.x - before.x < 0.9 * speed / 60.0);
        before = now;
    }
    count
}

/// A floor of 40 tiles at y = 0 from pieces of `width` tiles, each a box or the segment of
/// its top.
fn spawn_floor_pieces(app: &mut App, width: f32, as_box: bool) {
    let mut x = 0.0;
    while x < 40.0 {
        let collider = if as_box {
            Collider::cuboid(width / 2.0, 0.5)
        } else {
            let (a, b) = (Vec2::new(-width / 2.0, 0.5), Vec2::new(width / 2.0, 0.5));
            Collider::new(ColliderShape::Segment { a, b })
        };
        let middle = Transform::from_xyz(x + width / 2.0, -0.5, 0.0);
        app.world_mut().spawn((middle, collider.with_friction(0.0)));
        x += width;
    }
}

/// A floor of 40 tiles at y = 0 as one collider with a segment for each tile.
fn spawn_floor_of_segments(app: &mut App) {
    let segments = (0..40).map(|x| [Vec2::new(x as f32, 0.0), Vec2::new(x as f32 + 1.0, 0.0)]);
    let shape = ColliderShape::Segments {
        segments: segments.collect(),
    };
    let collider = Collider::new(shape).with_friction(0.0);
    app.world_mut().spawn((Transform::IDENTITY, collider));
}

fn outline_floor(app: &mut App) {
    let row = vec!["0"; 40].join(" ");
    spawn_layer(app, grid(&row), Vec2::new(0.0, 1.0));
}

#[test]
#[ignore = "a measurement"]
fn tile_collider_cost() {
    let floors: [(&str, fn(&mut App)); 5] = [
        ("the outline of the tiles", outline_floor),
        ("a box for each tile", |app| {
            spawn_floor_pieces(app, 1.0, true);
        }),
        ("boxes of 16 tiles", |app| {
            spawn_floor_pieces(app, 16.0, true);
        }),
        ("a segment for each tile", |app| {
            spawn_floor_pieces(app, 1.0, false);
        }),
        (
            "one collider of a segment for each tile",
            spawn_floor_of_segments,
        ),
    ];
    for (name, floor) in floors {
        let counts = [6.0, 15.0, 30.0].map(|speed| slowed(floor, speed));
        println!("{name}: slowed steps at 6, 15 and 30 a second: {counts:?}");
    }
    for (name, solid) in [("level", level as Solid), ("noise", noise)] {
        measure_boxes(name, solid);
        measure_outline(name, solid);
    }
}
