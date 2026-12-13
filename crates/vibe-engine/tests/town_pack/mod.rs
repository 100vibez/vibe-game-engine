//! A small world and a pack of it in memory, for the tests of a built world in a pack
//! (REQ-SCENE-036). The grid has cells of 10, 20 and 40 units.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};

use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::{AssetReader, AssetRoot};
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    AxisBox, Cell, CellOfWorld, ComponentData, ComponentRegistry, EntityData, GridSettings,
    RuntimeScene, SceneDocument, SceneError, SceneSources,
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

pub fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Door>("Door");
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
