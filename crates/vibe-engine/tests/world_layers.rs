//! The layers of a world in a pack and in a game (REQ-SCENE-035, REQ-SCENE-036): the
//! header names them, the pack has their content apart, and a game has none of it.
//!
//! The harbour has a quay and a crane 20 units from it, and docks over the content of two
//! layers: with the tide in, a ship with its mast at the quay and a boat at the crane;
//! with the tide out, a wreck at the quay.

mod town_pack;

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::json;
use town_pack::{
    block, cell, game_reading, id, load_point, loaded, move_to, names, names_of, of_cell, open,
    point, run, scene, sources, with, worlds, Pack, DISTANCES,
};
use vibe_engine::assets::AssetReader;
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    CellOfWorld, EntityData, SceneDocument, SceneSources, WhyAlwaysLoaded, WorldHeader,
};
use vibe_engine::{PackedSceneError, SCENE_STAMP_NAME};

const HARBOUR: &str = "worlds/harbour.vscene";
const ALWAYS: &str = "worlds/harbour.vscene/always.vscene";
/// The names of the two layers. A name is any text: the pack names a layer by its place.
const TIDE_IN: &str = "tide in";
const TIDE_OUT: &str = "tide/../out";

fn in_layer(entity: EntityData, layer: &str) -> EntityData {
    with(entity, "InLayer", json!({ "name": layer }))
}

fn harbour_with(tide_in: &str) -> SceneDocument {
    let entities = vec![
        block(1, "Quay", 5.0, 5.0, [2.0, 2.0, 2.0]),
        block(2, "Crane", 25.0, 5.0, [2.0, 2.0, 2.0]),
        point(3, "Docks", 0.0, 0.0),
        in_layer(block(4, "Ship", 4.0, 4.0, [2.0, 2.0, 2.0]), tide_in).with_parent(id(3)),
        point(5, "Mast", 0.0, 0.0).with_parent(id(4)),
        in_layer(block(6, "Wreck", 6.0, 6.0, [2.0, 2.0, 2.0]), TIDE_OUT).with_parent(id(3)),
        in_layer(block(7, "Boat", 24.0, 4.0, [2.0, 2.0, 2.0]), tide_in).with_parent(id(3)),
    ];
    scene("Harbour", entities)
}

fn pack_of(world: SceneDocument) -> Pack {
    let from = sources(vec![(HARBOUR, world)]);
    Pack::build(&[], worlds(&[HARBOUR]), &from).expect("the pack is built")
}

fn pack() -> Pack {
    pack_of(harbour_with(TIDE_IN))
}

/// A cell of the header with the content of a layer.
fn of_layer(layer: u32, mut of: CellOfWorld) -> CellOfWorld {
    of.layer = Some(layer);
    of
}

/// REQ-SCENE-036, criteria 3 and 4: the header has the names of the layers, and for each
/// entry of a cell its layer when it has one. It is read back as the build reports it.
#[test]
fn req_scene_036_the_header_has_the_layers_and_the_layer_of_each_cell() {
    let pack = pack();

    let world = pack.open().world(HARBOUR).expect("the world opens");

    let wanted = WorldHeader {
        grid: town_pack::GRID,
        layers: vec![TIDE_IN.to_owned(), TIDE_OUT.to_owned()],
        cells: vec![
            of_cell(cell(0, 0, 0), [4.0, -1.0, 4.0], [6.0, 1.0, 6.0], 1),
            of_cell(cell(0, 2, 0), [24.0, -1.0, 4.0], [26.0, 1.0, 6.0], 1),
            of_layer(
                0,
                of_cell(cell(0, 0, 0), [3.0, -1.0, 3.0], [5.0, 1.0, 5.0], 2),
            ),
            of_layer(
                0,
                of_cell(cell(0, 2, 0), [23.0, -1.0, 3.0], [25.0, 1.0, 5.0], 1),
            ),
            of_layer(
                1,
                of_cell(cell(0, 0, 0), [5.0, -1.0, 5.0], [7.0, 1.0, 7.0], 1),
            ),
        ],
    };
    assert_eq!(world.header, wanted);
    assert_eq!(world.header, pack.report.worlds[0].header);
    assert_eq!(
        world.header.layer_of(&world.header.cells[4]),
        Some(TIDE_OUT)
    );
    assert_eq!(world.header.place_of_layer(TIDE_OUT), Some(1));
    // The entity over the content of the layers is always loaded.
    assert_eq!(names_of(&world.always_loaded), ["Docks"]);
}

/// REQ-SCENE-036, criterion 1: the pack has one entry for each cell and layer that has
/// content. Each is read alone, and has the entities of its layer in its cell.
#[test]
fn req_scene_036_the_pack_has_an_entry_for_each_cell_of_each_layer() {
    let pack = pack();
    let (open, read) = pack.open_noting();
    let read = || std::mem::take(&mut *read.lock().expect("the names"));

    let mut wanted = vec![
        SCENE_STAMP_NAME,
        HARBOUR,
        ALWAYS,
        "worlds/harbour.vscene/cells/0/0_0.vscene",
        "worlds/harbour.vscene/cells/0/2_0.vscene",
        "worlds/harbour.vscene/layers/0/cells/0/0_0.vscene",
        "worlds/harbour.vscene/layers/0/cells/0/2_0.vscene",
        "worlds/harbour.vscene/layers/1/cells/0/0_0.vscene",
    ];
    wanted.sort_unstable();
    assert_eq!(pack.report.pack.names, wanted);

    let world = open.world(HARBOUR).expect("the world opens");
    assert_eq!(read(), [SCENE_STAMP_NAME, HARBOUR, ALWAYS]);
    let mut in_parts = Vec::new();
    for of in &world.header.cells {
        let part = match of.layer {
            Some(layer) => open.layer_cell(HARBOUR, layer, of.cell),
            None => open.cell(HARBOUR, of.cell),
        };
        let part = part.expect("the part is read");
        assert_eq!(part.entities.len() as u32, of.entities);
        in_parts.push(names_of(&part).join(" "));
    }
    assert_eq!(in_parts, ["Quay", "Crane", "Ship Mast", "Boat", "Wreck"]);
    assert_eq!(read().len(), 5);
    open.layer_cell("./worlds//harbour.vscene", 1, cell(0, 0, 0))
        .expect("the part is read");
    assert_eq!(
        read(),
        ["worlds/harbour.vscene/layers/1/cells/0/0_0.vscene"]
    );
    // The layer "tide out" has nothing at the crane, and the world has no third layer.
    for (layer, empty) in [(1, cell(0, 2, 0)), (2, cell(0, 0, 0))] {
        let part = open.layer_cell(HARBOUR, layer, empty);
        let Err(PackedSceneError::Read { error, .. }) = part else {
            panic!("the layer {layer} has content in {empty:?}: {part:?}");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}

/// REQ-SCENE-036, criterion 6: the size of the header depends on the names of the layers,
/// once for each name: a name that is 10 bytes longer, of a layer with content in two
/// cells, makes the header 10 bytes longer.
#[test]
fn req_scene_036_the_header_has_the_name_of_a_layer_once() {
    let size = |tide_in: &str| {
        let pack = pack_of(harbour_with(tide_in));
        pack.reader().read(HARBOUR).expect("the header").len()
    };

    assert_eq!(size("tide in, and more"), size(TIDE_IN) + 10);
}

/// REQ-SCENE-035, criterion 8, in a pack: the report of the build has the number of the
/// entities that are always loaded, and each layer with the number of its units.
#[test]
fn req_scene_035_the_report_of_the_pack_has_each_layer_with_its_units() {
    let pack = pack();
    let world = &pack.report.worlds[0];

    assert_eq!(world.parts.layers(), [(TIDE_IN, 2), (TIDE_OUT, 1)]);
    assert_eq!(world.parts.always_loaded.len(), 1);
    assert_eq!(world.parts.always_loaded[0].why, WhyAlwaysLoaded::OverLayer);
    assert_eq!(world.warnings, []);
}

/// A reader of the pack that notes each name that is read.
fn noting(pack: &Pack) -> (AssetReader, Arc<Mutex<Vec<String>>>) {
    let (inner, read) = (pack.reader(), Arc::new(Mutex::new(Vec::new())));
    let noted = Arc::clone(&read);
    let reader = AssetReader::new(move |file: &Path| {
        let name = file.to_string_lossy().into_owned();
        noted.lock().expect("the names").push(name);
        inner.read(file)
    });
    (reader, read)
}

/// The layers of a world are off in a game: near a load point or not, no unit of a layer
/// is in the running world, and no entry of a layer is read from the pack. The content of
/// no layer in the same cells is loaded and removed as before.
#[test]
fn req_scene_035_a_game_has_none_of_the_content_of_a_layer() {
    let (reader, read) = noting(&pack());
    let mut app = game_reading(reader, DISTANCES);
    let harbour = open(&mut app, HARBOUR);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Docks"]);

    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Docks", "Quay"]);
    assert_eq!(loaded(&app, harbour), [cell(0, 0, 0)]);

    move_to(&mut app, point, 25.0, 5.0);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Crane", "Docks"]);
    assert_eq!(loaded(&app, harbour), [cell(0, 2, 0)]);

    // The world has two cells for a game: those with content of no layer.
    let cells = app.world().resource::<Worlds>().cells(harbour);
    let cells: Vec<_> = cells.into_iter().map(|(cell, _)| cell).collect();
    assert_eq!(cells, [cell(0, 0, 0), cell(0, 2, 0)]);
    let read = read.lock().expect("the names").clone();
    assert_eq!(
        read,
        [
            SCENE_STAMP_NAME,
            HARBOUR,
            ALWAYS,
            "worlds/harbour.vscene/cells/0/0_0.vscene",
            "worlds/harbour.vscene/cells/0/2_0.vscene",
        ]
    );
}

/// REQ-SCENE-037, criterion 14: a game without a pack opens the world from its text
/// scene. The scene is spawned without the content of its layers, which are off.
#[test]
fn req_scene_035_a_world_from_its_text_scene_has_none_of_the_content_of_a_layer() {
    let file = std::env::temp_dir().join(format!("vibe-{}-harbour.vscene", std::process::id()));
    let text = harbour_with(TIDE_IN)
        .to_json()
        .expect("the harbour is written");
    std::fs::write(&file, text).expect("the scene file is written");
    let mut app = Game::new().resource(DISTANCES).into_app();
    app.insert_resource::<SceneSources>(sources(vec![]));

    let harbour = open(&mut app, file.to_str().expect("a path of text"));
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    std::fs::remove_file(&file).expect("the scene file is removed");

    let state = app.world().resource::<Worlds>().state(harbour);
    assert!(state.is_open(), "{state:?}");
    assert_eq!(names(&mut app), ["Crane", "Docks", "Quay"]);
}

/// What stops the build of a pack for a world, as a text.
fn not_built(entities: Vec<EntityData>) -> String {
    let from = sources(vec![(HARBOUR, scene("Harbour", entities))]);
    let built = Pack::build(&[], worlds(&[HARBOUR]), &from);
    built.err().expect("the pack is not built").to_string()
}

/// REQ-SCENE-035, in a pack: an entity of a layer that would be always loaded stops the
/// build, and so does a mark of a layer under a mark.
#[test]
fn req_scene_035_a_layer_that_cannot_be_built_stops_the_build_of_the_pack() {
    let flood = in_layer(block(1, "Flood", 0.0, 0.0, [100.0, 1.0, 4.0]), "flood");
    let error = not_built(vec![flood]);
    assert!(
        error.contains("'Flood'") && error.contains("of the layer 'flood'"),
        "{error}"
    );

    let error = not_built(vec![
        in_layer(point(1, "Ship", 5.0, 5.0), TIDE_IN),
        in_layer(point(2, "Mast", 0.0, 0.0), TIDE_IN).with_parent(id(1)),
    ]);
    assert!(
        error.contains("'Mast'") && error.contains("'Ship'"),
        "{error}"
    );
}

/// REQ-SCENE-040, criterion 6, in a pack: a reference from content of no layer to an
/// entity of a layer stops the build, and the error names both entities and the
/// component.
#[test]
fn req_scene_040_a_reference_into_a_layer_stops_the_build_of_the_pack() {
    let error = not_built(vec![
        with(point(1, "Gate", 5.0, 5.0), "Lock", json!({ "key": id(2) })),
        in_layer(point(2, "Key", 5.0, 5.0), TIDE_IN),
    ]);

    assert!(
        error.contains("'Gate'") && error.contains("'Key'") && error.contains("'Lock'"),
        "{error}"
    );
}
