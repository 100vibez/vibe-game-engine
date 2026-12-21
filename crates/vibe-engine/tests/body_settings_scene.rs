//! The physics components that set how a body moves and what it touches are read from a
//! scene file (REQ-SCENE-043).

mod both_ways;

use both_ways::{assert_same, engine_writers};
use serde::Serialize;
use serde_json::{json, Value};
use vibe_engine::core::{Clock, FixedTime, Transform, World};
use vibe_engine::ecs::{Component, Entity};
use vibe_engine::physics::{
    Ccd, CollisionGroups, Damping, ExternalForce, GravityScale, LockedAxes, Velocity,
};
use vibe_engine::scene::{
    EncodedComponent, EntityIdMap, SceneDocument, SceneSources, SceneSpawner, SpawnProblem,
};
use vibe_engine::{component_registry, Game};

/// A crate with every one of the components, each of the structs with a field left out.
const CRATE: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Yard",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Crate",
            "components": {
                "RigidBody": "Dynamic",
                "Collider": { "shape": { "Box": { "half_extents": [0.5, 0.5, 0.5] } } },
                "Velocity": { "linear": [2.0, 0.0, -1.0] },
                "GravityScale": 0.5,
                "Damping": { "linear": 0.3 },
                "LockedAxes": { "rotation_x": true, "rotation_z": true },
                "Ccd": "Enabled",
                "CollisionGroups": { "memberships": 2 },
                "ExternalForce": { "force": [0.0, 5.0, 0.0] }
            }
        }
    ]
}"#;

/// The names of the components of this requirement.
const NAMES: [&str; 7] = [
    "Velocity",
    "GravityScale",
    "Damping",
    "LockedAxes",
    "Ccd",
    "CollisionGroups",
    "ExternalForce",
];

/// A component of an entity, written as text by its type.
fn text<T: Component + Serialize>(world: &World, entity: Entity) -> Value {
    let component = world
        .get::<T>(entity)
        .expect("the entity has the component");
    serde_json::to_value(component).expect("the component is written")
}

/// Each component of the requirement on the entity, by its name, written as text.
fn written(world: &World, entity: Entity) -> Vec<(&'static str, Value)> {
    vec![
        ("Velocity", text::<Velocity>(world, entity)),
        ("GravityScale", text::<GravityScale>(world, entity)),
        ("Damping", text::<Damping>(world, entity)),
        ("LockedAxes", text::<LockedAxes>(world, entity)),
        ("Ccd", text::<Ccd>(world, entity)),
        ("CollisionGroups", text::<CollisionGroups>(world, entity)),
        ("ExternalForce", text::<ExternalForce>(world, entity)),
    ]
}

/// Spawns the scene with the registry of the engine; the world and its first entity.
fn spawned(scene: &SceneDocument) -> (World, Entity) {
    let mut world = World::new();
    world.insert_resource(component_registry());
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, scene).expect("the scene spawns");
    assert_eq!(warnings, []);
    let ids = world.resource::<EntityIdMap>().clone();
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    (world, entity)
}

fn the_crate() -> SceneDocument {
    SceneDocument::from_json(CRATE).expect("the scene is read")
}

/// Criterion 1: the values of the file, and the defaults of the physics crate for the
/// fields that the file leaves out.
#[test]
fn req_scene_043_the_components_of_a_scene_file_have_its_values() {
    let (world, entity) = spawned(&the_crate());

    let velocity = world.get::<Velocity>(entity).expect("a velocity");
    assert_eq!(velocity.linear.to_array(), [2.0, 0.0, -1.0]);
    assert_eq!(velocity.angular, Velocity::default().angular);
    assert_eq!(world.get::<GravityScale>(entity).map(|g| g.0), Some(0.5));
    let damping = world.get::<Damping>(entity).expect("a damping");
    assert_eq!((damping.linear, damping.angular), (0.3, 0.0));
    let locked = world.get::<LockedAxes>(entity).expect("locked axes");
    assert!(locked.rotation_x && locked.rotation_z);
    assert!(!locked.rotation_y);
    assert!(!(locked.translation_x || locked.translation_y || locked.translation_z));
    assert!(matches!(world.get::<Ccd>(entity), Some(Ccd::Enabled)));
    let groups = world.get::<CollisionGroups>(entity).expect("groups");
    assert_eq!((groups.memberships, groups.filters), (2, u32::MAX));
    let force = world.get::<ExternalForce>(entity).expect("a force");
    assert_eq!(force.force.to_array(), [0.0, 5.0, 0.0]);
    assert_eq!(force.torque, ExternalForce::default().torque);
}

/// Criterion 2: a struct written `{}` is the default of the physics crate.
#[test]
fn req_scene_043_a_struct_without_fields_is_the_default_of_the_physics_crate() {
    let mut scene = the_crate();
    let components = &mut scene.entities[0].components;
    for name in [
        "Velocity",
        "Damping",
        "LockedAxes",
        "CollisionGroups",
        "ExternalForce",
    ] {
        components.insert(name.to_owned(), json!({}).into());
    }

    let (world, entity) = spawned(&scene);

    let expected = [
        ("Velocity", json!(Velocity::default())),
        ("Damping", json!(Damping::default())),
        ("LockedAxes", json!(LockedAxes::default())),
        ("CollisionGroups", json!(CollisionGroups::default())),
        ("ExternalForce", json!(ExternalForce::default())),
    ];
    let written = written(&world, entity);
    for (name, value) in expected {
        let found = written.iter().find(|(written, _)| *written == name);
        assert_eq!(found.map(|(_, value)| value), Some(&value), "{name}");
    }
}

/// Criterion 3: the scene saved and read again, and the scene that is written from the
/// spawned components, give the same components.
#[test]
fn req_scene_043_the_components_round_trip_on_save() {
    let scene = the_crate();
    let (world, entity) = spawned(&scene);
    let first = written(&world, entity);

    let saved = scene.to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&saved).expect("the scene is read");
    let (world, entity) = spawned(&read);
    assert_eq!(written(&world, entity), first);

    let mut from_world = scene.clone();
    let id = from_world.entities[0].id;
    for (name, value) in &first {
        let set = from_world.set_component(id, name, value);
        set.expect("the component is written into the scene");
    }
    let saved = from_world.to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&saved).expect("the scene is read");
    let (world, entity) = spawned(&read);
    assert_eq!(written(&world, entity), first);
}

/// Criterion 4: each component has a binary encoding, and a runtime scene in a pack gives
/// the same world as the text scene.
#[test]
fn req_scene_043_the_components_go_through_a_runtime_scene() {
    let registry = component_registry();
    let scene = the_crate();
    for name in NAMES {
        let data = &scene.entities[0].components[name];
        let encoded = registry.encode(name, &data.0);
        let encoded = encoded.expect("the data is encoded");
        assert!(
            matches!(encoded.data, EncodedComponent::Binary(_)),
            "{name}: {encoded:?}"
        );
    }

    let ways = assert_same(&scene, &SceneSources::files, &registry, &engine_writers());

    assert_eq!(ways.built.warnings, []);
    assert_eq!(ways.built.kept_as_text, []);
}

/// Criterion 5: an impulse is not a component of a scene.
#[test]
fn req_scene_043_an_impulse_in_a_scene_is_a_name_that_is_not_registered() {
    let mut scene = the_crate();
    let impulse = json!({ "impulse": [0.0, 1.0, 0.0] });
    let components = &mut scene.entities[0].components;
    components.insert("ExternalImpulse".to_owned(), impulse.into());
    let mut world = World::new();
    world.insert_resource(component_registry());

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    let ids = world.resource::<EntityIdMap>().clone();
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert_eq!(written(&world, entity).len(), NAMES.len());
    let found: Vec<_> = warnings
        .iter()
        .map(|w| (w.component.as_str(), &w.problem))
        .collect();
    assert_eq!(
        found,
        [("ExternalImpulse", &SpawnProblem::UnknownComponent)]
    );
}

/// Criterion 6: in a `Game`, a body of the scene starts with the velocity of the file, and
/// falls with its gravity scale.
#[test]
fn req_scene_043_a_body_of_a_game_moves_as_its_scene_says() {
    let mut scene = the_crate();
    let components = &mut scene.entities[0].components;
    for name in ["Damping", "LockedAxes", "ExternalForce", "CollisionGroups"] {
        components.remove(name);
    }
    components.insert("GravityScale".to_owned(), json!(0.0).into());
    let mut app = Game::new().scene_document(scene.clone()).into_app();

    let step = app.world().resource::<FixedTime>().step();
    let steps = 60;
    for _ in 0..steps {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }

    let ids = app.world().resource::<EntityIdMap>().clone();
    let body = ids.get_entity(scene.entities[0].id).expect("spawned");
    let place = app.world().get::<Transform>(body).map(|t| t.position);
    let place = place.expect("the body has a transform").to_array();
    let time = step.as_secs_f32() * steps as f32;
    let expected = [2.0 * time, 0.0, -time];
    for (axis, (found, wanted)) in place.iter().zip(expected).enumerate() {
        assert!((found - wanted).abs() < 0.1, "axis {axis}: {place:?}");
    }
}
