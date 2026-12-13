//! A world of plots, as a pack in memory and as a pack in files, and games that open it.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use vibe_engine::core::{App, Clock};
use vibe_engine::prelude::*;
use vibe_engine::scene::{Cell, SceneDocument};

use crate::town_pack::{
    block, cell, game_reading, id, point, scene, sources, with, worlds, Door, Lock, Pack, DISTANCES,
};

pub const PLOTS: &str = "worlds/plots.vscene";
pub const ALWAYS: &str = "worlds/plots.vscene/always.vscene";

/// A place that is far from every plot.
pub const FAR: (f32, f32) = (0.0, 1000.0);

/// The doors under each block of a plot.
#[derive(Clone, Copy)]
pub struct Doors {
    pub under_a_block: u128,
    /// The length of the name of a door. A name of more than four letters is text that
    /// no compression makes much shorter, so that the plot is large in the pack too.
    pub name_length: usize,
}

impl Doors {
    /// Doors with the name `Door`.
    pub fn plain(under_a_block: u128) -> Self {
        Self {
            under_a_block,
            name_length: 4,
        }
    }

    /// Many doors with long names: a plot of about 140 kB in a pack.
    pub const HEAVY: Self = Self {
        under_a_block: 60,
        name_length: 400,
    };
}

/// The name of the next door: `Door`, or letters that a fixed series of numbers gives.
fn door_name(length: usize, seed: &mut u64) -> String {
    if length <= 4 {
        return "Door".to_owned();
    }
    let mut letter = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        char::from(b'a' + (*seed >> 40) as u8 % 26)
    };
    (0..length).map(|_| letter()).collect()
}

/// A world of plots in a row, 50 apart, so that a load point in a plot is near no other.
/// A plot is nine blocks in one cell of level 0, each with doors under it: `doors` gives
/// them for each plot. A hall that is too long for the grid is always loaded.
pub fn plots(count: u128, doors: impl Fn(u128) -> Doors) -> SceneDocument {
    let mut entities = vec![block(1, "Hall", 0.0, -200.0, [100.0, 1.0, 1.0])];
    let mut next = 2;
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    for plot in 0..count {
        let Doors {
            under_a_block,
            name_length,
        } = doors(plot);
        for spot in 0..9 {
            let x = plot as f32 * 50.0 + 2.0 + (spot % 3) as f32 * 3.0;
            let z = 2.0 + (spot / 3) as f32 * 3.0;
            let first = next;
            let name = format!("Block {plot}.{spot}");
            entities.push(block(first, &name, x, z, [1.0, 1.0, 1.0]));
            next += 1;
            for number in 0..under_a_block {
                let name = door_name(name_length, &mut seed);
                let door = point(next, &name, 0.0, 0.0).with_parent(id(first));
                entities.push(with(door, "Door", json!({ "open": number % 2 == 0 })));
                next += 1;
            }
        }
    }
    scene("Plots", entities)
}

/// The cell of a plot.
pub fn cell_of(plot: i32) -> Cell {
    cell(0, plot * 5, 0)
}

/// The name of the entry of the pack that has the cell of a plot.
pub fn entry_of(plot: i32) -> String {
    format!("{PLOTS}/cells/0/{}_0.vscene", plot * 5)
}

/// The middle of a plot.
pub fn middle_of(plot: i32) -> (f32, f32) {
    (plot as f32 * 50.0 + 5.0, 5.0)
}

pub fn pack_of(world: SceneDocument) -> Pack {
    let from = sources(vec![(PLOTS, world)]);
    Pack::build(&[], worlds(&[PLOTS]), &from).expect("the pack is built")
}

/// Gives every frame of a game the same length, in which the fixed step runs once. The
/// lists of the engine are then emptied in every frame, and not when the clock of the
/// machine says so.
pub fn even_frames(mut app: App) -> App {
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));
    app
}

/// A game that reads the pack from memory.
pub fn game(pack: &Pack) -> App {
    even_frames(game_reading(pack.reader(), DISTANCES))
}

/// A pack that is two files.
pub struct Files {
    pub pack: PathBuf,
    pub index: PathBuf,
}

impl Files {
    /// Writes a pack into the folder of the test program, under a name of its own.
    pub fn write(name: &str, pack: &Pack) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("world_memory");
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let files = Self {
            pack: folder.join(format!("{name}.vpack")),
            index: folder.join(format!("{name}.vidx")),
        };
        std::fs::write(&files.pack, &pack.pack).expect("the pack is written");
        std::fs::write(&files.index, &pack.index).expect("the index is written");
        files
    }

    /// The size of the pack file.
    pub fn bytes(&self) -> usize {
        let file = std::fs::metadata(&self.pack).expect("the pack file is there");
        file.len() as usize
    }

    /// A game that reads the pack from its files.
    pub fn game(&self) -> App {
        self.game_with(DISTANCES)
    }

    /// A game that reads the pack from its files, with settings for the loading.
    pub fn game_with(&self, settings: WorldLoadSettings) -> App {
        let game = game_of_the_tests().resource(settings);
        even_frames(game.scene_pack(&self.pack, &self.index).into_app())
    }
}

/// A game with the component types of the worlds of the tests, and no pack.
pub fn game_of_the_tests() -> Game {
    Game::new()
        .register_component::<Door>("Door")
        .register_component::<Lock>("Lock")
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.pack);
        let _ = std::fs::remove_file(&self.index);
    }
}
