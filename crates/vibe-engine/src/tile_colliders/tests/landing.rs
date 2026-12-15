//! Bodies land on the tiles, and slide along floors and walls of many tiles without
//! catching (REQ-PHYS-029, criteria 2 and 3).

use glam::Vec2;

use super::{app, grid, place, push, spawn_body, spawn_layer, steps, HALF};

/// Eight columns and four rows, at the upper left corner 0, 4: the lowest row is a floor
/// whose top is at y = 1, with a gap in columns 5 and 6.
const FLOOR: &str = ". . . . . . . .
                     . . . . . . . .
                     . . . . . . . .
                     0 0 1 2 0 . . 0";

#[test]
fn req_phys_029_a_body_falls_onto_the_tiles_and_lies_on_them() {
    let mut app = app();
    spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 4.0));
    let on_floor = spawn_body(&mut app, Vec2::new(2.5, 3.5));
    let over_gap = spawn_body(&mut app, Vec2::new(6.0, 3.5));

    steps(&mut app, 60);

    let landed = place(&app, on_floor);
    assert!((landed.y - HALF.y - 1.0).abs() < 0.01, "{landed}");
    assert!((landed.x - 2.5).abs() < 1e-3, "{landed}");
    assert!(place(&app, over_gap).y < 0.0, "it fell through the gap");
}

/// A row of 48 tiles of several cells, whose top is at y = 0.
fn long_floor() -> String {
    let cells = ["0", "1", "2", "3x", "4r"];
    let row: Vec<&str> = (0..48).map(|column| cells[column % cells.len()]).collect();
    row.join(" ")
}

/// How many of the steps in which the body is pushed at `speed` it moves less than 90% of
/// the way that the speed asks for.
fn slowed_steps(speed: f32) -> u32 {
    let mut app = app();
    spawn_layer(&mut app, grid(&long_floor()), Vec2::new(0.0, 1.0));
    let body = spawn_body(&mut app, Vec2::new(1.0, HALF.y + 0.001));
    steps(&mut app, 10);
    let mut slowed = 0;
    let mut before = place(&app, body);
    // About 40 tiles.
    for _ in 0..(40.0 * 60.0 / speed) as u32 {
        push(&mut app, body, speed);
        steps(&mut app, 1);
        let now = place(&app, body);
        if now.x - before.x < 0.9 * speed / 60.0 {
            slowed += 1;
        }
        assert!(now.y > 0.0, "the body fell into the floor at {now}");
        before = now;
    }
    slowed
}

#[test]
fn req_phys_029_a_body_slides_over_a_floor_of_many_tiles_without_catching() {
    // A collider for each tile stops the same body dead at the first seam from 15 a second
    // on (ADR-0108).
    for speed in [6.0, 15.0, 30.0] {
        assert_eq!(slowed_steps(speed), 0, "at {speed} a second");
    }
}

#[test]
fn req_phys_029_a_body_slides_down_a_wall_without_catching() {
    // A wall in column 1, with rows of other lengths to the right of it. Boxes that join
    // the tiles of each row would meet at the face of the wall.
    let rows: Vec<String> = (0..30)
        .map(|row| {
            let length = 1 + row % 4;
            let tiles = (0..6).map(|column| {
                if (1..=length).contains(&column) {
                    "0"
                } else {
                    "."
                }
            });
            tiles.collect::<Vec<_>>().join(" ")
        })
        .collect();
    let mut app = app();
    spawn_layer(&mut app, grid(&rows.join("\n")), Vec2::new(0.0, 30.0));
    // Against the face of the wall, at x = 1, and a body that falls in the open beside it.
    let along_wall = spawn_body(&mut app, Vec2::new(1.0 - HALF.x - 0.001, 28.0));
    let in_the_open = spawn_body(&mut app, Vec2::new(-20.0, 28.0));
    steps(&mut app, 1);

    for _ in 0..60 {
        push(&mut app, along_wall, 6.0);
        steps(&mut app, 1);
    }

    let (wall, open) = (place(&app, along_wall), place(&app, in_the_open));
    assert!((wall.y - open.y).abs() < 0.05, "{wall} {open}");
    assert!(open.y < 15.0, "{open}");
    assert!((wall.x - (1.0 - HALF.x)).abs() < 0.01, "{wall}");
}
