//! A measurement for REQ-SCENE-039, not a test of a criterion: a load point crosses a world
//! of 100 000 entities, and the longest frame is printed. It is ignored, and run by hand:
//!
//! ```text
//! cargo test --release -p vibe-engine --test world_crossing -- --ignored --nocapture
//! ```
//!
//! The world is a square field with 20 000 units of content at places that a fixed
//! series of numbers gives. A unit is a cube with four entities under it, each with a
//! component of the game. The grid is the default one, with cells of 128 units at level 0.
//! Two fields are crossed: one of 3200 units, with 148 entities in a cell on average, and
//! one of 1000 units, with 1235. The game has no window and no renderer.
//!
//! The load point goes along the middle of the field, 4 units in each frame, and a frame
//! is given 1/60 of a second: the test sleeps for what is left of it.

mod town_pack;

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use town_pack::{
    block, game_reading, id, load_point, loaded, move_to, open, point, scene, sources, with, Pack,
};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{Cell, SceneDocument};
use vibe_engine::ScenePackSettings;

const FIELD: &str = "worlds/field.vscene";
const UNITS: u128 = 20_000;
const STEP: f32 = 4.0;
const FRAME: Duration = Duration::from_micros(16_667);

/// A field with this half of its side.
fn field(half: f32) -> SceneDocument {
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut place = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let part = (seed >> 40) as f32 / (1u64 << 24) as f32;
        part * 2.0 * half - half
    };
    let mut entities = Vec::new();
    for unit in 0..UNITS {
        let first = unit * 5 + 1;
        let (x, z) = (place(), place());
        let name = format!("Block {unit}");
        entities.push(block(first, &name, x, z, [2.0, 2.0, 2.0]));
        for part in 1..5 {
            let door = point(first + part, "Door", 0.1 * part as f32, 0.0);
            let door = door.with_parent(id(first));
            entities.push(with(door, "Door", json!({ "open": part % 2 == 0 })));
        }
    }
    scene("Field", entities)
}

fn pack(half: f32) -> Pack {
    let settings = ScenePackSettings {
        worlds: vec![FIELD.to_owned()],
        ..Default::default()
    };
    let from = sources(vec![(FIELD, field(half))]);
    let pack = Pack::build(&[], settings, &from).expect("the pack is built");
    let header = &pack.report.worlds[0].header;
    let entities: u32 = header.cells.iter().map(|cell| cell.entities).sum();
    println!(
        "a field of {} units: {entities} entities in {} cells, a pack of {} bytes",
        2.0 * half,
        header.cells.len(),
        pack.pack.len()
    );
    pack
}

/// One frame of a crossing.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // It is printed.
struct Frame {
    number: usize,
    took: Duration,
    cells_loaded: usize,
    cells_removed: usize,
    cells_loading: usize,
}

/// What one crossing of the field showed.
#[derive(Debug)]
#[allow(dead_code)] // It is printed.
struct Crossing {
    frames: usize,
    /// The time until the world was open and the cells around the start were loaded.
    start: Duration,
    median: Duration,
    /// The frame that 99 of 100 frames are not longer than.
    of_99_in_100: Duration,
    longest: [Frame; 3],
    /// The longest frame of those in which no cell was removed.
    longest_without_removal: Option<Frame>,
    cells_loaded: usize,
    cells_removed: usize,
    /// The most frames that a cell was loading.
    longest_loading: u32,
    loaded_at_the_end: usize,
}

fn key(cell: Cell) -> (u32, i32, i32) {
    (cell.level, cell.x, cell.z)
}

/// A game with the field open, a load point at `x` on the middle line, and the cells
/// around the point loaded. Gives also the time that this took.
fn at_the_start(
    pack: &Pack,
    x: f32,
    settings: WorldLoadSettings,
) -> (App, WorldRequest, Entity, Duration) {
    let mut app = game_reading(pack.reader(), settings);
    let field = open(&mut app, FIELD);
    let point = load_point(&mut app, x, 0.0);
    let started = Instant::now();
    loop {
        app.update();
        if app.world().resource::<Worlds>().is_ready(field) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(120), "not ready");
    }
    let start = started.elapsed();
    // Some frames in which nothing is loaded, so that the first frames of the path do not
    // have the work that follows the loading at the start.
    for _ in 0..30 {
        app.update();
        thread::sleep(FRAME);
    }
    (app, field, point, start)
}

/// Moves a load point from `-reach` to `reach` along the middle of the field.
fn cross(pack: &Pack, reach: f32, settings: WorldLoadSettings) -> Crossing {
    let (mut app, field, point, start) = at_the_start(pack, -reach, settings);
    let mut frames = Vec::new();
    let mut loading: HashMap<(u32, i32, i32), u32> = HashMap::new();
    let mut before = loaded(&app, field);
    let mut x = -reach;
    while x < reach {
        x += STEP;
        move_to(&mut app, point, x, 0.0);
        let frame = Instant::now();
        app.update();
        let took = frame.elapsed();
        let now = loaded(&app, field);
        frames.push(Frame {
            number: frames.len(),
            took,
            cells_loaded: now.iter().filter(|cell| !before.contains(cell)).count(),
            cells_removed: before.iter().filter(|cell| !now.contains(cell)).count(),
            cells_loading: count_loading(&app, field, &mut loading),
        });
        before = now;
        thread::sleep(FRAME.saturating_sub(took));
    }

    let mut by_time = frames.clone();
    by_time.sort_by_key(|frame| std::cmp::Reverse(frame.took));
    let quiet = by_time.iter().find(|frame| frame.cells_removed == 0);
    Crossing {
        frames: frames.len(),
        start,
        median: by_time[frames.len() / 2].took,
        of_99_in_100: by_time[frames.len() / 100].took,
        longest: [by_time[0], by_time[1], by_time[2]],
        longest_without_removal: quiet.copied(),
        cells_loaded: frames.iter().map(|frame| frame.cells_loaded).sum(),
        cells_removed: frames.iter().map(|frame| frame.cells_removed).sum(),
        longest_loading: loading.values().copied().max().unwrap_or(0),
        loaded_at_the_end: before.len(),
    }
}

/// Adds one to the count of each cell that is loading in this frame, and gives the number
/// of those cells. A cell that is loaded twice has the frames of both times; the path of
/// the measurement loads a cell once.
fn count_loading(
    app: &App,
    world: WorldRequest,
    loading: &mut HashMap<(u32, i32, i32), u32>,
) -> usize {
    let cells = app.world().resource::<Worlds>().cells(world);
    let cells = cells.into_iter();
    let now = cells.filter(|(_, state)| matches!(state, CellState::Loading));
    now.map(|(cell, _)| *loading.entry(key(cell)).or_default() += 1)
        .count()
}

#[test]
#[ignore = "a measurement of about a minute; see the top of the file"]
fn req_scene_039_measurement_a_load_point_crosses_a_world() {
    let default = WorldLoadSettings::default();
    let in_one_frame = WorldLoadSettings {
        budget: Duration::from_secs(10),
        ..default
    };
    let everything = WorldLoadSettings {
        load_distance: 1.0e9,
        ..default
    };
    let runs = [
        ("cells load on the way, budget 2 ms", default),
        ("cells load on the way, no budget", in_one_frame),
        ("everything loaded before", everything),
    ];
    // The half of the side of each field, and how far from its middle the path goes.
    for (half, reach) in [(1600.0, 1500.0), (500.0, 400.0)] {
        let pack = pack(half);
        for (name, settings) in runs {
            let crossing = cross(&pack, reach, settings);
            println!("{name}: {crossing:#?}");
            assert!(crossing.loaded_at_the_end > 0);
        }
    }
}
