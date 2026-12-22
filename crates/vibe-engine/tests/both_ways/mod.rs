//! Spawns a scene from its text and from its runtime form, and compares the two worlds
//! (REQ-SCENE-028).

// Each test program uses a part of this.
#![allow(dead_code)]

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;
use vibe_engine::audio::{AudioListener, AudioSource, Surface};
use vibe_engine::core::{Children, ChildrenIds, EntityId, Name, Parent, ParentId, Transform};
use vibe_engine::ecs::{Component, Entity, World};
use vibe_engine::physics::{
    Ccd, CharacterController, Collider, CollisionGroups, Damping, ExternalForce, GravityScale,
    LockedAxes, RigidBodyType, Velocity,
};
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{
    AmbientLight, Camera, CameraExposure, DirectionalLight, Material, Mesh, PixelArtView,
    PointLight, ProbeVolume, ReflectionProbe, Skybox, SpotLight, Sprite, TextInWorld, TextOnScreen,
};
use vibe_engine::scene::{
    read_setting, AlwaysLoaded, BuiltScene, ComponentRegistry, InLayer, RuntimeScene,
    SceneDocument, SceneHandle, SceneSources, SceneSpawner, SpawnWarning, Tags,
};
use vibe_engine::ui::Menu;
use vibe_engine::{Parallax, SpriteAnimation, TileLayer};

/// Writes the component of one registered name as text; `None` when the entity has none.
pub type Writer = fn(&World, Entity) -> Option<Value>;

/// The writer of a type that is written as text by `serde`.
pub fn text<T: Component + Serialize>(world: &World, entity: Entity) -> Option<Value> {
    let component = world.get::<T>(entity)?;
    Some(serde_json::to_value(component).expect("the component is written as text"))
}

/// The writers of the component types of the engine, by their registered names: one for
/// every component of `component_registry` that is not a setting of a scene.
pub fn engine_writers() -> Vec<(&'static str, Writer)> {
    vec![
        ("AlwaysLoaded", text::<AlwaysLoaded>),
        ("AudioListener", text::<AudioListener>),
        ("AudioSource", text::<AudioSource>),
        ("Camera", text::<Camera>),
        ("CameraExposure", text::<CameraExposure>),
        ("CharacterController", text::<CharacterController>),
        ("Collider", text::<Collider>),
        ("DirectionalLight", text::<DirectionalLight>),
        ("InLayer", text::<InLayer>),
        ("Material", text::<Material>),
        ("Menu", text::<Menu>),
        ("Mesh", text::<Mesh>),
        ("Parallax", text::<Parallax>),
        ("PixelArtView", text::<PixelArtView>),
        ("PointLight", text::<PointLight>),
        ("ProbeVolume", text::<ProbeVolume>),
        ("ReflectionProbe", text::<ReflectionProbe>),
        ("RigidBody", text::<RigidBodyType>),
        ("Skybox", text::<Skybox>),
        ("SpotLight", text::<SpotLight>),
        ("Sprite", text::<Sprite>),
        ("SpriteAnimation", text::<SpriteAnimation>),
        ("Surface", text::<Surface>),
        ("TextInWorld", text::<TextInWorld>),
        ("TextOnScreen", text::<TextOnScreen>),
        ("TileLayer", text::<TileLayer>),
        // REQ-SCENE-043.
        ("Ccd", text::<Ccd>),
        ("CollisionGroups", text::<CollisionGroups>),
        ("Damping", text::<Damping>),
        ("ExternalForce", text::<ExternalForce>),
        ("GravityScale", text::<GravityScale>),
        ("LockedAxes", text::<LockedAxes>),
        ("Velocity", text::<Velocity>),
    ]
}

/// What a world has of one entity of a spawned scene.
#[derive(Debug, PartialEq)]
pub struct Seen {
    pub id: Uuid,
    pub name: String,
    pub tags: Vec<String>,
    /// The position, the rotation and the scale, each number by its bits.
    pub transform: Vec<u32>,
    /// The parent by the entity of the world, and by the id.
    pub parent: (Option<Uuid>, Option<Uuid>),
    /// The children in their order, by the entities of the world, and by the ids.
    pub children: (Vec<Uuid>, Vec<Uuid>),
    /// The components by their registered names, each written as text.
    pub components: BTreeMap<String, Value>,
}

/// The id of an entity of the world.
pub fn id_of(world: &World, entity: Entity) -> Uuid {
    world
        .get::<EntityId>(entity)
        .expect("the entity has an id")
        .0
}

/// The position, the rotation and the scale of a transform, each number by its bits.
pub fn bits(transform: &Transform) -> Vec<u32> {
    let position = transform.position.to_array().into_iter();
    let numbers = position
        .chain(transform.rotation.to_array())
        .chain(transform.scale.to_array());
    numbers.map(f32::to_bits).collect()
}

fn seen_entity(world: &World, entity: Entity, writers: &[(&str, Writer)]) -> Seen {
    let get_name = world.get::<Name>(entity).expect("the entity has a name");
    let tags = world.get::<Tags>(entity).expect("the entity has tags");
    let transform = world.get::<Transform>(entity).expect("a transform");
    let parent = world.get::<Parent>(entity).map(|parent| parent.get());
    let children = world.get::<Children>(entity);
    let children = children.map_or(Vec::new(), |all| all.iter().copied().collect());
    let child_ids = world.get::<ChildrenIds>(entity);
    let written = writers.iter().filter_map(|(name, write)| {
        let text = write(world, entity)?;
        Some(((*name).to_owned(), text))
    });
    Seen {
        id: id_of(world, entity),
        name: get_name.0.clone(),
        tags: tags.iter().map(str::to_owned).collect(),
        transform: bits(transform),
        parent: (
            parent.map(|parent| id_of(world, parent)),
            world.get::<ParentId>(entity).and_then(|parent| parent.0),
        ),
        children: (
            children
                .into_iter()
                .map(|child| id_of(world, child))
                .collect(),
            child_ids.map_or(Vec::new(), |ids| ids.0.clone()),
        ),
        components: written.collect(),
    }
}

/// What a world has of the entities of one spawn, in the order of the scene.
pub fn seen(world: &World, handle: SceneHandle, writers: &[(&str, Writer)]) -> Vec<Seen> {
    let entities = SceneSpawner::entities(world, handle).expect("the scene is spawned");
    let seen = entities.into_iter();
    seen.map(|entity| seen_entity(world, entity, writers))
        .collect()
}

/// What a world has of the entities of some spawns, by their ids. The children of an
/// entity are sorted: the children that came with different cells are in the order in
/// which the cells were loaded, not in that of the text scene.
pub fn by_id(
    world: &World,
    spawns: &[SceneHandle],
    writers: &[(&str, Writer)],
) -> BTreeMap<Uuid, Seen> {
    let all = spawns.iter().flat_map(|spawn| seen(world, *spawn, writers));
    let sorted = all.map(|mut entity| {
        entity.children.0.sort_unstable();
        entity.children.1.sort_unstable();
        (entity.id, entity)
    });
    sorted.collect()
}

/// The settings of a scene as the loader of a text scene reads them: from each spawned
/// entity that the scene has itself, each setting as it is read, and the warnings.
pub fn settings_of_text(scene: &SceneDocument) -> (Vec<String>, Vec<SpawnWarning>) {
    let (mut read, mut warnings) = (Vec::new(), Vec::new());
    for entity in scene.spawned_entities() {
        let light = read_setting::<AmbientLight>(entity, "AmbientLight", &mut warnings);
        let fog = read_setting::<FogSettings>(entity, "FogSettings", &mut warnings);
        read.push(format!("{}: {light:?} {fog:?}", entity.id));
    }
    (read, warnings)
}

/// The settings of a runtime scene, read in the same way.
pub fn settings_of_runtime(scene: &RuntimeScene) -> (Vec<String>, Vec<SpawnWarning>) {
    let (mut read, mut warnings) = (Vec::new(), Vec::new());
    let own = scene.entities.iter();
    for entity in own.filter(|entity| entity.source_ids.is_empty()) {
        let light = entity.read_setting::<AmbientLight>("AmbientLight", &mut warnings);
        let fog = entity.read_setting::<FogSettings>("FogSettings", &mut warnings);
        read.push(format!("{}: {light:?} {fog:?}", entity.id));
    }
    (read, warnings)
}

/// A scene that was spawned both ways, each into a world of its own.
pub struct BothWays {
    pub text: World,
    pub text_handle: SceneHandle,
    pub text_warnings: Vec<SpawnWarning>,
    pub built: BuiltScene,
    pub runtime: World,
    pub runtime_handle: SceneHandle,
    pub runtime_warnings: Vec<SpawnWarning>,
}

/// Spawns a runtime scene into a new world, which has no sources of scenes.
pub fn spawn_runtime(
    scene: &RuntimeScene,
    registry: &ComponentRegistry,
) -> (World, SceneHandle, Vec<SpawnWarning>) {
    let mut world = World::new();
    let spawned = SceneSpawner::spawn_runtime_with(&mut world, scene, registry);
    let (handle, warnings) = spawned.expect("the runtime scene spawns");
    (world, handle, warnings)
}

/// Spawns the text scene, builds its runtime scene, writes that as bytes, reads the bytes
/// and spawns what was read.
pub fn both_ways(
    scene: &SceneDocument,
    sources: &dyn Fn() -> SceneSources,
    registry: &ComponentRegistry,
) -> BothWays {
    let mut text = World::new();
    text.insert_resource(sources());
    let spawned = SceneSpawner::spawn_with(&mut text, scene, registry);
    let (text_handle, text_warnings) = spawned.expect("the text scene spawns");

    let built = RuntimeScene::build(scene, &sources(), registry).expect("the scene is built");
    let bytes = built
        .scene
        .to_bytes()
        .expect("the runtime scene is written");
    let read = RuntimeScene::from_bytes(&bytes).expect("the bytes are read");
    assert_eq!(read, built.scene, "the bytes give another runtime scene");
    let (runtime, runtime_handle, runtime_warnings) = spawn_runtime(&read, registry);
    BothWays {
        text,
        text_handle,
        text_warnings,
        built,
        runtime,
        runtime_handle,
        runtime_warnings,
    }
}

/// Spawns a scene both ways and fails when the two worlds differ, by criteria 2 to 4 of
/// REQ-SCENE-028. Every registered component name that the scene uses has to have a writer,
/// so that no component is left out of the comparison.
pub fn assert_same(
    scene: &SceneDocument,
    sources: &dyn Fn() -> SceneSources,
    registry: &ComponentRegistry,
    writers: &[(&str, Writer)],
) -> BothWays {
    let whole = scene.without_instances(&sources()).expect("instances");
    let used = whole
        .entities
        .iter()
        .flat_map(|entity| entity.components.keys());
    for name in used.filter(|name| registry.is_registered(name) && !registry.is_setting(name)) {
        let known = writers.iter().any(|(writer, _)| writer == name);
        assert!(
            known,
            "the comparison has no writer for the component '{name}'"
        );
    }
    let ways = both_ways(scene, sources, registry);
    let text = seen(&ways.text, ways.text_handle, writers);
    let runtime = seen(&ways.runtime, ways.runtime_handle, writers);
    assert_eq!(text.len(), runtime.len(), "scene '{}'", scene.name);
    for (text, runtime) in text.iter().zip(&runtime) {
        assert_eq!(text, runtime, "scene '{}'", scene.name);
    }
    assert_eq!(
        ways.text_warnings, ways.built.warnings,
        "scene '{}'",
        scene.name
    );
    let settings = settings_of_runtime(&ways.built.scene);
    assert_eq!(settings_of_text(scene), settings, "scene '{}'", scene.name);
    ways
}
