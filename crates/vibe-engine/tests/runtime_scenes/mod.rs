//! The component types and the scenes of the tests of REQ-SCENE-028.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::component_registry;
use vibe_engine::ecs::{Entity, World};
use vibe_engine::physics::Collider;
use vibe_engine::prelude::{
    AmbientLight, Camera, DirectionalLight, Material, Mesh, Quat, Transform, Vec3,
};
use vibe_engine::scene::{
    ComponentData, ComponentRegistry, EntityData, EntityRef, OverrideData, SceneDocument,
    SceneError, SceneSources,
};

use crate::both_ways::{engine_writers, id_of, Writer};

pub const BRANCH: &str = "props/branch.vscene";
pub const TREE: &str = "props/tree.vscene";
pub const LIT: &str = "props/lit.vscene";

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Health {
    current: u32,
    max: u32,
}
vibe_engine::component!(Health);

/// A component with a field that names another entity.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Door {
    switch: EntityRef,
}
vibe_engine::component!(Door);

/// A type whose text leaves a field out, so that a runtime scene carries it as text when
/// the field is not set.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Label {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}
vibe_engine::component!(Label);

/// A type that is not written as text, and is registered with a function of its own. A
/// scene has it in kilometres an hour; the component is in metres a second.
pub struct Speed(f32);
vibe_engine::component!(Speed);

fn spawn_speed(world: &mut World, entity: Entity, data: &Value) -> Result<(), String> {
    let kmh = data.get("kmh").and_then(Value::as_f64);
    let kmh = kmh.ok_or("a speed needs the number 'kmh'")?;
    world.insert(entity, Speed(kmh as f32 / 3.6));
    Ok(())
}

/// The registry of a game: the types of the engine and four of its own.
pub fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Health>("Health");
    registry.register::<Door>("Door");
    registry.register::<Label>("Label");
    registry.register_spawner::<Speed, _>("Speed", spawn_speed);
    registry
}

/// A speed has no text of its own, so the test gives the function that compares it.
fn speed(world: &World, entity: Entity) -> Option<Value> {
    let speed = world.get::<Speed>(entity)?;
    Some(json!({ "bits": speed.0.to_bits() }))
}

/// A door as text, with the id of the entity that its field holds in the world, so that
/// the comparison sees which entity a reference gives.
fn door(world: &World, entity: Entity) -> Option<Value> {
    let door = world.get::<Door>(entity)?;
    let holds = id_of(world, door.switch.entity());
    Some(json!({ "switch": door.switch.id(), "holds": holds }))
}

/// The writers for the registry of [`registry`].
pub fn writers() -> Vec<(&'static str, Writer)> {
    let mut writers = engine_writers();
    writers.push(("Health", Writer::text::<Health>()));
    writers.push(("Door", Writer::of::<Door>(door)));
    writers.push(("Label", Writer::text::<Label>()));
    writers.push(("Speed", Writer::of::<Speed>(speed)));
    writers
}

pub fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

pub fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(id(number), name)
}

pub fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

pub fn off(mut entity: EntityData) -> EntityData {
    entity.enabled = false;
    entity
}

pub fn health(current: u32) -> Value {
    json!({ "current": current, "max": 100 })
}

/// The default value of a component type, as a text scene has it.
fn default_of<T: Default + Serialize>() -> Value {
    serde_json::to_value(T::default()).expect("the default is written as text")
}

pub fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform {
        position: Vec3::new(x, y, z),
        rotation: Quat::from_rotation_y(0.7),
        scale: Vec3::new(1.0, 2.0, 0.5),
    }
}

pub fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = id(1000);
    scene.entities = entities;
    scene
}

pub fn change(way: &[u128]) -> OverrideData {
    let way: Vec<Uuid> = way.iter().map(|number| id(*number)).collect();
    OverrideData::of(&way)
}

fn set(mut change: OverrideData, component: &str, data: Value) -> OverrideData {
    let data = ComponentData::from(data);
    change.set.insert(component.to_owned(), data);
    change
}

/// A branch: wood (21), a leaf (22) under it with a door to the wood and a label that is
/// carried as text, and an entity that is not enabled (23) with one under it (24).
fn branch() -> SceneDocument {
    let wood = with(entity(21, "Wood"), "Health", health(3)).with_tag("wood");
    let leaf = with(entity(22, "Leaf"), "Door", json!({ "switch": id(21) }));
    let leaf = with(leaf, "Label", json!({})).with_parent(id(21));
    let leaf = leaf.with_transform(at(0.5, 2.0, 0.0)).with_tag("green");
    let under = entity(24, "Under").with_parent(id(23));
    let dead = off(entity(23, "Dead"));
    scene("Branch", vec![wood, leaf.with_tag("small"), dead, under])
}

/// A tree: a crown (13) that is written before its parent, the trunk (11) with components
/// of the engine, and a bough (12) that is an instance of the branch with two changes.
fn tree() -> SceneDocument {
    let crown = with(entity(13, "Crown"), "Door", json!({ "switch": id(11) }));
    let trunk = with(entity(11, "Trunk"), "Mesh", default_of::<Mesh>());
    let trunk = with(trunk, "Material", default_of::<Material>());
    let trunk = with(trunk, "RigidBody", json!("Static"));
    let trunk = with(trunk, "Collider", default_of::<Collider>());
    let mut gold = change(&[22]);
    gold.name = Some("Golden leaf".to_owned());
    gold.position = Some(Vec3::new(0.25, 3.0, -1.0));
    let bough = entity(12, "Bough")
        .with_instance(BRANCH)
        .with_parent(id(11));
    let bough = bough.with_override(set(change(&[21]), "Health", json!({ "current": 9 })));
    scene(
        "Tree",
        vec![crown.with_parent(id(11)), trunk, bough.with_override(gold)],
    )
}

/// A level: a board (8) with a door to an entity that is written after it, the ground (1),
/// two instances of the tree with changes that go two scenes deep, a camera and an
/// instance under the ground, two entities that are not spawned, and a light.
pub fn level() -> SceneDocument {
    let board = with(entity(8, "Board"), "Door", json!({ "switch": id(4) }));
    let ground = with(entity(1, "Ground"), "Mesh", default_of::<Mesh>()).with_tag("ground");
    let mut nobody = change(&[99]);
    nobody.name = Some("Nobody".to_owned());
    let weak = set(change(&[12, 21]), "Health", json!({ "current": 1 }));
    let maple = entity(2, "Maple")
        .with_instance(TREE)
        .with_transform(at(4.0, 0.0, -2.5));
    let maple = maple.with_override(weak).with_override(nobody);
    let mut bare = change(&[12, 22]);
    bare.enabled = Some(false);
    let mut strong = change(&[11]);
    strong
        .add
        .insert("Health".to_owned(), ComponentData::from(health(80)));
    let oak = entity(3, "Oak").with_instance(TREE).with_parent(id(1));
    let oak = oak.with_override(bare).with_override(strong);
    let camera = with(entity(4, "Camera"), "Camera", default_of::<Camera>());
    let hidden = entity(6, "Hidden").with_parent(id(5));
    let sun = with(
        entity(7, "Sun"),
        "DirectionalLight",
        default_of::<DirectionalLight>(),
    );
    let camera = with(camera, "Speed", json!({ "kmh": 36 })).with_parent(id(1));
    scene(
        "Level",
        vec![
            board,
            ground,
            maple,
            oak,
            camera,
            off(entity(5, "Off")),
            hidden,
            sun,
        ],
    )
}

/// A scene with settings: a light with a field that it does not have (1), a second light
/// and a fog that cannot be read (2), a fog on an entity that is not enabled (3), and an
/// instance (4) of a scene whose lamp (31) has a light of its own.
pub fn with_settings() -> SceneDocument {
    let mut light = default_of::<AmbientLight>();
    light["intensity"] = json!(0.4);
    light["extra"] = json!(1);
    let sky = with(entity(1, "Sky"), "AmbientLight", light);
    let second = with(
        entity(2, "Second sky"),
        "AmbientLight",
        default_of::<AmbientLight>(),
    );
    let second = with(second, "FogSettings", json!({ "enabled": "yes" }));
    let unseen = with(entity(3, "Unseen"), "FogSettings", json!({}));
    let room = entity(4, "Room").with_instance(LIT);
    scene("Settings", vec![sky, second, off(unseen), room])
}

/// A scene with one lamp (31), which carries a light of the whole scene.
pub fn lit() -> SceneDocument {
    let lamp = with(
        entity(31, "Lamp"),
        "AmbientLight",
        default_of::<AmbientLight>(),
    );
    scene("Lit", vec![lamp])
}

/// A scene with what the spawner cannot use: a name that is not registered, data that a
/// type cannot read, a reference to no entity, and two fields that a type does not have.
pub fn warned() -> SceneDocument {
    let bird = with(entity(1, "Bird"), "Wings", json!({}));
    let bird = with(bird, "Health", json!({ "current": "many", "max": 1 }));
    let bird = with(bird, "Door", json!({ "switch": id(77) }));
    let bird = with(bird, "Label", json!({ "text": "hi", "size": 3 }));
    let sign = with(entity(2, "Sign"), "Label", json!({ "size": 3 }));
    scene("Warned", vec![bird, sign])
}

/// A scene for the measurement of the time to load: `groups` parents, each with nine
/// children. Every entity has a mesh, a body, a collider and a health, and a door to its
/// parent or to itself. With `materials`, every entity has a material too, which a runtime
/// scene carries as text.
pub fn many(groups: u128, materials: bool) -> SceneDocument {
    let mut entities = Vec::new();
    for number in 0..groups * 10 {
        let parent = number - number % 10;
        let one = with(entity(number + 1, "Thing"), "Mesh", default_of::<Mesh>());
        let one = with(one, "RigidBody", json!("Dynamic"));
        let one = with(one, "Collider", default_of::<Collider>());
        let one = with(one, "Health", health(50));
        let mut one = with(one, "Door", json!({ "switch": id(parent + 1) }));
        if materials {
            one = with(one, "Material", default_of::<Material>());
        }
        let one = one
            .with_transform(at(number as f32, 0.0, 1.0))
            .with_tag("thing");
        entities.push(if number == parent {
            one
        } else {
            one.with_parent(id(parent + 1))
        });
    }
    scene("Many", entities)
}

/// The sources of the test scenes, from memory.
pub fn sources() -> SceneSources {
    let scenes = [(BRANCH, branch()), (TREE, tree()), (LIT, lit())];
    let scenes: HashMap<&str, SceneDocument> = scenes.into_iter().collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

/// Every scene file below `dir`. Build output and hidden folders are left out.
fn scene_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the folder can be read") {
        let path = entry.expect("the entry can be read").path();
        let name = path.file_name().and_then(|name| name.to_str());
        let name = name.unwrap_or_default().to_lowercase();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                scene_files(&path, found);
            }
        } else if name.ends_with(".vscene") {
            found.push(path);
        }
    }
}

/// The scene files of the repository, which is two folders above this crate.
pub fn repository_scenes() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    scene_files(
        &root.canonicalize().expect("the workspace root"),
        &mut found,
    );
    found.sort();
    found
}
