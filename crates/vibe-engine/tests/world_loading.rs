//! Loading a part of a world does not stop a frame (REQ-SCENE-039): the part is read off
//! the main thread, and its units are put into the running world within a budget.
//!
//! The games have the yard of `town_pack/yard.rs` as a world, in a pack that they read
//! through a gate.

mod town_pack;

use std::thread;
use std::time::Duration;

use town_pack::yard::{
    after_units, cell_state, game, is_ready, state, until_more, AT_ONCE, THE_CELL, WALLS, YARD,
};
use town_pack::{cell, load_point, move_to, names, open, run};
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::{Query, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::SCENE_STAMP_NAME;

/// Criteria 1, 2 and 10, and criterion 10 of REQ-SCENE-037: while the reader of the pack
/// has not returned, frames go on. The world is waiting and then open, and the cell is
/// loading and then loaded. Every part is read on another thread than the main one.
#[test]
fn req_scene_039_frames_go_on_while_a_world_and_a_cell_are_read() {
    let (mut app, gate) = game(AT_ONCE);
    gate.set(true);
    let yard = open(&mut app, YARD);
    for _ in 0..5 {
        app.update();
        assert!(matches!(state(&app, yard), WorldState::Waiting));
        assert!(!is_ready(&app, yard));
        assert_eq!(names(&mut app), [] as [&str; 0]);
    }

    gate.set(false);
    run(&mut app, &[yard]);
    assert!(state(&app, yard).is_open());
    assert!(is_ready(&app, yard));
    assert_eq!(names(&mut app), WALLS);

    gate.set(true);
    load_point(&mut app, 3.0, 3.0);
    for _ in 0..5 {
        app.update();
        assert!(matches!(cell_state(&app, yard), CellState::Loading));
        assert!(!is_ready(&app, yard));
        assert_eq!(names(&mut app), WALLS);
    }

    gate.set(false);
    run(&mut app, &[yard]);
    assert!(cell_state(&app, yard).is_loaded());
    assert!(is_ready(&app, yard));
    assert_eq!(names(&mut app), after_units(5));

    // The stamp was read when the game was put together. The parts were read later, on
    // one other thread.
    let main = thread::current().id();
    let reads = gate.reads();
    let read: Vec<&str> = reads.iter().map(|(name, _)| name.as_str()).collect();
    let always = "worlds/yard.vscene/always.vscene";
    let the_cell = "worlds/yard.vscene/cells/0/0_0.vscene";
    assert_eq!(read, [SCENE_STAMP_NAME, YARD, always, the_cell]);
    assert_eq!(reads[0].1, main);
    for (name, reader) in &reads[1..] {
        assert_ne!(*reader, main, "'{name}' was read on the main thread");
    }
}

/// Criteria 3, 5, 6, 8 and 10: with a budget of zero, one unit appears in each frame. A
/// unit appears whole. A cell is loaded in the frame in which its last unit appears, and
/// a world is open in the frame in which the last unit of its always loaded part appears.
#[test]
fn req_scene_039_with_a_budget_of_zero_one_unit_appears_in_each_frame() {
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);

    assert_eq!(until_more(&mut app, 0), ["Wall A"]);
    assert!(matches!(state(&app, yard), WorldState::Waiting));
    app.update();
    assert_eq!(names(&mut app), ["Wall A", "Wall B"]);
    assert!(matches!(state(&app, yard), WorldState::Waiting));
    app.update();
    assert_eq!(names(&mut app), WALLS);
    assert!(state(&app, yard).is_open());

    load_point(&mut app, 3.0, 3.0);
    assert_eq!(until_more(&mut app, 3), after_units(1));
    for units in 2..=4 {
        assert!(matches!(cell_state(&app, yard), CellState::Loading));
        assert!(!is_ready(&app, yard));
        app.update();
        // The third unit is an entity with two under it: the three appear together.
        assert_eq!(names(&mut app), after_units(units), "{units} units");
    }
    assert!(matches!(cell_state(&app, yard), CellState::Loading));
    app.update();
    assert_eq!(names(&mut app), after_units(5));
    assert!(cell_state(&app, yard).is_loaded());
    assert!(is_ready(&app, yard));
}

/// Criteria 3 and 4: with a budget that is not used up, every unit that was read appears
/// in one frame. The budget is a setting that the game changes while it runs.
#[test]
fn req_scene_039_the_budget_is_a_setting_that_a_game_changes() {
    let (mut app, _) = game(AT_ONCE);
    let yard = open(&mut app, YARD);
    assert_eq!(until_more(&mut app, 0), WALLS);
    assert!(state(&app, yard).is_open());
    assert_eq!(
        WorldLoadSettings::default().budget,
        Duration::from_millis(2)
    );

    app.world_mut().resource_mut::<WorldLoadSettings>().budget = Duration::ZERO;
    load_point(&mut app, 3.0, 3.0);
    assert_eq!(until_more(&mut app, 3), after_units(1));
    app.update();
    assert_eq!(names(&mut app), after_units(2));

    app.world_mut().resource_mut::<WorldLoadSettings>().budget = AT_ONCE;
    app.update();
    assert_eq!(names(&mut app), after_units(5));
    assert!(cell_state(&app, yard).is_loaded());
}

/// What two systems of a game saw in each frame.
#[derive(Default)]
struct Seen {
    /// The number of entities with a name, and whether the cell was loaded, in `Update`.
    early: Vec<(usize, bool)>,
    /// The number of entities with a name, late in the frame.
    late: Vec<usize>,
}
vibe_engine::resource!(Seen);

/// The world that the systems read the cell of.
struct TheYard(WorldRequest);
vibe_engine::resource!(TheYard);

fn see_early(named: Query<&Name>, worlds: Res<Worlds>, yard: Res<TheYard>, mut seen: ResMut<Seen>) {
    let loaded = worlds.cell(yard.0, THE_CELL).is_loaded();
    seen.early.push((named.iter().count(), loaded));
}

fn see_late(named: Query<&Name>, mut seen: ResMut<Seen>) {
    seen.late.push(named.iter().count());
}

/// Criteria 7 and 8: units appear at one point of the frame, before the systems of the
/// game. A system that reads the entities early in a frame and one that reads them late
/// see the same, in every frame, while one unit appears in each. In the frame in which a
/// system first reads that the cell is loaded, it sees every entity of the cell.
#[test]
fn req_scene_039_no_entity_appears_between_two_systems_of_a_frame() {
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    app.insert_resource(TheYard(yard));
    app.insert_resource(Seen::default());
    app.add_system(see_early);
    app.add_system_in(Phase::Collect, see_late);
    load_point(&mut app, 3.0, 3.0);

    run(&mut app, &[yard]);
    app.update();

    let seen = app.world().resource::<Seen>();
    let early: Vec<usize> = seen.early.iter().map(|(count, _)| *count).collect();
    assert_eq!(early, seen.late);
    // The systems saw the content appear over frames: every number up to 10 but those
    // inside the unit of three. A frame with nothing is there or not: the thread can have
    // read the world before the first frame took what was read.
    let mut steps = early.clone();
    steps.dedup();
    steps.retain(|count| *count != 0);
    assert_eq!(steps, [1, 2, 3, 4, 5, 8, 9, 10]);
    let first_loaded = seen.early.iter().find(|(_, loaded)| *loaded);
    assert_eq!(first_loaded, Some(&(10, true)));
    let before: Vec<_> = seen.early.iter().filter(|(_, loaded)| !loaded).collect();
    assert!(before.iter().all(|(count, _)| *count < 10), "{before:?}");
}

/// Criterion 9: a cell that is no longer wanted before it is loaded is dropped. While it
/// is read, nothing of it ever appears. While its units are put, those that appeared are
/// removed and the others never appear. The cell is loaded whole when it is wanted again.
#[test]
fn req_scene_039_a_cell_that_is_no_longer_wanted_is_dropped() {
    let (mut app, gate) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    assert_eq!(until_more(&mut app, 0), ["Wall A"]);
    run(&mut app, &[yard]);
    let point = load_point(&mut app, 3.0, 3.0);

    // The point leaves while the cell is read.
    gate.set(true);
    app.update();
    assert!(matches!(cell_state(&app, yard), CellState::Loading));
    move_to(&mut app, point, 40.0, 3.0);
    app.update();
    assert!(matches!(cell_state(&app, yard), CellState::NotLoaded));
    assert!(is_ready(&app, yard));
    gate.set(false);
    for _ in 0..20 {
        app.update();
        thread::sleep(Duration::from_millis(1));
        assert_eq!(names(&mut app), WALLS);
    }
    assert!(matches!(cell_state(&app, yard), CellState::NotLoaded));

    // The point comes back, and leaves when two units of five are there.
    move_to(&mut app, point, 3.0, 3.0);
    assert_eq!(until_more(&mut app, 3), after_units(1));
    app.update();
    assert_eq!(names(&mut app), after_units(2));
    move_to(&mut app, point, 40.0, 3.0);
    app.update();
    assert_eq!(names(&mut app), after_units(1));
    assert!(matches!(cell_state(&app, yard), CellState::Removing));
    for _ in 0..5 {
        app.update();
        assert_eq!(names(&mut app), WALLS);
        assert!(matches!(cell_state(&app, yard), CellState::NotLoaded));
    }

    move_to(&mut app, point, 3.0, 3.0);
    run(&mut app, &[yard]);
    assert_eq!(names(&mut app), after_units(5));
}

/// A cell that is dropped while it is read and wanted again at once is read again. What
/// the thread read for the first time is passed over when it comes, and the cell is
/// loaded once, from the second read.
#[test]
fn req_scene_039_a_read_of_a_dropped_cell_is_passed_over() {
    let (mut app, gate) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    gate.set(true);
    let point = load_point(&mut app, 3.0, 3.0);
    app.update();
    move_to(&mut app, point, 40.0, 3.0);
    app.update();
    assert!(matches!(cell_state(&app, yard), CellState::NotLoaded));
    move_to(&mut app, point, 3.0, 3.0);
    app.update();
    assert!(matches!(cell_state(&app, yard), CellState::Loading));

    // The first read comes, and the second waits at the gate.
    gate.let_one_pass();
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(1));
        app.update();
        assert_eq!(names(&mut app), WALLS);
        assert!(matches!(cell_state(&app, yard), CellState::Loading));
    }
    let cells: Vec<_> = gate.reads().into_iter().skip(3).collect();
    assert_eq!(cells.len(), 2, "{cells:?}");

    gate.set(false);
    run(&mut app, &[yard]);
    assert!(cell_state(&app, yard).is_loaded());
    assert_eq!(names(&mut app), after_units(5));
}

/// A world that is closed while it loads leaves nothing: what appeared of it is removed,
/// and what the thread reads later never appears.
#[test]
fn req_scene_039_a_world_that_is_closed_while_it_loads_leaves_nothing() {
    let (mut app, gate) = game(Duration::ZERO);
    let close = |app: &mut App, world| app.world_mut().resource_mut::<Worlds>().close(world);
    let leaves_nothing = |app: &mut App, world| {
        for _ in 0..20 {
            app.update();
            thread::sleep(Duration::from_millis(1));
            assert_eq!(names(app), [] as [&str; 0]);
            assert!(matches!(state(app, world), WorldState::Closed));
        }
    };

    // Closed while its always loaded part is read.
    gate.set(true);
    let unread = open(&mut app, YARD);
    app.update();
    close(&mut app, unread);
    app.update();
    gate.set(false);
    leaves_nothing(&mut app, unread);

    // Closed when one wall of three is there.
    let begun = open(&mut app, YARD);
    assert_eq!(until_more(&mut app, 0), ["Wall A"]);
    close(&mut app, begun);
    leaves_nothing(&mut app, begun);

    // Closed while a cell is read.
    let third = open(&mut app, YARD);
    run(&mut app, &[third]);
    load_point(&mut app, 3.0, 3.0);
    gate.set(true);
    app.update();
    assert!(matches!(cell_state(&app, third), CellState::Loading));
    close(&mut app, third);
    app.update();
    gate.set(false);
    assert!(matches!(state(&app, third), WorldState::Closing));
    assert_eq!(names(&mut app), WALLS[..2]);
    app.update();
    assert_eq!(names(&mut app), WALLS[..1]);
    leaves_nothing(&mut app, third);
    assert!(matches!(
        app.world().resource::<Worlds>().cell(third, cell(0, 0, 0)),
        CellState::NotLoaded
    ));
}

/// Criterion 10 of REQ-SCENE-037: a system reads one value that says whether every wanted
/// cell is loaded. A world that is not open is not ready, and a failed cell is not waited
/// for.
#[test]
fn req_scene_037_a_system_reads_whether_every_wanted_cell_is_loaded() {
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    let mut ready = Vec::new();
    for _ in 0..50_000 {
        app.update();
        ready.push(is_ready(&app, yard));
        if state(&app, yard).is_open() {
            break;
        }
        thread::sleep(Duration::from_micros(200));
    }
    // Not ready in any frame before the one in which the world is open.
    let (last, before) = ready.split_last().expect("frames");
    assert!(*last && before.iter().all(|ready| !ready), "{ready:?}");

    // The point is there from the next frame on. One unit appears in each frame.
    load_point(&mut app, 3.0, 3.0);
    assert!(is_ready(&app, yard));
    let mut frames = 0;
    while !cell_state(&app, yard).is_loaded() {
        app.update();
        frames += 1;
        assert_eq!(is_ready(&app, yard), cell_state(&app, yard).is_loaded());
        assert!(frames < 50_000);
        thread::sleep(Duration::from_micros(200));
    }
    assert!(frames >= 5, "{frames} frames");
}
