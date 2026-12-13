//! A measurement for REQ-SCENE-041, not a test of a criterion: the memory of a game for a
//! large world, opened from a pack with the cells around one load point loaded, and
//! loaded whole from its text scene. It is ignored, and run by hand:
//!
//! ```text
//! cargo test -p vibe-engine --test world_memory -- --ignored --nocapture measurement
//! ```
//!
//! The world is the field of the measurement of REQ-SCENE-039, with the same number of
//! entities for each unit of ground: 100 000 entities on a side of 3200, and 1 000 000 on
//! a side of 10 120. The grid and the distances of loading are the default ones. The load
//! point is in the middle. The game has no window and no renderer.
//!
//! The build of the pack had 0.82 GB in use at the most for the world of 100 000 entities,
//! and 8.1 GB for that of 1 000 000. The second measurement needs that much memory.

use std::path::{Path, PathBuf};

use vibe_engine::scene::{SceneDocument, SceneSources};
use vibe_engine::{ScenePackSettings, WorldLoadSettings, Worlds};

use crate::alone;
use crate::counted::{count_the_most_from_now, in_use, most};
use crate::plots::{even_frames, game_of_the_tests, Files};
use crate::town_pack::field::field;
use crate::town_pack::{load_point, loaded, open, run, Pack};

/// Writes the text scene of a field, and builds its pack from the file. Only one copy of
/// the scene is in memory at a time.
fn write(units: u128, half: f32) -> (PathBuf, Files) {
    let before = in_use();
    count_the_most_from_now();
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("world_memory");
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let text = folder.join(format!("field-{units}.vscene"));
    let scene = field(units, half);
    std::fs::write(&text, scene.to_json().expect("the scene is written")).expect("the file");
    drop(scene);

    let name = text.to_str().expect("a path of text").to_owned();
    let from = SceneSources::new(|path| SceneDocument::load(path));
    let settings = ScenePackSettings {
        worlds: vec![name],
        ..Default::default()
    };
    let pack = Pack::build(&[], settings, &from).expect("the pack is built");
    let header = &pack.report.worlds[0].header;
    let entities: u32 = header.cells.iter().map(|cell| cell.entities).sum();
    println!(
        "{entities} entities in {} cells; the text scene has {} bytes, the pack {}; the \
         build had {} bytes in use at the most",
        header.cells.len(),
        std::fs::metadata(&text).map_or(0, |file| file.len()),
        pack.pack.len(),
        most() - before
    );
    (text, Files::write(&format!("field-{units}"), &pack))
}

/// Opens the world in a game and prints what the game has in use: before the world, with
/// the world open and no load point, and with the cells around a load point loaded.
fn measure(what: &str, game: vibe_engine::Game, world: &Path) {
    let before = in_use();
    count_the_most_from_now();
    let mut app = even_frames(game.into_app());
    let empty = in_use() - before;
    let request = open(&mut app, world.to_str().expect("a path of text"));
    run(&mut app, &[request]);
    let open_only = in_use() - before;
    load_point(&mut app, 0.0, 0.0);
    run(&mut app, &[request]);
    // Some frames more, so that the lists of the engine are emptied.
    for _ in 0..3 {
        app.update();
    }
    let cells = app.world().resource::<Worlds>().cells(request).len();
    println!(
        "{what}: {empty} bytes in use before the world, {open_only} with the world open, {} \
         with {} of {cells} cells loaded and {} entities in the running world; {} at the most",
        in_use() - before,
        loaded(&app, request).len(),
        app.world().entity_count(),
        most() - before
    );
}

fn measure_a_field(units: u128, half: f32) {
    let _alone = alone();
    let (text, files) = write(units, half);
    let from_pack = game_of_the_tests()
        .resource(WorldLoadSettings::default())
        .scene_pack(&files.pack, &files.index);
    measure("from the pack", from_pack, &text);
    measure("from the text scene", game_of_the_tests(), &text);
    std::fs::remove_file(&text).expect("the text scene is removed");
}

#[test]
#[ignore = "a measurement; see the top of the file"]
fn req_scene_041_measurement_memory_of_a_world_of_100_000_entities() {
    measure_a_field(20_000, 1600.0);
}

#[test]
#[ignore = "a measurement that needs more than 8 GB of memory; see the top of the file"]
fn req_scene_041_measurement_memory_of_a_world_of_1_000_000_entities() {
    measure_a_field(200_000, 5060.0);
}
