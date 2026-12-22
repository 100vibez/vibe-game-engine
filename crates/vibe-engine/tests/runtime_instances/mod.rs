//! A runtime scene as an instance from code gives the same world as its text scene
//! (REQ-SCENE-028, criterion 5).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::component_registry;
use vibe_engine::core::Transform;
use vibe_engine::ecs::{Entity, World};
use vibe_engine::scene::{
    derived_id, ComponentData, ComponentRegistry, EncodedComponent, IdInText, RuntimeScene,
    SceneDocument, SceneError, SceneHandle, SceneSources, SceneSpawner,
};

use crate::both_ways::{assert_same, bits, engine_writers, seen, Seen, Writer};
use crate::runtime_scenes::{
    at, change, entity, health, id, level, off, registry, repository_scenes, scene, sources, with,
    writers,
};

const GATE: &str = "props/gate.vscene";

/// A type that names an entity in fields that are not an `EntityRef`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Note {
    about: Uuid,
    text: String,
}
vibe_engine::component!(Note);

/// A type with a function of its own, which reads the id of an entity from the text.
struct Target(Uuid);
vibe_engine::component!(Target);

fn spawn_target(world: &mut World, entity: Entity, data: &Value) -> Result<(), String> {
    let id = data.get("id").and_then(Value::as_str);
    let id = id.and_then(|id| Uuid::try_parse(id).ok());
    world.insert(entity, Target(id.ok_or("a target needs the text 'id'")?));
    Ok(())
}

fn target(world: &World, entity: Entity) -> Option<Value> {
    Some(json!({ "id": world.get::<Target>(entity)?.0 }))
}

fn yard_registry() -> ComponentRegistry {
    let mut registry = registry();
    registry.register::<Note>("Note");
    registry.register_spawner::<Target, _>("Target", spawn_target);
    registry
}

fn yard_writers() -> Vec<(&'static str, Writer)> {
    let mut writers = writers();
    writers.push(("Note", Writer::text::<Note>()));
    writers.push(("Target", Writer::of::<Target>(target)));
    writers
}

/// A gate: a post (41), the gate (42) with a door to the post and a note about it, a
/// stray (43) with a door to an entity of the scene around, which is against the rule of
/// a reference, and a latch (44).
fn gate() -> SceneDocument {
    let about = json!({ "about": id(41), "text": id(41).to_string() });
    let gate = with(entity(42, "Gate"), "Door", json!({ "switch": id(41) }));
    let gate = with(gate, "Note", about).with_parent(id(41));
    let stray = with(entity(43, "Stray"), "Door", json!({ "switch": id(1) }));
    let latch = with(entity(44, "Latch"), "Health", health(5)).with_parent(id(42));
    scene("Gate", vec![entity(41, "Post"), gate, stray, latch])
}

/// A yard (1) with two gates: north (2), whose latch gets a door to the yard by a change,
/// and south (3) under the yard. A guard (4) has a note about an entity that is not
/// enabled (5) and a target, and a spy (6) has a door to the post of the north gate by the
/// id that the post has in the world, which is against the rule too.
fn yard() -> SceneDocument {
    let mut bell = change(&[44]);
    let door = ComponentData::from(json!({ "switch": id(1) }));
    bell.add.insert("Door".to_owned(), door);
    let north = entity(2, "North").with_instance(GATE);
    let north = north.with_transform(at(0.0, 0.0, -4.0)).with_override(bell);
    let south = entity(3, "South").with_instance(GATE).with_parent(id(1));
    let note = json!({ "about": id(5), "text": "asleep" });
    let guard = with(entity(4, "Guard"), "Note", note);
    let guard = with(guard, "Target", json!({ "id": id(1) }));
    let post = derived_id(id(2), &[id(41)]);
    let spy = with(entity(6, "Spy"), "Door", json!({ "switch": post }));
    let yard = entity(1, "Yard").with_transform(at(1.0, 2.0, 3.0));
    let asleep = off(entity(5, "Asleep"));
    scene("Yard", vec![yard, north, south, guard, asleep, spy])
}

fn yard_sources() -> SceneSources {
    let scenes: HashMap<&str, SceneDocument> = [(GATE, gate())].into_iter().collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

/// One scene as text and as a runtime scene that was read from bytes, and a world for each
/// way. The runtime world has no sources of scenes.
struct Pair {
    scene: SceneDocument,
    built: RuntimeScene,
    text: World,
    runtime: World,
    writers: Vec<(&'static str, Writer)>,
}

impl Pair {
    fn new(
        scene: SceneDocument,
        sources: &dyn Fn() -> SceneSources,
        registry: &dyn Fn() -> ComponentRegistry,
        writers: Vec<(&'static str, Writer)>,
    ) -> Self {
        let built = RuntimeScene::build(&scene, &sources(), &registry());
        let built = built.expect("the scene is built").scene;
        let bytes = built.to_bytes().expect("the runtime scene is written");
        let mut text = World::new();
        text.insert_resource(sources());
        text.insert_resource(registry());
        let mut runtime = World::new();
        runtime.insert_resource(registry());
        Self {
            scene,
            built: RuntimeScene::from_bytes(&bytes).expect("the bytes are read"),
            text,
            runtime,
            writers,
        }
    }

    /// Spawns one instance each way, and gives what each world has of it.
    fn spawn(&mut self, instance: Uuid, place: Transform) -> (Spawned, Spawned) {
        let (scene, built) = (&self.scene, &self.built);
        let text = SceneSpawner::spawn_instance(&mut self.text, scene, instance, place);
        let text = text.expect("the text scene is spawned as an instance");
        let runtime =
            SceneSpawner::spawn_runtime_instance(&mut self.runtime, built, instance, place);
        let runtime = runtime.expect("the runtime scene is spawned as an instance");
        (
            (text, seen(&self.text, text, &self.writers)),
            (runtime, seen(&self.runtime, runtime, &self.writers)),
        )
    }

    /// Spawns one instance each way, fails when the two differ by criteria 2 and 3, and
    /// gives the handles and what the runtime world has.
    fn same(&mut self, instance: Uuid, place: Transform) -> (SceneHandle, Spawned) {
        let ((text, from_text), runtime) = self.spawn(instance, place);
        assert_eq!(from_text.len(), runtime.1.len(), "'{}'", self.scene.name);
        for (text, runtime) in from_text.iter().zip(&runtime.1) {
            assert_eq!(text, runtime, "scene '{}'", self.scene.name);
        }
        (text, runtime)
    }
}

/// The handle of a spawn and what its world has of it.
type Spawned = (SceneHandle, Vec<Seen>);

fn named<'a>(seen: &'a [Seen], name: &str) -> Vec<&'a Seen> {
    seen.iter().filter(|entity| entity.name == name).collect()
}

/// Criterion 5: an instance from code has the ids, the parents, the transforms and the
/// components that the text scene gives, for a scene with instances inside instances.
#[test]
fn req_scene_028_an_instance_from_code_is_the_same_both_ways() {
    let mut pair = Pair::new(level(), &sources, &registry, writers());
    let (instance, place) = (id(500), at(10.0, 0.0, -3.0));

    let (_, (_, seen)) = pair.same(instance, place);

    assert_eq!(seen.len(), 15);
    // The ids are those of the rule: the instance id, and the ids on the way.
    let (ground, wood, leaf) = (&seen[1], &seen[6], &seen[7]);
    assert_eq!(ground.id, derived_id(instance, &[id(1)]));
    let way = [id(2), id(12), id(21)];
    assert_eq!(wood.id, derived_id(instance, &way));
    // A reference in bytes holds the entity of the same instance.
    assert_eq!(leaf.components["Door"]["switch"], json!(wood.id));
    assert_eq!(leaf.components["Door"]["holds"], json!(wood.id));
    assert_eq!(leaf.parent, (Some(wood.id), Some(wood.id)));
    // An entity without a parent is placed by the transform; one with a parent is not.
    assert_eq!(ground.name, "Ground");
    assert_eq!(ground.transform, bits(&place));
    let camera = &seen[13];
    assert_eq!(camera.parent.0, Some(ground.id));
    assert_eq!(camera.transform, bits(&Transform::default()));
}

/// Criterion 5: one runtime scene is spawned into one world many times. Each instance is
/// removed alone, and an instance id that is in the world is refused.
#[test]
fn req_scene_028_a_runtime_scene_is_an_instance_any_number_of_times() {
    let mut pair = Pair::new(level(), &sources, &registry, writers());
    let (_, (first, one)) = pair.same(id(500), at(0.0, 0.0, 0.0));
    let (text_second, (second, two)) = pair.same(id(501), at(5.0, 0.0, 0.0));
    let (_, (third, three)) = pair.same(id(502), at(0.0, 9.0, 0.0));
    let ids = [&one, &two, &three].map(|seen| seen.iter().map(|entity| entity.id));
    let ids: Vec<Uuid> = ids.into_iter().flatten().collect();
    let different: std::collections::HashSet<&Uuid> = ids.iter().collect();
    assert_eq!((ids.len(), different.len()), (45, 45));

    SceneSpawner::despawn(&mut pair.runtime, second).expect("the instance is removed");
    SceneSpawner::despawn(&mut pair.text, text_second).expect("the instance is removed");
    assert!(SceneSpawner::entities(&pair.runtime, second).is_err());
    for kept in [first, third] {
        let entities = SceneSpawner::entities(&pair.runtime, kept);
        assert_eq!(entities.map(|all| all.len()).ok(), Some(15));
    }

    // An instance id that is in the world: an error, and nothing is spawned.
    let before = pair.runtime.entity_count();
    let place = Transform::default();
    let again =
        SceneSpawner::spawn_runtime_instance(&mut pair.runtime, &pair.built, id(500), place);
    assert!(
        matches!(again, Err(SceneError::IdInWorld { .. })),
        "{again:?}"
    );
    assert_eq!(pair.runtime.entity_count(), before);
    // The id of the instance that was removed is free again.
    pair.same(id(501), at(5.0, 0.0, 0.0));

    // Without an id, each instance gets a new one.
    let new = |world: &mut World| {
        let spawned = SceneSpawner::spawn_new_runtime_instance(world, &pair.built, place);
        seen(world, spawned.expect("a new instance"), &pair.writers)[0].id
    };
    assert_ne!(new(&mut pair.runtime), new(&mut pair.runtime));
}

/// Criterion 5, at the build: a component whose bytes an instance would read as another
/// component is carried as text, and a text that names an entity is noted.
#[test]
fn req_scene_028_the_build_step_carries_as_text_what_an_instance_reads_otherwise() {
    let (registry, writers) = (yard_registry(), yard_writers());
    // The scene as it is: both ways resolve the two doors that are against the rule.
    let ways = assert_same(&yard(), &yard_sources, &registry, &writers);
    let plain = seen(&ways.runtime, ways.runtime_handle, &writers);
    assert!(named(&plain, "Stray")[0].components.contains_key("Door"));
    assert!(named(&plain, "Spy")[0].components.contains_key("Door"));

    let kept = &ways.built.kept_as_text;
    let names = kept.iter();
    let names: Vec<_> = names
        .map(|kept| (kept.entity.as_str(), kept.component.as_str()))
        .collect();
    let gate = [("Gate", "Note"), ("Stray", "Door")];
    let rest = [("Guard", "Note"), ("Spy", "Door")];
    assert_eq!(names, [&gate[..], &gate, &rest].concat());
    let why = "in an instance from code, the bytes give another component than the text";
    assert!(kept.iter().all(|kept| kept.why == why), "{kept:?}");

    let carried = |name: &str, component: &str| {
        let mut entities = ways.built.scene.entities.iter();
        let entity = entities.find(|entity| entity.name == name).expect("built");
        let mut components = entity.components.iter();
        let found = components.find(|(known, _)| known == component);
        let data = found.expect("the component is carried").1.clone();
        (data, entity.ids_in_text.clone())
    };
    // A reference stays in bytes, also one that a change of an instance sets.
    let binary = |(data, _)| matches!(data, EncodedComponent::Binary(_));
    assert!(binary(carried("Gate", "Door")) && binary(carried("Latch", "Door")));
    let first_text = |component: &str, way: &[Uuid]| IdInText {
        component: component.to_owned(),
        text: 0,
        way: way.to_vec(),
    };
    let expected = [first_text("Note", &[id(5)]), first_text("Target", &[id(1)])];
    assert_eq!(carried("Guard", "Note").1, expected);
    let both = |text| IdInText {
        text,
        ..first_text("Note", &[id(2), id(41)])
    };
    assert_eq!(carried("Gate", "Note").1, [both(0), both(1)]);
    assert!(carried("Stray", "Door").1.is_empty());
}

/// Criterion 5: every text that the spawner of a text scene takes as the name of an entity
/// names the same entity in a runtime scene, also where the text is not a reference, and
/// a text that it does not rename is not renamed.
#[test]
fn req_scene_028_an_instance_from_code_names_the_entities_that_the_text_way_names() {
    let mut pair = Pair::new(yard(), &yard_sources, &yard_registry, yard_writers());
    let instance = id(700);
    let (_, (_, seen)) = pair.same(instance, at(3.0, 0.0, 3.0));

    assert_eq!(seen.len(), 13);
    let in_instance = |way: &[u128]| {
        let way: Vec<Uuid> = way.iter().map(|number| id(*number)).collect();
        derived_id(instance, &way)
    };
    // A text that is not a reference: in bytes it would keep the id of the scene as it is.
    let gate = named(&seen, "Gate")[0];
    let post = in_instance(&[2, 41]);
    let note = json!({ "about": post, "text": post.to_string() });
    assert_eq!(gate.components["Note"], note);
    assert_eq!(gate.components["Door"]["holds"], json!(post));
    // A text of a type with a function of its own, and the name of an entity that is not
    // spawned.
    let guard = named(&seen, "Guard")[0];
    assert_eq!(
        guard.components["Target"],
        json!({ "id": in_instance(&[1]) })
    );
    assert_eq!(guard.components["Note"]["about"], json!(in_instance(&[5])));
    // A reference that a change of the scene around sets names an entity of that scene.
    let latch = named(&seen, "Latch")[0];
    assert_eq!(latch.components["Door"]["holds"], json!(in_instance(&[1])));
    assert!(!named(&seen, "Latch")[1].components.contains_key("Door"));
    // A reference against the rule names no entity of the instance, both ways.
    assert!(!named(&seen, "Stray")[0].components.contains_key("Door"));
    assert!(!named(&seen, "Spy")[0].components.contains_key("Door"));
}

/// The comparison of instances itself: a runtime scene that does not say which text names
/// an entity gives another world than the text scene.
#[test]
fn req_scene_028_the_comparison_of_instances_sees_a_text_that_is_not_renamed() {
    let mut pair = Pair::new(yard(), &yard_sources, &yard_registry, yard_writers());
    let mut entities = pair.built.entities.iter_mut();
    let guard = entities
        .find(|entity| entity.name == "Guard")
        .expect("built");
    guard.ids_in_text.clear();

    let ((_, text), (_, runtime)) = pair.spawn(id(700), Transform::default());

    let differ = text
        .iter()
        .zip(&runtime)
        .filter(|(text, runtime)| text != runtime);
    let differ: Vec<&str> = differ.map(|(text, _)| text.name.as_str()).collect();
    assert_eq!(differ, ["Guard"]);
    let guard = named(&runtime, "Guard")[0];
    assert_eq!(guard.components["Target"], json!({ "id": id(1) }));
}

/// Criteria 5 and 7: every scene file of the repository is the same both ways as an
/// instance from code.
#[test]
fn req_scene_028_every_scene_file_of_the_repository_is_the_same_as_an_instance() {
    for file in &repository_scenes() {
        let scene = SceneDocument::load(file).expect("the scene file is read");
        let files = &SceneSources::files;
        let mut pair = Pair::new(scene, files, &component_registry, engine_writers());
        let (_, (_, seen)) = pair.same(id(900), at(1.0, 2.0, 3.0));
        assert!(!seen.is_empty(), "{file:?}");
    }
}
