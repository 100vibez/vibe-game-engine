//! Spawns a scene from its text and from its runtime form, and compares the two worlds
//! (REQ-SCENE-028).

// Each test program uses a part of this.
#![allow(dead_code)]

use std::any::{type_name, TypeId};
use std::collections::{BTreeMap, BTreeSet};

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
    AmbientGround, AmbientLight, Camera, CameraExposure, DirectionalLight, LevelWater, Material,
    Mesh, PixelArtView, PointLight, ProbeVolume, ReflectionProbe, SceneBloom, SceneBouncedLight,
    SceneFilm, SceneGrade, SceneSmoothing, Skybox, SpotLight, Sprite, SurfaceLooks, TextInWorld,
    TextOnScreen,
};
use vibe_engine::scene::{
    read_setting, AlwaysLoaded, BuiltScene, ComponentRegistry, InLayer, RuntimeScene,
    SceneDocument, SceneHandle, SceneSources, SceneSpawner, SpawnWarning, Tags,
};
use vibe_engine::ui::Menu;
use vibe_engine::{CameraLens, Parallax, SpriteAnimation, TileLayer};

/// Writes the component of one registered name as text; `None` when the entity has none.
pub type Write = fn(&World, Entity) -> Option<Value>;

/// The writer of one registered name, with the type that it reads from the world. A writer of
/// another type than the one registered under its name would find nothing in either world, and
/// the comparison would pass while it compares nothing: [`writer_problems`] finds that.
#[derive(Clone, Copy, Debug)]
pub struct Writer {
    pub type_id: TypeId,
    pub type_name: &'static str,
    pub write: Write,
}

impl Writer {
    /// The writer of a component of type `T` that is written by `write`.
    pub fn of<T: Component>(write: Write) -> Self {
        Self {
            type_id: TypeId::of::<T>(),
            type_name: type_name::<T>(),
            write,
        }
    }

    /// The writer of a type that is written as text by `serde`.
    pub fn text<T: Component + Serialize>() -> Self {
        Self::of::<T>(text::<T>)
    }
}

/// The writer of a type that is written as text by `serde`.
pub fn text<T: Component + Serialize>(world: &World, entity: Entity) -> Option<Value> {
    let component = world.get::<T>(entity)?;
    Some(serde_json::to_value(component).expect("the component is written as text"))
}

/// The writers of the component types of the engine, by their registered names: one for
/// every component of `component_registry` that is not a setting of a scene.
pub fn engine_writers() -> Vec<(&'static str, Writer)> {
    vec![
        ("AlwaysLoaded", Writer::text::<AlwaysLoaded>()),
        ("AudioListener", Writer::text::<AudioListener>()),
        ("AudioSource", Writer::text::<AudioSource>()),
        ("Camera", Writer::text::<Camera>()),
        ("CameraExposure", Writer::text::<CameraExposure>()),
        ("CameraLens", Writer::text::<CameraLens>()),
        ("CharacterController", Writer::text::<CharacterController>()),
        ("Collider", Writer::text::<Collider>()),
        ("DirectionalLight", Writer::text::<DirectionalLight>()),
        (
            "ExcludeFromLampShadow",
            Writer::text::<vibe_engine::prelude::ExcludeFromLampShadow>(),
        ),
        ("InLayer", Writer::text::<InLayer>()),
        ("LevelWater", Writer::text::<LevelWater>()),
        ("Material", Writer::text::<Material>()),
        ("Menu", Writer::text::<Menu>()),
        ("Mesh", Writer::text::<Mesh>()),
        ("Parallax", Writer::text::<Parallax>()),
        ("PixelArtView", Writer::text::<PixelArtView>()),
        (
            "GlowOfLamp",
            Writer::text::<vibe_engine::render::GlowOfLamp>(),
        ),
        ("PointLight", Writer::text::<PointLight>()),
        ("ProbeVolume", Writer::text::<ProbeVolume>()),
        ("ReflectionProbe", Writer::text::<ReflectionProbe>()),
        ("RigidBody", Writer::text::<RigidBodyType>()),
        ("Skybox", Writer::text::<Skybox>()),
        ("SpotLight", Writer::text::<SpotLight>()),
        ("Sprite", Writer::text::<Sprite>()),
        ("SpriteAnimation", Writer::text::<SpriteAnimation>()),
        ("Surface", Writer::text::<Surface>()),
        ("SurfaceLooks", Writer::text::<SurfaceLooks>()),
        ("TextInWorld", Writer::text::<TextInWorld>()),
        ("TextOnScreen", Writer::text::<TextOnScreen>()),
        ("TileLayer", Writer::text::<TileLayer>()),
        // REQ-SCENE-043.
        ("Ccd", Writer::text::<Ccd>()),
        ("CollisionGroups", Writer::text::<CollisionGroups>()),
        ("Damping", Writer::text::<Damping>()),
        ("ExternalForce", Writer::text::<ExternalForce>()),
        ("GravityScale", Writer::text::<GravityScale>()),
        ("LockedAxes", Writer::text::<LockedAxes>()),
        ("Velocity", Writer::text::<Velocity>()),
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
    let written = writers.iter().filter_map(|(name, writer)| {
        let text = (writer.write)(world, entity)?;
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

/// The names that more than one writer has. Of two writers of one name, the comparison would
/// keep only what the last one wrote.
pub fn twice_written<'a>(writers: &[(&'a str, Writer)]) -> Vec<&'a str> {
    let mut names = BTreeSet::new();
    let all = writers.iter().map(|(name, _)| *name);
    all.filter(|name| !names.insert(*name)).collect()
}

/// What is wrong with the writers for a registry: a name written twice, a name that is no
/// component of the registry, or a writer of another type than the one registered.
pub fn writer_problems(registry: &ComponentRegistry, writers: &[(&str, Writer)]) -> Vec<String> {
    let twice = twice_written(writers).into_iter();
    let mut problems: Vec<String> = twice.map(|name| format!("'{name}' twice")).collect();
    for (name, writer) in writers {
        match registry.type_id_of(name) {
            _ if registry.is_setting(name) => problems.push(format!("'{name}' is a setting")),
            None => problems.push(format!("'{name}' is not registered")),
            Some(registered) if registered != writer.type_id => {
                let read = writer.type_name;
                problems.push(format!("'{name}' is written from {read}, another type"));
            }
            Some(_) => {}
        }
    }
    problems
}

/// What a world has of the entities of one spawn, in the order of the scene.
pub fn seen(world: &World, handle: SceneHandle, writers: &[(&str, Writer)]) -> Vec<Seen> {
    let twice = twice_written(writers);
    assert!(twice.is_empty(), "more than one writer for {twice:?}");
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
        let ground = read_setting::<AmbientGround>(entity, "AmbientGround", &mut warnings);
        let fog = read_setting::<FogSettings>(entity, "FogSettings", &mut warnings);
        let bloom = read_setting::<SceneBloom>(entity, "SceneBloom", &mut warnings);
        let grade = read_setting::<SceneGrade>(entity, "SceneGrade", &mut warnings);
        let film = read_setting::<SceneFilm>(entity, "SceneFilm", &mut warnings);
        let bounced = read_setting::<SceneBouncedLight>(entity, "SceneBouncedLight", &mut warnings);
        let smoothing = read_setting::<SceneSmoothing>(entity, "SceneSmoothing", &mut warnings);
        read.push(format!(
            "{}: {light:?} {ground:?} {fog:?} {bloom:?} {grade:?} {film:?} {bounced:?} \
             {smoothing:?}",
            entity.id
        ));
    }
    (read, warnings)
}

/// The settings of a runtime scene, read in the same way.
pub fn settings_of_runtime(scene: &RuntimeScene) -> (Vec<String>, Vec<SpawnWarning>) {
    let (mut read, mut warnings) = (Vec::new(), Vec::new());
    let own = scene.entities.iter();
    for entity in own.filter(|entity| entity.source_ids.is_empty()) {
        let light = entity.read_setting::<AmbientLight>("AmbientLight", &mut warnings);
        let ground = entity.read_setting::<AmbientGround>("AmbientGround", &mut warnings);
        let fog = entity.read_setting::<FogSettings>("FogSettings", &mut warnings);
        let bloom = entity.read_setting::<SceneBloom>("SceneBloom", &mut warnings);
        let grade = entity.read_setting::<SceneGrade>("SceneGrade", &mut warnings);
        let film = entity.read_setting::<SceneFilm>("SceneFilm", &mut warnings);
        let bounced = entity.read_setting::<SceneBouncedLight>("SceneBouncedLight", &mut warnings);
        let smoothing = entity.read_setting::<SceneSmoothing>("SceneSmoothing", &mut warnings);
        read.push(format!(
            "{}: {light:?} {ground:?} {fog:?} {bloom:?} {grade:?} {film:?} {bounced:?} \
             {smoothing:?}",
            entity.id
        ));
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
/// so that no component is left out of the comparison, and each writer has to read the type
/// registered under its name.
pub fn assert_same(
    scene: &SceneDocument,
    sources: &dyn Fn() -> SceneSources,
    registry: &ComponentRegistry,
    writers: &[(&str, Writer)],
) -> BothWays {
    let problems = writer_problems(registry, writers);
    assert!(problems.is_empty(), "the writers: {problems:?}");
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
