//! A yard as a world, in a pack that a game reads through a gate, for the tests of loading
//! that does not stop a frame (REQ-SCENE-039).
//!
//! The yard has three walls that are too long for the grid, so they are always loaded,
//! each a unit of its own. It has five units in one cell, at x and z of 1 to 5; the third
//! is an entity with two entities under it. The first wall has a lock that names the last
//! wall, and the first unit of the cell one that names the last unit.

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use serde_json::json;
use vibe_engine::assets::AssetReader;
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{Cell, SceneDocument};

use super::{block, game_reading, id, names, point, scene, sources, with, worlds, Pack, DISTANCES};

pub const YARD: &str = "worlds/yard.vscene";
pub const WALLS: [&str; 3] = ["Wall A", "Wall B", "Wall C"];
pub const THE_CELL: Cell = Cell {
    level: 0,
    x: 0,
    z: 0,
};

pub fn yard() -> SceneDocument {
    let wall = |number, name, z| block(number, name, 0.0, z, [100.0, 1.0, 1.0]);
    let lock = |entity, key| with(entity, "Lock", json!({ "key": id(key) }));
    let entities = vec![
        // Each of the two locks names an entity of a later unit of its part.
        lock(wall(1, "Wall A", 60.0), 3),
        wall(2, "Wall B", 70.0),
        wall(3, "Wall C", 80.0),
        lock(point(11, "One", 1.0, 1.0), 15),
        point(12, "Two", 2.0, 2.0),
        // Written before the entity that it is under.
        point(16, "Leaf", 0.0, 0.0).with_parent(id(13)),
        point(13, "Three", 3.0, 3.0),
        point(17, "Twig", 0.0, 0.0).with_parent(id(16)),
        point(14, "Four", 4.0, 4.0),
        point(15, "Five", 5.0, 5.0),
    ];
    scene("Yard", entities)
}

pub fn pack() -> Pack {
    let from = sources(vec![(YARD, yard())]);
    let pack = Pack::build(&[], worlds(&[YARD]), &from).expect("the pack is built");
    let header = &pack.report.worlds[0].header;
    assert_eq!(header.cells.len(), 1);
    assert_eq!(
        (header.cells[0].cell, header.cells[0].entities),
        (THE_CELL, 7)
    );
    pack
}

/// A gate in front of a reader: a read waits while the gate is closed, but not longer than
/// ten seconds, so that a read on the main thread makes the test fail and not hang.
#[derive(Clone, Default)]
pub struct Gate {
    /// The number of reads that pass before the gate is closed. `None` when it is open.
    passing: Arc<(Mutex<Option<u32>>, Condvar)>,
    /// The name and the thread of each read.
    reads: Arc<Mutex<Vec<(String, ThreadId)>>>,
}

impl Gate {
    pub fn set(&self, closed: bool) {
        self.let_pass(closed.then_some(0));
    }

    /// Lets one read pass, and is closed after it.
    pub fn let_one_pass(&self) {
        self.let_pass(Some(1));
    }

    fn let_pass(&self, reads: Option<u32>) {
        let (lock, changed) = &*self.passing;
        *lock.lock().expect("the gate") = reads;
        changed.notify_all();
    }

    /// `reader` behind this gate.
    pub fn in_front_of(&self, reader: AssetReader) -> AssetReader {
        let gate = self.clone();
        AssetReader::new(move |file: &Path| {
            let read = (file.to_string_lossy().into_owned(), thread::current().id());
            gate.reads.lock().expect("the reads").push(read);
            let (lock, opened) = &*gate.passing;
            let passing = lock.lock().expect("the gate");
            let wait = Duration::from_secs(10);
            let is_closed = |passing: &mut Option<u32>| *passing == Some(0);
            let waited = opened.wait_timeout_while(passing, wait, is_closed);
            let (mut passing, _) = waited.expect("the gate");
            *passing = passing.map(|reads| reads.saturating_sub(1));
            drop(passing);
            reader.read(file)
        })
    }

    pub fn reads(&self) -> Vec<(String, ThreadId)> {
        self.reads.lock().expect("the reads").clone()
    }
}

/// A game that reads the yard through a gate, with a budget for each frame.
pub fn game(budget: Duration) -> (App, Gate) {
    let gate = Gate::default();
    let settings = WorldLoadSettings {
        budget,
        ..DISTANCES
    };
    let app = game_reading(gate.in_front_of(pack().reader()), settings);
    (app, gate)
}

pub const AT_ONCE: Duration = Duration::from_secs(1);

pub fn state(app: &App, world: WorldRequest) -> WorldState {
    app.world().resource::<Worlds>().state(world)
}

pub fn cell_state(app: &App, world: WorldRequest) -> CellState {
    app.world().resource::<Worlds>().cell(world, THE_CELL)
}

pub fn is_ready(app: &App, world: WorldRequest) -> bool {
    app.world().resource::<Worlds>().is_ready(world)
}

/// Runs frames until the running world has more named entities than `before`, and gives
/// their names. The thread has then finished a read, and the frame took it.
pub fn until_more(app: &mut App, before: usize) -> Vec<String> {
    for _ in 0..50_000 {
        app.update();
        let now = names(app);
        if now.len() > before {
            return now;
        }
        thread::sleep(Duration::from_micros(200));
    }
    panic!("nothing appeared");
}

/// The names of the units of the cell, as they appear one after another.
pub fn after_units(units: usize) -> Vec<String> {
    let in_order: [&[&str]; 5] = [
        &["One"],
        &["Two"],
        &["Leaf", "Three", "Twig"],
        &["Four"],
        &["Five"],
    ];
    let there = in_order.iter().take(units).flat_map(|unit| unit.iter());
    let mut names: Vec<String> = there.chain(&WALLS).map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}
