//! A small world and a pack of it in memory, for the tests of a built world in a pack
//! (REQ-SCENE-036) and of a game that opens it (REQ-SCENE-037). The grid has cells of 10,
//! 20 and 40 units.

// Each test program uses a part of this.
#![allow(dead_code)]

pub mod camp;
pub mod field;
pub mod harbour;
pub mod yard;

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::{AssetReader, AssetRoot};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    AxisBox, Cell, CellOfWorld, ComponentData, ComponentRegistry, EntityData, EntityRef,
    GridSettings, RuntimeScene, SceneDocument, SceneError, SceneSources,
};
use vibe_engine::{
    build_scene_pack, component_registry, ScenePack, ScenePackError, ScenePackReport,
    ScenePackSettings,
};

pub const TOWN: &str = "worlds/town.vscene";
pub const MENU: &str = "menus/main.vscene";
pub const TREE: &str = "props/tree.vscene";
pub const ALWAYS: &str = "worlds/town.vscene/always.vscene";
pub const TRUNK: u128 = 11;

pub const GRID: GridSettings = GridSettings {
    cell_side: 10.0,
    levels: 3,
};

/// A component type of a game.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Door {
    pub open: bool,
}
vibe_engine::component!(Door);

/// The type of the same name in a program that was changed after the build.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct DoorWithLock {
    pub open: bool,
    pub locked: bool,
}
vibe_engine::component!(DoorWithLock);

/// A lock that a key opens: a component that names another entity.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub key: EntityRef,
}
vibe_engine::component!(Lock);

pub fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Door>("Door");
    registry.register::<Lock>("Lock");
    registry
}

pub fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

pub fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

/// An entity with nothing, at a place on the ground.
pub fn point(number: u128, name: &str, x: f32, z: f32) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = Transform::from_xyz(x, 0.0, z);
    entity
}

/// A cube with its middle at a place on the ground.
pub fn block(number: u128, name: &str, x: f32, z: f32, lengths: [f32; 3]) -> EntityData {
    let mut block = point(number, name, x, z);
    block.transform = block.transform.with_scale(Vec3::from(lengths));
    with(block, "Mesh", json!({ "source": { "Primitive": "Cube" } }))
}

pub fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = id(1000);
    scene.entities = entities;
    scene
}

/// A town: a region that is too long for the grid, with a house and its door, a shed and a
/// mill under it, and a tree beside it.
pub fn town() -> SceneDocument {
    let door = point(3, "Door", 0.25, 0.0).with_parent(id(2));
    let entities = vec![
        point(1, "Region", 0.0, 0.0),
        block(2, "House", 5.0, 5.0, [4.0, 4.0, 4.0]).with_parent(id(1)),
        with(door, "Door", json!({ "open": true })),
        block(4, "Shed", 7.0, 2.0, [2.0, 2.0, 2.0]).with_parent(id(1)),
        block(5, "Mill", 95.0, 5.0, [12.0, 12.0, 12.0]).with_parent(id(1)),
        point(6, "Maple", -15.0, -5.0).with_instance(TREE),
    ];
    scene("Town", entities)
}

/// Sources from memory: the town, a menu, a tree, and what a test adds.
pub fn sources(more: Vec<(&str, SceneDocument)>) -> SceneSources {
    let menu = scene("Menu", vec![point(1, "Title", 0.0, 0.0)]);
    let tree = scene(
        "Tree",
        vec![block(TRUNK, "Trunk", 0.0, 0.0, [1.0, 4.0, 1.0])],
    );
    let fixed = vec![(TOWN, town()), (MENU, menu), (TREE, tree)];
    let scenes: HashMap<String, SceneDocument> = fixed
        .into_iter()
        .chain(more)
        .map(|(path, scene)| (path.to_owned(), scene))
        .collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

/// The settings of a build with these worlds.
pub fn worlds(names: &[&str]) -> ScenePackSettings {
    ScenePackSettings {
        worlds: names.iter().map(|name| (*name).to_owned()).collect(),
        grid: GRID,
        ..Default::default()
    }
}

/// A pack in memory.
pub struct Pack {
    pub report: ScenePackReport,
    pub pack: Vec<u8>,
    pub index: Vec<u8>,
}

impl Pack {
    pub fn build(
        names: &[&str],
        settings: ScenePackSettings,
        sources: &SceneSources,
    ) -> Result<Self, ScenePackError> {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let registry = registry();
        let report = build_scene_pack(names, sources, &registry, settings, &mut pack, &mut index)?;
        let pack = pack.into_inner();
        Ok(Self {
            report,
            pack,
            index,
        })
    }

    /// The town as a world, and the menu as a scene.
    pub fn of_town() -> Self {
        Self::build(&[MENU], worlds(&[TOWN]), &sources(vec![])).expect("the pack is built")
    }

    pub fn reader(&self) -> AssetReader {
        AssetReader::of_pack_bytes(self.pack.clone(), &self.index, &AssetRoot::new(""))
            .expect("the pack opens")
    }

    pub fn open(&self) -> ScenePack {
        ScenePack::open(self.reader(), &registry()).expect("the pack fits the program")
    }

    /// The pack through a reader that notes each name that is read.
    pub fn open_noting(&self) -> (ScenePack, Arc<Mutex<Vec<String>>>) {
        let (inner, read) = (self.reader(), Arc::new(Mutex::new(Vec::new())));
        let noted = Arc::clone(&read);
        let reader = AssetReader::new(move |file: &Path| {
            let name = file.to_string_lossy().into_owned();
            noted.lock().expect("the names").push(name);
            inner.read(file)
        });
        let pack = ScenePack::open(reader, &registry()).expect("the pack fits the program");
        (pack, read)
    }
}

pub fn cell(level: u32, x: i32, z: i32) -> Cell {
    Cell { level, x, z }
}

pub fn of_cell(cell: Cell, min: [f32; 3], max: [f32; 3], entities: u32) -> CellOfWorld {
    let bounds = AxisBox {
        min: Vec3::from(min),
        max: Vec3::from(max),
    };
    CellOfWorld {
        cell,
        layer: None,
        bounds,
        entities,
    }
}

pub fn names_of(scene: &RuntimeScene) -> Vec<&str> {
    scene
        .entities
        .iter()
        .map(|entity| entity.name.as_str())
        .collect()
}

/// The settings of the games of the tests: a cell of level 0 is loaded when a load point
/// is nearer than 10, and removed when none is nearer than 14.
pub const DISTANCES: WorldLoadSettings = WorldLoadSettings {
    load_distance: 10.0,
    remove_margin: 4.0,
    // Everything that was read is put into the running world in one frame.
    budget: Duration::from_secs(1),
};

/// A game with a pack of scenes and settings for the loading of its worlds. It opens no
/// window.
pub fn game_with(pack: &Pack, settings: WorldLoadSettings) -> App {
    game_reading(pack.reader(), settings)
}

/// A game that reads its pack of scenes through a reader.
pub fn game_reading(pack: AssetReader, settings: WorldLoadSettings) -> App {
    Game::new()
        .register_component::<Door>("Door")
        .register_component::<Lock>("Lock")
        .resource(settings)
        .scene_pack_from(pack)
        .into_app()
}

/// A game whose pack has the town as a world.
pub fn game() -> App {
    game_with(&Pack::of_town(), DISTANCES)
}

/// Asks for a world to be opened, as a system of the game does.
pub fn open(app: &mut App, world: &str) -> WorldRequest {
    app.world_mut().resource_mut::<Worlds>().open(world)
}

/// Runs a frame, and then frames until none of the worlds waits to be opened or has a
/// cell that is loading. The parts of a world are read on another thread, so the number
/// of frames is not fixed.
pub fn run(app: &mut App, worlds: &[WorldRequest]) {
    let started = Instant::now();
    loop {
        app.update();
        let all = app.world().resource::<Worlds>();
        let is_settled = |world: &WorldRequest| match all.state(*world) {
            WorldState::Waiting => false,
            WorldState::Open(_) => all.is_ready(*world),
            _ => true,
        };
        if worlds.iter().all(is_settled) {
            return;
        }
        let waited = started.elapsed();
        assert!(waited < Duration::from_secs(30), "the worlds are loading");
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Makes a load point at a place on the ground.
pub fn load_point(app: &mut App, x: f32, z: f32) -> Entity {
    let place = Transform::from_xyz(x, 0.0, z);
    app.world_mut().spawn((place, LoadPoint))
}

pub fn move_to(app: &mut App, entity: Entity, x: f32, z: f32) {
    let mut place = app.world_mut().get_mut::<Transform>(entity);
    place.as_mut().expect("the entity has a place").position = Vec3::new(x, 0.0, z);
}

/// The cells of a world that are loaded, in the order of its header.
pub fn loaded(app: &App, world: WorldRequest) -> Vec<Cell> {
    let cells = app.world().resource::<Worlds>().cells(world).into_iter();
    let loaded = cells.filter(|(_, state)| state.is_loaded());
    loaded.map(|(cell, _)| cell).collect()
}

/// The names of the entities of the running world, sorted.
pub fn names(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut named = world.query::<&Name>();
    let mut names: Vec<String> = named.iter(world).map(|name| name.0.clone()).collect();
    names.sort();
    names
}

/// The entity of the running world with a name.
pub fn named(app: &mut App, name: &str) -> Entity {
    let world = app.world_mut();
    let mut entities = world.query::<(Entity, &Name)>();
    let mut found = entities.iter(world).filter(|(_, known)| known.0 == name);
    let (entity, _) = found.next().expect("an entity has the name");
    entity
}

pub const TREE_CELL: Cell = Cell {
    level: 0,
    x: -2,
    z: -1,
};
pub const HOUSE_CELL: Cell = Cell {
    level: 0,
    x: 0,
    z: 0,
};
pub const MILL_CELL: Cell = Cell {
    level: 1,
    x: 4,
    z: 0,
};
