//! A world with layers. The harbour has a quay and a crane 20 units from it, and docks
//! over the content of two layers: with the tide in, a ship with its mast at the quay and
//! a boat at the crane; with the tide out, a wreck at the quay.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::json;
use vibe_engine::assets::AssetReader;
use vibe_engine::core::App;
use vibe_engine::ecs::{Query, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityData, SceneDocument, SceneError};

use super::{block, id, named, point, scene, sources, with, Pack};

pub const HARBOUR: &str = "worlds/harbour.vscene";
pub const ALWAYS: &str = "worlds/harbour.vscene/always.vscene";
/// The names of the two layers. A name is any text: the pack names a layer by its place.
pub const TIDE_IN: &str = "tide in";
pub const TIDE_OUT: &str = "tide/../out";

pub fn in_layer(entity: EntityData, layer: &str) -> EntityData {
    with(entity, "InLayer", json!({ "name": layer }))
}

/// The harbour, with a name for the layer of the tide that is in.
pub fn harbour_with(tide_in: &str) -> SceneDocument {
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

pub fn harbour() -> SceneDocument {
    harbour_with(TIDE_IN)
}

pub fn pack_of(world: SceneDocument) -> Pack {
    let from = sources(vec![(HARBOUR, world)]);
    Pack::build(&[], super::worlds(&[HARBOUR]), &from).expect("the pack is built")
}

/// A pack with the harbour as a world.
pub fn pack() -> Pack {
    pack_of(harbour())
}

/// A reader of the pack that notes each name that is read.
pub fn noting(pack: &Pack) -> (AssetReader, Arc<Mutex<Vec<String>>>) {
    let (inner, read) = (pack.reader(), Arc::new(Mutex::new(Vec::new())));
    let noted = Arc::clone(&read);
    let reader = AssetReader::new(move |file: &Path| {
        let name = file.to_string_lossy().into_owned();
        noted.lock().expect("the names").push(name);
        inner.read(file)
    });
    (reader, read)
}

pub fn worlds(app: &App) -> &Worlds {
    app.world().resource::<Worlds>()
}

pub fn turn_on(app: &mut App, world: WorldRequest, layer: &str) {
    let mut worlds = app.world_mut().resource_mut::<Worlds>();
    let turned = worlds.turn_layer_on(world, layer);
    turned.expect("the layer is turned on");
}

pub fn turn_off(app: &mut App, world: WorldRequest, layer: &str) {
    let mut worlds = app.world_mut().resource_mut::<Worlds>();
    let turned = worlds.turn_layer_off(world, layer);
    turned.expect("the layer is turned off");
}

pub fn layer(app: &App, world: WorldRequest, layer: &str) -> LayerState {
    let state = worlds(app).layer(world, layer);
    state.expect("the world has the layer")
}

pub fn parent_of(app: &mut App, name: &str) -> Entity {
    let entity = named(app, name);
    let parent = app.world().get::<Parent>(entity);
    parent.expect("the entity has a parent").0
}

/// What the systems of the game saw in each frame: the names of the entities.
#[derive(Default)]
pub struct Seen(pub Vec<Vec<String>>);
vibe_engine::resource!(Seen);

pub fn see(named: Query<&Name>, mut seen: ResMut<Seen>) {
    let mut names: Vec<String> = named.iter().map(|name| name.0.clone()).collect();
    names.sort();
    seen.0.push(names);
}

/// Whether an answer is the error for a layer that a world does not have. The world is
/// named by the path of its text scene.
pub fn is_no_such_layer<T>(answer: &Result<T, SceneError>, name: &str) -> bool {
    let Err(SceneError::NoSuchLayer { world, layer }) = answer else {
        return false;
    };
    world.ends_with(".vscene") && layer == name
}

/// The error for a layer that a world does not have, again: an error is not copied.
pub fn clone_of(error: &SceneError) -> SceneError {
    let SceneError::NoSuchLayer { world, layer } = error else {
        panic!("{error:?}");
    };
    let (world, layer) = (world.clone(), layer.clone());
    SceneError::NoSuchLayer { world, layer }
}
