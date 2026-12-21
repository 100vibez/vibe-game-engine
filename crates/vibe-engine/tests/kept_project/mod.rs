//! The game of the tests of REQ-SCENE-030: its scenes, which are in memory and change
//! between builds, and the builds of its pack.

// Each test program uses a part of this.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::scene::{
    ComponentData, ComponentRegistry, EntityData, SceneDocument, SceneError, SceneSources,
};
use vibe_engine::{
    build_scene_pack, component_registry, ScenePackError, ScenePackReport, ScenePackSettings,
};

pub const ONE: &str = "levels/one.vscene";
pub const TWO: &str = "levels/two.vscene";
pub const THREE: &str = "levels/three.vscene";
pub const TREE: &str = "props/tree.vscene";
pub const GROVE: &str = "props/grove.vscene";
/// The scenes that are built, in the order of their names.
pub const LEVELS: [&str; 3] = [ONE, THREE, TWO];

#[derive(Serialize, Deserialize)]
pub struct Health {
    pub current: u32,
}
vibe_engine::component!(Health);

/// The same name with one more field.
#[derive(Serialize, Deserialize)]
pub struct HealthMore {
    pub current: u32,
    #[serde(default)]
    pub max: u32,
}
vibe_engine::component!(HealthMore);

#[derive(Serialize, Deserialize)]
pub struct Mana {
    pub points: u32,
}
vibe_engine::component!(Mana);

/// The registry of the game: the types of the engine and `Health`.
pub fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Health>("Health");
    registry
}

/// The registry of the game after `Health` got a field.
pub fn registry_with_more_health() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<HealthMore>("Health");
    registry
}

pub fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(Uuid::from_u128(number), name)
}

pub fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

pub fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = Uuid::from_u128(1000);
    scene.entities = entities;
    scene
}

/// The scenes of a small game. The first level uses the tree. The second one uses the
/// grove, which uses the tree. The third one uses no other scene and no type of the game.
pub fn scenes() -> BTreeMap<String, SceneDocument> {
    let hero = with(entity(1, "Hero"), "Health", json!({ "current": 80 }));
    let maple = entity(2, "Maple").with_instance(TREE);
    let wood = entity(1, "Wood").with_instance(GROVE);
    let floor = with(entity(1, "Floor"), "RigidBody", json!("Static"));
    let trunk = with(entity(11, "Trunk"), "Health", json!({ "current": 5 }));
    let oak = entity(21, "Oak").with_instance(TREE);
    let scenes = [
        (ONE, scene("One", vec![hero, maple])),
        (TWO, scene("Two", vec![wood])),
        (THREE, scene("Three", vec![floor])),
        (TREE, scene("Tree", vec![trunk])),
        (GROVE, scene("Grove", vec![oak, entity(22, "Stone")])),
    ];
    scenes.map(|(path, scene)| (path.to_owned(), scene)).into()
}

/// What one build gave: the report, and the bytes of the pack and of its index.
pub struct Built {
    pub report: ScenePackReport,
    pub pack: Vec<u8>,
    pub index: Vec<u8>,
}

impl Built {
    /// The names of the scenes that were built in this build, and not kept.
    pub fn built(&self) -> Vec<&str> {
        let built = self.report.scenes.iter().filter(|scene| scene.built);
        built.map(|scene| scene.name.as_str()).collect()
    }

    /// Whether the pack and the report are those of the other build, but for which scenes
    /// were built.
    pub fn assert_same_as(&self, other: &Built, when: &str) {
        assert!(self.pack == other.pack, "{when}: the packs differ");
        assert!(self.index == other.index, "{when}: the indexes differ");
        assert_eq!(self.report.stamp, other.report.stamp, "{when}");
        // The units of each part (REQ-SCENE-055, criterion 5).
        assert_eq!(
            self.report.units, other.report.units,
            "{when}: the units differ"
        );
        let found = |built: &Built| {
            let scenes = built.report.scenes.clone().into_iter();
            let found = scenes.map(|scene| (scene.name, scene.warnings, scene.kept_as_text));
            found.collect::<Vec<_>>()
        };
        assert_eq!(found(self), found(other), "{when}");
    }
}

/// The scenes of a game as they are now, and the folder of what the build step keeps.
pub struct Project {
    pub scenes: Arc<Mutex<BTreeMap<String, SceneDocument>>>,
    pub kept: PathBuf,
}

impl Project {
    /// The game of [`scenes`], with an empty folder that no other test uses.
    pub fn new(test: &str) -> Self {
        let kept = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        if kept.exists() {
            fs::remove_dir_all(&kept).expect("the old folder is removed");
        }
        Self {
            scenes: Arc::new(Mutex::new(scenes())),
            kept,
        }
    }

    /// Changes the text scene of a path, as an edit of its file does.
    pub fn change(&self, path: &str, change: impl FnOnce(&mut SceneDocument)) {
        let mut scenes = self.scenes.lock().expect("the scenes");
        change(scenes.get_mut(path).expect("the scene is there"));
    }

    /// Gives a component of the first entity of a scene other data.
    pub fn set(&self, path: &str, component: &str, data: Value) {
        self.change(path, |scene| {
            let components = &mut scene.entities[0].components;
            components.insert(component.to_owned(), ComponentData::from(data));
        });
    }

    /// The sources of the scenes as they are when a build reads them.
    pub fn sources(&self) -> SceneSources {
        let scenes = Arc::clone(&self.scenes);
        SceneSources::new(move |path| {
            let scenes = scenes.lock().expect("the scenes");
            let found = scenes.get(path).cloned();
            found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
        })
    }

    pub fn settings(&self) -> ScenePackSettings {
        ScenePackSettings {
            kept_in: Some(self.kept.clone()),
            ..Default::default()
        }
    }

    pub fn build_with(
        &self,
        names: &[&str],
        registry: &ComponentRegistry,
        settings: ScenePackSettings,
    ) -> Result<Built, ScenePackError> {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let sources = self.sources();
        let report = build_scene_pack(names, &sources, registry, settings, &mut pack, &mut index)?;
        let pack = pack.into_inner();
        Ok(Built {
            report,
            pack,
            index,
        })
    }

    /// A build that keeps what it builds in the folder, and uses what the folder has.
    pub fn build(&self, names: &[&str], registry: &ComponentRegistry) -> Built {
        let built = self.build_with(names, registry, self.settings());
        built.expect("the pack is built")
    }

    /// A build from nothing: it has no folder.
    pub fn build_from_nothing(&self, names: &[&str], registry: &ComponentRegistry) -> Built {
        let built = self.build_with(names, registry, ScenePackSettings::default());
        built.expect("the pack is built from nothing")
    }

    /// Builds with the folder, checks that the result is the one of a build from nothing
    /// (criterion 5), and returns the names of the scenes that were built.
    pub fn build_checked(
        &self,
        names: &[&str],
        registry: &ComponentRegistry,
        when: &str,
    ) -> Vec<String> {
        let built = self.build(names, registry);
        built.assert_same_as(&self.build_from_nothing(names, registry), when);
        built.built().into_iter().map(str::to_owned).collect()
    }

    /// The files of the folder with the given ending.
    pub fn kept_files(&self, ending: &str) -> Vec<PathBuf> {
        let files = fs::read_dir(&self.kept).expect("the folder is read");
        let files = files.map(|file| file.expect("a file of the folder").path());
        let has_ending = |file: &PathBuf| file.extension().is_some_and(|found| found == ending);
        files.filter(has_ending).collect()
    }
}
