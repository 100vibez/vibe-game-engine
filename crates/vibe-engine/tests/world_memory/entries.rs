//! What a game reads from the pack of a world, and what a removed cell leaves in the
//! running world (criteria 1 to 3).

use vibe_engine::scene::{EntityIdMap, SceneDocument, SceneError, SceneSpawner};
use vibe_engine::{CellState, Worlds, SCENE_STAMP_NAME};

use crate::alone;
use crate::plots::{
    cell_of, entry_of, even_frames, game, game_of_the_tests, middle_of, pack_of, plots, Doors,
    ALWAYS, FAR, PLOTS,
};
use crate::town_pack::yard::Gate;
use crate::town_pack::{game_reading, id, load_point, loaded, move_to, open, run, DISTANCES};

/// Criterion 1: the entries of the pack that a game reads while its load point moves. A
/// cell that is loaded reads its own entry, once.
#[test]
fn req_scene_041_loading_a_cell_reads_its_entry_and_no_other() {
    let _alone = alone();
    let pack = pack_of(plots(4, |_| Doors::plain(2)));
    let gate = Gate::default();
    let mut app = even_frames(game_reading(gate.in_front_of(pack.reader()), DISTANCES));
    let read = || -> Vec<String> {
        let reads = gate.reads().into_iter();
        reads.map(|(name, _)| name).collect()
    };

    let world = open(&mut app, PLOTS);
    let point = load_point(&mut app, FAR.0, FAR.1);
    run(&mut app, &[world]);
    assert_eq!(read(), [SCENE_STAMP_NAME, PLOTS, ALWAYS]);

    let steps = [(2, "a cell"), (3, "the next"), (2, "the first again")];
    for (number, (plot, what)) in steps.into_iter().enumerate() {
        let (x, z) = middle_of(plot);
        move_to(&mut app, point, x, z);
        run(&mut app, &[world]);

        assert_eq!(loaded(&app, world), [cell_of(plot)], "{what}");
        assert_eq!(read()[3 + number..], [entry_of(plot)], "{what}");
    }
}

/// Criterion 2: a world from a pack leaves no document in the running world. The same
/// world from its text scene leaves all of it, which is what the pack is for.
#[test]
fn req_scene_041_a_world_from_a_pack_leaves_no_document() {
    let _alone = alone();
    let scene = plots(3, |_| Doors::plain(2));
    let mut app = game(&pack_of(scene.clone()));
    let world = open(&mut app, PLOTS);
    let (x, z) = middle_of(1);
    load_point(&mut app, x, z);
    run(&mut app, &[world]);

    assert_eq!(loaded(&app, world), [cell_of(1)]);
    assert!(app.world().get_resource::<SceneDocument>().is_none());

    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let file = folder.join("world_memory_plots.vscene");
    std::fs::write(&file, scene.to_json().expect("the scene is written")).expect("the file");
    let mut from_text = even_frames(game_of_the_tests().into_app());
    let whole = open(&mut from_text, file.to_str().expect("a path of text"));
    run(&mut from_text, &[whole]);
    std::fs::remove_file(&file).expect("the file is removed");

    let document = from_text.world().get_resource::<SceneDocument>();
    let entities = document.map(|document| document.entities.len());
    assert_eq!(entities, Some(scene.entities.len()));
}

/// Criterion 3: a removed cell leaves no entity, and no entry in the map of ids.
#[test]
fn req_scene_041_a_removed_cell_leaves_no_entity_and_no_id() {
    let _alone = alone();
    let mut app = game(&pack_of(plots(3, |_| Doors::plain(2))));
    let world = open(&mut app, PLOTS);
    let point = load_point(&mut app, FAR.0, FAR.1);
    run(&mut app, &[world]);
    let ids = |app: &vibe_engine::core::App| app.world().resource::<EntityIdMap>().len();
    let before = (app.world().entity_count(), ids(&app));
    // The hall, which is always loaded, and the load point.
    assert_eq!(before, (2, 1));

    let (x, z) = middle_of(0);
    move_to(&mut app, point, x, z);
    run(&mut app, &[world]);
    let state = app.world().resource::<Worlds>().cell(world, cell_of(0));
    let CellState::Loaded(spawn) = state else {
        panic!("the cell is not loaded: {state:?}");
    };
    // Nine blocks, each with two doors.
    assert_eq!((app.world().entity_count(), ids(&app)), (2 + 27, 1 + 27));

    move_to(&mut app, point, FAR.0, FAR.1);
    run(&mut app, &[world]);

    assert_eq!((app.world().entity_count(), ids(&app)), before);
    let map = app.world().resource::<EntityIdMap>();
    // The first plot has the ids 2 to 28.
    assert!((2..=28).all(|number| map.get_entity(id(number)).is_none()));
    assert!(map.get_entity(id(1)).is_some());
    let gone = SceneSpawner::entities(app.world(), spawn);
    assert!(matches!(gone, Err(SceneError::NotSpawned(_))));
}
