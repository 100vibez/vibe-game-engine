//! A camp as a scene that is not a world, in a pack that a game reads through a gate, for
//! the tests of a scene that is loaded in the background (REQ-SCENE-044).
//!
//! The camp has five units: a fire; a tent with a bed and a pillow, the pillow written
//! before the bed; a chest that a key locks, with the key written at the end; an oak, which
//! is an instance of the tree; and a flag. The fire carries the ambient light of the scene.

use std::time::Duration;

use serde_json::json;
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;

use super::yard::Gate;
use super::{game_reading, id, point, scene, sources, with, worlds, Pack, DISTANCES, MENU, TREE};

pub const CAMP: &str = "levels/camp.vscene";

/// The units of the camp, by the names of their entities, in the order in which they
/// appear.
pub const UNITS: [&[&str]; 5] = [
    &["Fire"],
    &["Tent", "Pillow", "Bed"],
    &["Chest", "Key"],
    &["Oak", "Trunk"],
    &["Flag"],
];

pub fn camp() -> SceneDocument {
    let light = json!({ "color": [1.0, 0.5, 0.25], "intensity": 0.75 });
    let entities = vec![
        with(point(21, "Fire", 1.0, 1.0), "AmbientLight", light),
        point(22, "Tent", 2.0, 2.0),
        // Written before the entity that it is under.
        point(24, "Pillow", 0.0, 0.0).with_parent(id(23)),
        point(23, "Bed", 0.0, 0.0).with_parent(id(22)),
        // The lock names an entity that is written later: the two are one unit.
        with(
            point(25, "Chest", 3.0, 3.0),
            "Lock",
            json!({ "key": id(28) }),
        ),
        point(26, "Oak", 4.0, 4.0).with_instance(TREE),
        point(27, "Flag", 5.0, 5.0),
        with(point(28, "Key", 6.0, 6.0), "Door", json!({ "open": false })),
    ];
    scene("Camp", entities)
}

/// A pack with the camp and the menu as scenes, and no world.
pub fn pack() -> Pack {
    let from = sources(vec![(CAMP, camp())]);
    Pack::build(&[CAMP, MENU], worlds(&[]), &from).expect("the pack is built")
}

/// A game that reads the pack of the camp through a gate, with a budget for each frame.
pub fn game(budget: Duration) -> (App, Gate) {
    let gate = Gate::default();
    let settings = WorldLoadSettings {
        budget,
        ..DISTANCES
    };
    let app = game_reading(gate.in_front_of(pack().reader()), settings);
    (app, gate)
}

/// Asks for the camp to be loaded in the background, as a system of the game does.
pub fn load(app: &mut App) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.load_in_background(SceneSource::File(CAMP.into()))
}

pub fn state(app: &App, request: SceneRequest) -> SceneState {
    app.world().resource::<Scenes>().state(request)
}

/// The names of the entities of the first units of the camp, sorted.
pub fn after_units(units: usize) -> Vec<String> {
    let there = UNITS.iter().take(units).flat_map(|unit| unit.iter());
    let mut names: Vec<String> = there.map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

/// Runs frames until the request is no longer loading. The scene is read on another
/// thread, so the number of frames is not fixed.
pub fn until_settled(app: &mut App, request: SceneRequest) -> SceneState {
    for _ in 0..50_000 {
        app.update();
        let now = state(app, request);
        if !matches!(now, SceneState::Waiting | SceneState::Loading) {
            return now;
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    panic!("the scene is still loading");
}
