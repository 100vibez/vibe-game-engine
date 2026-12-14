//! A built world in a pack of scenes (REQ-SCENE-036): a header that is read alone, the part
//! that is always loaded, and one part for each cell with content. The grid of the tests
//! has cells of 10, 20 and 40 units.

mod town_pack;

use std::io::Cursor;
use std::path::Path;

use glam::Vec3;
use serde_json::json;
use town_pack::{
    cell, id, names_of, of_cell, point, registry, scene, sources, town, with, worlds, DoorWithLock,
    Pack, ALWAYS, GRID, MENU, TOWN, TRUNK,
};
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot};
use vibe_engine::scene::{
    derived_id, AxisBox, GridSettings, ModelBoxes, RuntimeEntity, RuntimeScene, SceneDocument,
    SceneError, WhyAlwaysLoaded, WorldHeader, WorldParts, WORLD_HEADER_VERSION,
};
use vibe_engine::{
    component_registry, PackedSceneError, ScenePack, ScenePackError, ScenePackSettings,
    SCENE_STAMP_NAME,
};

/// Criteria 1 to 3: the header of a world is read back from the pack. It has the grid and,
/// for each cell with content, its level, its place, the box around its units and the
/// number of its entities, as the report of the build has them.
#[test]
fn req_scene_036_the_header_is_read_back_and_says_where_the_content_is() {
    let pack = Pack::of_town();

    let world = pack.open().world(TOWN).expect("the world opens");

    let wanted = WorldHeader {
        grid: GRID,
        layers: Vec::new(),
        cells: vec![
            // The tree: its trunk is 4 high.
            of_cell(cell(0, -2, -1), [-15.5, -2.0, -5.5], [-14.5, 2.0, -4.5], 2),
            // The house with its door, and the shed.
            of_cell(cell(0, 0, 0), [3.0, -2.0, 1.0], [8.0, 2.0, 7.0], 3),
            // The mill is 12 long: it is in a cell of 20.
            of_cell(cell(1, 4, 0), [89.0, -6.0, -1.0], [101.0, 6.0, 11.0], 1),
        ],
    };
    assert_eq!(world.header, wanted);
    let report = &pack.report.worlds[0];
    assert_eq!((report.name.as_str(), &report.header), (TOWN, &wanted));
    // The same from the units of the report: what each cell holds.
    for of_header in &wanted.cells {
        let units = report.parts.units.iter();
        let units: Vec<_> = units.filter(|unit| unit.cell == of_header.cell).collect();
        let entities: usize = units.iter().map(|unit| unit.entities.len()).sum();
        let around = units.iter().map(|unit| unit.bounds).reduce(AxisBox::joined);
        assert_eq!(
            (entities as u32, around),
            (of_header.entities, Some(of_header.bounds))
        );
    }
    assert_eq!(world.name, TOWN);
    assert_eq!(names_of(&world.always_loaded), ["Region"]);
}

/// Criterion 1: the parts of the pack hold every entity of the runtime scene once, as the
/// build of a scene makes it. An entity of a cell has its parent in the cell or in the
/// part that is always loaded.
#[test]
fn req_scene_036_the_parts_hold_every_entity_once() {
    let pack = Pack::of_town();
    let open = pack.open();
    let world = open.world(TOWN).expect("the world opens");
    let whole = RuntimeScene::build(&town(), &sources(vec![]), &registry()).expect("the scene");

    let always: Vec<Uuid> = world
        .always_loaded
        .entities
        .iter()
        .map(|entity| entity.id)
        .collect();
    let mut found: Vec<RuntimeEntity> = world.always_loaded.entities.clone();
    let mut in_cells = Vec::new();
    for of_header in &world.header.cells {
        let part = open.cell(TOWN, of_header.cell).expect("the cell is read");
        assert_eq!(part.entities.len() as u32, of_header.entities);
        assert_eq!((part.id, part.name.as_str()), (id(1000), "Town"));
        let here: Vec<Uuid> = part.entities.iter().map(|entity| entity.id).collect();
        for entity in &part.entities {
            let parent_is_loaded = |parent: &Uuid| here.contains(parent) || always.contains(parent);
            assert!(
                entity.parent.iter().all(parent_is_loaded),
                "{}",
                entity.name
            );
        }
        in_cells.push(names_of(&part).join(" "));
        found.extend(part.entities);
    }

    assert_eq!(in_cells, ["Maple Trunk", "House Door Shed", "Mill"]);
    assert_eq!(found.len(), whole.scene.entities.len());
    for entity in &whole.scene.entities {
        let same: Vec<_> = found.iter().filter(|other| other.id == entity.id).collect();
        assert_eq!(same, [entity], "{}", entity.name);
    }
    let trunk = derived_id(id(6), &[id(TRUNK)]);
    assert!(found.iter().any(|entity| entity.id == trunk));
}

/// Criterion 5: opening a world reads the header and the part that is always loaded, and
/// no cell. A cell is read when it is asked for, alone.
#[test]
fn req_scene_036_opening_a_world_reads_no_cell() {
    let pack = Pack::of_town();
    let (open, read) = pack.open_noting();
    let read = || std::mem::take(&mut *read.lock().expect("the names"));
    assert_eq!(read(), [SCENE_STAMP_NAME]);

    let world = open.world(TOWN).expect("the world opens");
    assert_eq!(read(), [TOWN, ALWAYS]);

    open.cell(TOWN, world.header.cells[2].cell)
        .expect("the cell is read");
    assert_eq!(read(), ["worlds/town.vscene/cells/1/4_0.vscene"]);
    open.cell("./worlds//town.vscene", cell(0, -2, -1))
        .expect("the cell is read");
    assert_eq!(read(), ["worlds/town.vscene/cells/0/-2_-1.vscene"]);
}

/// A world of three cells with a number of entities in each.
fn crowd(in_each_cell: u128) -> SceneDocument {
    let places = [(5.0, 5.0), (25.0, 5.0), (5.0, 45.0)];
    let entities = (0..3 * in_each_cell).map(|number| {
        let (x, z) = places[(number % 3) as usize];
        point(number + 1, "One of many", x, z)
    });
    scene("Crowd", entities.collect())
}

/// Criterion 6: the header has no data for each entity. Two worlds with the same cells,
/// one with ten times the entities, have headers of the same size, but for the number of
/// the entities of each cell, which takes a byte more.
#[test]
fn req_scene_036_the_header_does_not_grow_with_the_entities() {
    let sizes = |in_each_cell: u128| {
        let sources = sources(vec![("worlds/crowd.vscene", crowd(in_each_cell))]);
        let pack = Pack::build(&[], worlds(&["worlds/crowd.vscene"]), &sources).expect("built");
        let reader = pack.reader();
        let size = |name: &str| reader.read(name).expect("the entry").len();
        let header = &pack.report.worlds[0].header;
        let counts: Vec<u32> = header.cells.iter().map(|cell| cell.entities).collect();
        assert_eq!(counts, [in_each_cell as u32; 3]);
        let cell = size("worlds/crowd.vscene/cells/0/0_0.vscene");
        (size("worlds/crowd.vscene"), cell)
    };

    let (small_header, small_cell) = sizes(30);
    let (large_header, large_cell) = sizes(300);

    assert_eq!(large_header, small_header + 3);
    assert!(small_header < 128, "{small_header} bytes");
    assert!(
        large_cell > 9 * small_cell,
        "{small_cell} and {large_cell} bytes"
    );
}

/// Criterion 7: a cell without content has no entry, in the header and in the pack. The
/// pack has the header, the part that is always loaded, one entry for each cell with
/// content, the scenes and the stamp, and nothing more.
#[test]
fn req_scene_036_a_cell_without_content_has_no_entry() {
    let pack = Pack::of_town();
    let open = pack.open();

    let mut wanted = vec![
        MENU,
        SCENE_STAMP_NAME,
        TOWN,
        ALWAYS,
        "worlds/town.vscene/cells/0/-2_-1.vscene",
        "worlds/town.vscene/cells/0/0_0.vscene",
        "worlds/town.vscene/cells/1/4_0.vscene",
    ];
    wanted.sort_unstable();
    assert_eq!(pack.report.pack.names, wanted);
    for empty in [cell(0, 1, 0), cell(0, 9, 0), cell(1, 0, 0), cell(2, 0, 0)] {
        let read = open.cell(TOWN, empty);
        let Err(PackedSceneError::Read { error, .. }) = read else {
            panic!("the cell {empty:?} is in the pack: {read:?}");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}

/// The pack of the town, written again with another version in the header of the world.
fn town_with_version(pack: &Pack, version: u32) -> ScenePack {
    let inner = pack.reader();
    let other = AssetReader::new(move |file: &Path| {
        let mut bytes = inner.read(file)?;
        if file == Path::new(TOWN) {
            bytes[4..8].copy_from_slice(&version.to_le_bytes());
        }
        Ok(bytes)
    });
    let (mut again, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let names = &pack.report.pack.names;
    build_asset_pack(&AssetRoot::new(""), &other, names, &mut again, &mut index).expect("written");
    ScenePack::open_bytes(again.into_inner(), &index, &registry()).expect("opens")
}

/// Criterion 8: the header begins with the version of its form. A header of another
/// version is refused with an error that names both versions: the next version, and
/// version 2, which a pack has that was built before the always loaded part said which of
/// its entities appear together (REQ-SCENE-039, issue #662).
#[test]
fn req_scene_036_a_header_of_another_version_is_refused() {
    let pack = Pack::of_town();
    let header = pack.reader().read(TOWN).expect("the header");
    let version = WORLD_HEADER_VERSION.to_le_bytes();
    assert_eq!(&header[4..8], &version);

    for other in [WORLD_HEADER_VERSION + 1, 2] {
        let open = town_with_version(&pack, other);

        let refused = open.world(TOWN);

        let Err(PackedSceneError::Scene { name, error }) = refused else {
            panic!("the world was opened: {refused:?}");
        };
        assert_eq!(name, TOWN);
        assert!(matches!(error, SceneError::WorldHeader(_)), "{error:?}");
        let text = error.to_string();
        let versions = format!(
            "it has the version {other} and this engine reads {WORLD_HEADER_VERSION}; build it again"
        );
        assert!(text.ends_with(&versions), "{text}");
        // The scenes of the pack are read as before.
        assert_eq!(names_of(&open.scene(MENU).expect("the menu")), ["Title"]);
    }
}

/// Criterion 9: the stamp of the pack covers the component types of a world, also of an
/// entity that is in a cell. A program whose type has other fields refuses the pack.
#[test]
fn req_scene_036_the_stamp_covers_the_types_of_a_world() {
    let pack = Pack::build(&[], worlds(&[TOWN]), &sources(vec![])).expect("the pack is built");
    let stamped: Vec<&str> = pack
        .report
        .stamp
        .types
        .iter()
        .map(|of| of.name.as_str())
        .collect();
    assert_eq!(stamped, ["Door", "Mesh"]);

    let mut changed = component_registry();
    changed.register::<DoorWithLock>("Door");
    let refused = ScenePack::open(pack.reader(), &changed);

    let Err(PackedSceneError::Refused(error)) = refused else {
        panic!("the pack was opened: {refused:?}");
    };
    assert!(error.to_string().contains("'Door'"), "{error}");
}

/// Criterion 10: a pack has scenes and worlds, and a name is the one or the other. A name
/// that is given as both is a world.
#[test]
fn req_scene_036_a_pack_has_scenes_and_worlds() {
    let pack = Pack::build(
        &[MENU, TOWN],
        worlds(&["./worlds/town.vscene", TOWN]),
        &sources(vec![]),
    );
    let pack = pack.expect("the pack is built");
    let open = pack.open();

    let scenes: Vec<&str> = pack
        .report
        .scenes
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    let as_worlds: Vec<&str> = pack
        .report
        .worlds
        .iter()
        .map(|world| world.name.as_str())
        .collect();
    assert_eq!((scenes, as_worlds), (vec![MENU], vec![TOWN]));
    assert_eq!(names_of(&open.scene(MENU).expect("the menu")), ["Title"]);
    assert_eq!(open.world(TOWN).expect("the town").header.cells.len(), 3);

    let as_scene = open
        .scene(TOWN)
        .expect_err("a world is no scene")
        .to_string();
    assert!(as_scene.contains("the header of a world"), "{as_scene}");
    let as_world = open
        .world(MENU)
        .expect_err("a scene is no world")
        .to_string();
    assert!(as_world.contains("not the header of a world"), "{as_world}");
    let missing = open.world("worlds/none.vscene");
    assert!(
        matches!(missing, Err(PackedSceneError::Read { .. })),
        "{missing:?}"
    );
}

/// Criterion 10: a scene cannot have the name of a part of a world of the same build.
#[test]
fn req_scene_036_a_scene_cannot_have_the_name_of_a_part_of_a_world() {
    let sources = sources(vec![(ALWAYS, scene("Part", vec![]))]);

    let built = Pack::build(&[ALWAYS], worlds(&[TOWN]), &sources).map(|pack| pack.report);

    let Err(ScenePackError::ReservedName(name)) = built else {
        panic!("the pack was built: {built:?}");
    };
    assert_eq!(name, ALWAYS);
}

/// Criterion 11: the same input and settings give the same bytes, and other settings of
/// the grid give other bytes.
#[test]
fn req_scene_036_the_same_input_gives_the_same_bytes() {
    let build = |grid: GridSettings| {
        let settings = ScenePackSettings {
            grid,
            ..worlds(&[TOWN])
        };
        let pack = Pack::build(&[MENU], settings, &sources(vec![])).expect("the pack is built");
        (pack.pack, pack.index)
    };
    let wider = GridSettings {
        cell_side: 20.0,
        levels: 3,
    };

    assert_eq!(build(GRID), build(GRID));
    assert_ne!(build(GRID).0, build(wider).0);
}

/// A warning of a world is in the report, and stops a build that stops for warnings.
#[test]
fn req_scene_036_a_warning_of_a_world_is_reported() {
    let ghost = with(point(1, "Ghost", 0.0, 0.0), "NoSuchType", json!({}));
    let sources = sources(vec![("worlds/odd.vscene", scene("Odd", vec![ghost]))]);
    let odd = || worlds(&["worlds/odd.vscene"]);

    let report = Pack::build(&[MENU], odd(), &sources).expect("built").report;
    assert_eq!(report.worlds[0].warnings.len(), 1);

    let strict = ScenePackSettings {
        warnings_are_errors: true,
        ..odd()
    };
    let stopped = Pack::build(&[MENU], strict, &sources).map(|pack| pack.report);
    let Err(ScenePackError::Warnings(with_warnings)) = stopped else {
        panic!("the pack was built: {stopped:?}");
    };
    let names: Vec<&str> = with_warnings
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, ["worlds/odd.vscene"]);
}

/// REQ-SCENE-033, criterion 1: the caller of the build step names the scenes that are
/// built as worlds. Such a scene gets its boxes; the box of a model file comes from the
/// setting of the build, and without the setting the world is not built.
#[test]
fn req_scene_033_the_caller_names_the_scenes_that_are_worlds() {
    let house = with(
        point(1, "House", 50.0, 50.0),
        "Mesh",
        json!({ "source": { "Asset": "house.glb" } }),
    );
    let sources = sources(vec![("worlds/farm.vscene", scene("Farm", vec![house]))]);
    let farm = || worlds(&["worlds/farm.vscene"]);
    let models = ModelBoxes::new(|file| {
        assert_eq!(file, "house.glb");
        Ok(AxisBox {
            min: Vec3::new(-3.0, 0.0, -2.0),
            max: Vec3::new(3.0, 5.0, 2.0),
        })
    });

    let as_scene = Pack::build(&["worlds/farm.vscene"], worlds(&[]), &sources).expect("built");
    assert!(as_scene.report.worlds.is_empty());

    let with_models = ScenePackSettings {
        models: Some(models),
        ..farm()
    };
    let as_world = Pack::build(&[], with_models, &sources)
        .expect("built")
        .report;
    let unit = &as_world.worlds[0].parts.units[0];
    let wanted = AxisBox {
        min: Vec3::new(47.0, 0.0, 48.0),
        max: Vec3::new(53.0, 5.0, 52.0),
    };
    assert_eq!((unit.bounds, unit.cell), (wanted, cell(0, 5, 5)));

    let without = Pack::build(&[], farm(), &sources).map(|pack| pack.report);
    let Err(ScenePackError::Scene { scene, error }) = without else {
        panic!("the world was built: {without:?}");
    };
    assert_eq!(scene, "worlds/farm.vscene");
    assert!(matches!(error, SceneError::Model(_)), "{error:?}");
    assert!(
        error.to_string().contains("the setting `models` is empty"),
        "{error}"
    );
}

/// REQ-SCENE-034, criterion 9: the report of the build has each unit with its box, its
/// level and its cell, and each entity that is always loaded with the reason.
#[test]
fn req_scene_034_the_report_of_the_build_has_the_units_and_the_cells() {
    let report = Pack::of_town().report;
    let no_models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let alone = WorldParts::of(&town(), &sources(vec![]), &registry(), &no_models, GRID);

    let parts = &report.worlds[0].parts;

    assert_eq!(parts, &alone.expect("the parts"));
    let units = parts
        .units
        .iter()
        .map(|unit| (unit.name.as_str(), unit.cell));
    let wanted = [
        ("House", cell(0, 0, 0)),
        ("Shed", cell(0, 0, 0)),
        ("Mill", cell(1, 4, 0)),
        ("Maple", cell(0, -2, -1)),
    ];
    assert_eq!(units.collect::<Vec<_>>(), wanted);
    let always = parts
        .always_loaded
        .iter()
        .map(|entity| (entity.name.as_str(), entity.why));
    assert_eq!(
        always.collect::<Vec<_>>(),
        [("Region", WhyAlwaysLoaded::TooLarge)]
    );
}
