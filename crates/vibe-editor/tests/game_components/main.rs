//! Tests of the components that a game describes for the editor (REQ-EDITOR-073 to
//! REQ-EDITOR-077, ADR-0028), with no window.
//!
//! The game is made in the test: the type `Door` below, registered and described as a game
//! does it. Fields are found by their accessible name: the component, the path of the
//! field and the part, such as "Door Offset X".

mod archive;
mod assets;
mod entities;
mod identities;
mod kinds;
mod offered;
mod tags;
mod tower;

use std::path::{Path, PathBuf};

use egui_kittest::kittest::{NodeT, Queryable};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;
use vibe_engine::scene::{
    ComponentType, EntityIdMap, EntityRef, FieldKind, SceneSpawner, SpawnWarning,
    COMPONENT_TYPES_FILE,
};
use vibe_engine::Game;

use crate::support::*;

/// Whether a door is open, as an enum without data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorState {
    #[default]
    Closed,
    Open,
    Locked,
}

/// How a door looks: a value with fields of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub size: f32,
    pub color: [f32; 3],
}

impl Default for Look {
    fn default() -> Self {
        Self {
            size: 1.0,
            color: [0.5, 0.5, 0.5],
        }
    }
}

/// A component of the game in the test, with a field of every kind that a scene holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Door {
    pub speed: f32,
    pub keys: u32,
    pub locked: bool,
    pub label: String,
    pub state: DoorState,
    pub offset: [f32; 3],
    pub tint: [f32; 4],
    pub model: Option<String>,
    pub stops: Vec<u32>,
    pub opened_by: Option<EntityRef>,
    pub look: Look,
}
vibe_engine::component!(Door);

impl Default for Door {
    fn default() -> Self {
        Self {
            speed: 2.5,
            keys: 1,
            locked: false,
            label: "Door".to_owned(),
            state: DoorState::Closed,
            offset: [0.0, 1.0, 0.0],
            tint: [1.0, 1.0, 1.0, 1.0],
            model: None,
            stops: vec![0, 90],
            opened_by: None,
            look: Look::default(),
        }
    }
}

/// A second component of the game, which is registered and not described.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Secret {
    pub code: u32,
}
vibe_engine::component!(Secret);

/// The description of `Door`, as the game gives it.
pub fn door_type() -> ComponentType {
    let states = [DoorState::Closed, DoorState::Open, DoorState::Locked];
    ComponentType::of::<Door>("Door")
        .field("state", FieldKind::choice_of(&states))
        .field("offset", FieldKind::Vector)
        .field("tint", FieldKind::Colour)
        .field("model", FieldKind::asset(&["glb"]))
        .field("stops", FieldKind::Numbers)
        .field("opened_by", FieldKind::Entity)
        .field("look.color", FieldKind::Colour)
}

/// The game of the test: `Door` registered and described, `Secret` only registered.
pub fn game() -> Game {
    Game::new()
        .register_component::<Door>("Door")
        .register_component::<Secret>("Secret")
        .describe_component(door_type())
}

/// Makes a project in `dir` whose game has written its component types, and returns its
/// folder.
pub fn game_project(dir: &TempDir) -> PathBuf {
    let root = project(dir, "game", "Game");
    let file = root.join(COMPONENT_TYPES_FILE);
    game()
        .write_component_types(&file)
        .expect("the types are written");
    root
}

/// A session on the project of [`game_project`], with a new scene, the entity `Gate`
/// selected and the entity `Lever`.
pub fn session_on_project(dir: &TempDir, root: &Path) -> EditorSession {
    let mut session = session(dir);
    session.open_project(root).expect("the project opens");
    session.new_scene();
    session.create_entity("Lever");
    session.create_entity("Gate");
    let gate = id_of(&session, "Gate");
    session.set_selection(vec![gate]);
    session
}

/// A shell on [`session_on_project`] whose `Gate` has a new `Door`.
pub fn shell_with_door(dir: &TempDir) -> Shell {
    let root = game_project(dir);
    let mut session = session_on_project(dir, &root);
    let gate = id_of(&session, "Gate");
    assert!(session.add_game_component(gate, "Door"));
    harness_of(EditorShell::new(session))
}

/// The types that the editor offers to `id` from the file of the game: those it offers,
/// without the described types of the engine.
pub fn offered_of_the_game(session: &EditorSession, id: Uuid) -> Vec<String> {
    // The editor knows the components of the physics in 2D as types of the engine (ADR-0112).
    let mut engine = vibe_engine::component_registry();
    vibe_engine::register_physics_2d(&mut engine);
    let engine = engine.component_types();
    session
        .addable_game_components(id)
        .into_iter()
        .filter(|name| engine.get(name).is_none())
        .collect()
}

pub fn id_of(session: &EditorSession, name: &str) -> Uuid {
    let document = session.active_document().expect("a scene is active");
    let entity = document.entities.iter().find(|entity| entity.name == name);
    entity.unwrap_or_else(|| panic!("{name} exists")).id
}

/// The data of the component `name` of `Gate`.
pub fn data(harness: &Shell, name: &str) -> Value {
    let session = &harness.state().session;
    let document = session.active_document().expect("a scene is active");
    let gate = document.get_entity(id_of(session, "Gate")).expect("Gate");
    gate.components[name].as_json().clone()
}

pub fn undo_count(harness: &Shell) -> usize {
    let scene = harness.state().session.scenes.active_scene();
    scene.expect("a scene").command_history().undo_count()
}

pub fn value(harness: &Shell, label: &str) -> String {
    let value = harness.get_by_label(label).value();
    value.unwrap_or_else(|| panic!("{label} has a value"))
}

pub fn number(harness: &Shell, label: &str) -> f64 {
    let text = value(harness, label);
    text.parse()
        .unwrap_or_else(|_| panic!("{label} shows a number: {text}"))
}

/// Clicks the number field `label`, types `text` over its value and presses Enter.
pub fn type_number(harness: &mut Shell, label: &str, text: &str) {
    click(harness, label);
    harness.get_by_label(label).type_text(text);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

/// Opens the list `name` and clicks its item `item`. The item is the last node of that name:
/// the list is drawn over the panes, after them.
pub fn choose(harness: &mut Shell, name: &str, item: &str) {
    click(harness, name);
    let node = harness.query_all_by_label(item).last();
    node.unwrap_or_else(|| panic!("{item} is in the list {name}"))
        .click();
    harness.run();
}

/// The items of the open list `name`: the labels that the list added to the pane.
pub fn items_of(harness: &mut Shell, name: &str) -> Vec<String> {
    let before = labels(harness);
    click(harness, name);
    let mut after = labels(harness);
    for label in before {
        if let Some(place) = after.iter().position(|own| *own == label) {
            after.remove(place);
        }
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    after
}

fn labels(harness: &Shell) -> Vec<String> {
    let nodes = harness.root().children_recursive();
    nodes
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

/// Spawns the scene as the game does, and gives the world, the entity of `Gate` and the
/// warnings.
pub fn spawn(harness: &Shell) -> (vibe_core::World, vibe_core::ecs::Entity, Vec<SpawnWarning>) {
    let mut registry = vibe_engine::component_registry();
    registry.register::<Door>("Door");
    registry.register::<Secret>("Secret");
    let mut world = vibe_core::World::new();
    world.insert_resource(registry);
    let session = &harness.state().session;
    let gate = id_of(session, "Gate");
    let document = session.active_document().expect("a scene");
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, document).expect("spawned");
    let entity = world.resource::<EntityIdMap>().get_entity(gate);
    (world, entity.expect("Gate is in the world"), warnings)
}

/// The `Door` that a game reads from the scene, with no warning.
pub fn door_of_game(harness: &Shell) -> Door {
    let (world, gate, warnings) = spawn(harness);
    assert!(warnings.is_empty(), "{warnings:?}");
    world.get::<Door>(gate).expect("Gate has a Door").clone()
}
