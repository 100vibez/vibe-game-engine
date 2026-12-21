//! The bytes that a game has in use for a world (criteria 4 to 6), counted by the
//! allocator of the program.

use vibe_engine::core::App;
use vibe_engine::prelude::*;

use crate::alone;
use crate::counted::{count_the_most_from_now, in_use, most};
use crate::plots::{cell_of, game, middle_of, pack_of, plots, Doors, Files, FAR, PLOTS};
use crate::town_pack::{load_point, loaded, move_to, open, run};

/// Moves the load point and runs the game until the cells have followed.
fn go_to(app: &mut App, world: WorldRequest, point: Entity, place: (f32, f32)) {
    move_to(app, point, place.0, place.1);
    run(app, &[world]);
}

/// What a table of the engine may take once, long after the first load: a hash table
/// grows one time when its emptied places are used up. Measured: 64 bytes.
const SETTLING: usize = 4096;

/// Criterion 4: one cell is loaded and removed a thousand times. The memory in use does
/// not grow with the number of times, and what stays after a removal is less than two
/// loaded cells take.
///
/// It is not the same after the first time and after the last: the lists of the engine
/// get their size in the first times, and keep it. Measured for this cell, which takes
/// 58 kB while it is loaded: 68 kB more than before the first load after the first
/// removal, 79 kB after the second, and 81 kB from the hundredth on.
#[test]
fn req_scene_041_a_cell_that_is_loaded_and_removed_a_thousand_times_takes_no_more_each_time() {
    let _alone = alone();
    let mut app = game(&pack_of(plots(4, |_| Doors::plain(4))));
    let world = open(&mut app, PLOTS);
    let point = load_point(&mut app, FAR.0, FAR.1);
    run(&mut app, &[world]);
    let without = in_use();
    let mut with_the_cell = 0;
    let mut after = Vec::with_capacity(1000);

    for time in 0..1000 {
        go_to(&mut app, world, point, middle_of(0));
        assert_eq!(loaded(&app, world), [cell_of(0)]);
        if time == 0 {
            with_the_cell = in_use();
        }
        go_to(&mut app, world, point, FAR);
        assert_eq!(loaded(&app, world), []);
        after.push(in_use());
    }

    let cell = with_the_cell - without;
    assert!(cell > 20_000, "the cell is large enough to be told: {cell}");
    let (hundredth, last) = (after[99], after[999]);
    assert!(
        last <= hundredth + SETTLING,
        "{hundredth} bytes after the hundredth time, {last} after the last"
    );
    let stays = last - without;
    assert!(
        stays < 2 * cell,
        "{stays} bytes stay, and the cell takes {cell}"
    );
}

/// Two packs of the same forty plots. In the heavy one every plot but the first is about
/// 400 times larger.
///
/// The files have the name of the test in theirs: each test can run in a program of its
/// own, at the same time as another.
fn light_and_heavy(test: &str) -> (Files, Files) {
    let light = pack_of(plots(40, |_| Doors::plain(1)));
    let heavy = pack_of(plots(40, |plot| match plot {
        0 => Doors::plain(1),
        _ => Doors::HEAVY,
    }));
    let light = Files::write(&format!("{test}-light"), &light);
    (light, Files::write(&format!("{test}-heavy"), &heavy))
}

/// The bytes that a game has in use with the world open and no cell loaded, then with the
/// first plot loaded, and then with the second.
///
/// The game is given back too, so that it ends after every count. The threads of a game end
/// a moment after it, and what they give back then would be missing from the next count.
fn in_use_with(files: &Files) -> (App, [usize; 3]) {
    let before = in_use();
    let mut app = files.game();
    // Finish startup before the reader can return the world. Otherwise the order
    // of component insertion can change the capacity of the archetype cache.
    // Keep this frame inside the count for both games.
    app.update();
    let world = open(&mut app, PLOTS);
    let point = load_point(&mut app, FAR.0, FAR.1);
    run(&mut app, &[world]);
    let open_only = in_use() - before;
    go_to(&mut app, world, point, middle_of(0));
    assert_eq!(loaded(&app, world), [cell_of(0)]);
    let with_the_first = in_use() - before;
    go_to(&mut app, world, point, middle_of(1));
    assert_eq!(loaded(&app, world), [cell_of(1)]);
    let with_the_second = in_use() - before;
    (app, [open_only, with_the_first, with_the_second])
}

/// What the thread that reads the parts of a world may take for itself a moment sooner or
/// later. Measured with the world ready one frame apart: 64 bytes.
const OF_THE_THREAD: usize = 1024;

/// Criterion 5: for the cells that are not loaded a game holds the header, and nothing
/// that depends on what is in them. The two games have the same bytes in use while the
/// plots that differ are not loaded, though the heavy plots have 20 700 entities more.
#[test]
fn req_scene_041_cells_that_are_not_loaded_cost_no_more_for_what_is_in_them() {
    let _alone = alone();
    let (light, heavy) = light_and_heavy("not-loaded");
    assert!(heavy.bytes() > 100 * light.bytes());
    // The first game of a program makes what every later game finds made.
    let _first_game = light.game();

    let (_light_game, [light_open, light_first, light_second]) = in_use_with(&light);
    let (_heavy_game, [heavy_open, heavy_first, heavy_second]) = in_use_with(&heavy);

    assert!(
        light_open.abs_diff(heavy_open) <= OF_THE_THREAD,
        "open: {light_open} and {heavy_open} bytes"
    );
    assert!(
        light_first.abs_diff(heavy_first) <= OF_THE_THREAD,
        "with the first plot: {light_first} and {heavy_first} bytes"
    );
    // A plot that is loaded is counted: the count can tell the two packs apart.
    assert!(heavy_second > light_second + 100_000);
}

/// Criterion 6: a pack that is a file is not read into memory. From before the game is
/// made until a cell is loaded, the game never has as many bytes in use as half the file.
#[test]
fn req_scene_041_a_pack_file_is_not_read_into_memory() {
    let _alone = alone();
    let (_, heavy) = light_and_heavy("not-read");
    assert!(heavy.bytes() > 2_000_000, "{} bytes", heavy.bytes());
    let before = in_use();
    count_the_most_from_now();

    let mut app = heavy.game();
    let world = open(&mut app, PLOTS);
    let (x, z) = middle_of(0);
    load_point(&mut app, x, z);
    run(&mut app, &[world]);

    assert_eq!(loaded(&app, world), [cell_of(0)]);
    let most = most() - before;
    assert!(
        most < heavy.bytes() / 2,
        "{most} bytes in use at the most, and the file has {}",
        heavy.bytes()
    );
}
