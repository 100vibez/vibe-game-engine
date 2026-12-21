//! The tests of criteria 7 to 9 of REQ-PHYS-007: the components of the physics in 2D in a
//! scene file. They are tests of the library, so that the test job of every pull request runs
//! them.

use glam::{Quat, Vec2, Vec3};
use serde::Serialize;
use serde_json::{json, Value};
use vibe_core::ecs::{Component, Entity};
use vibe_core::{Clock, FixedTime, Transform, World};
use vibe_scene::{
    AxisBox, EncodedComponent, EntityIdMap, Extent, SceneDocument, SceneSpawner, SpawnProblem,
};

use super::*;
use crate::{component_registry, Game};

/// The registry of a game with the physics in 2D.
fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    register_physics_2d(&mut registry);
    registry
}

/// A crate with every component of a body in 2D, each struct with a field left out, at x 3,
/// y 2 and z -1.5, turned by 30 degrees about z, the ground of a level with colliders from
/// its tiles, a character that passes one-way colliders, and a platform that is solid from
/// the right.
const YARD: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Yard",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Crate",
            "transform": {
                "position": [3.0, 2.0, -1.5],
                "rotation": [0.0, 0.0, 0.25881905, 0.9659258],
                "scale": [2.0, 2.0, 1.0]
            },
            "components": {
                "RigidBody2d": "Dynamic",
                "Collider2d": { "shape": { "Box": { "half_extents": [0.5, 0.25] } }, "friction": 0.0 },
                "Velocity2d": { "linear": [2.0, 0.0] },
                "GravityScale2d": 0.0,
                "Damping2d": { "linear": 0.3 },
                "LockedAxes2d": { "rotation": true },
                "Ccd2d": "Enabled",
                "CollisionGroups2d": { "memberships": 2 },
                "ExternalForce2d": { "force": [0.0, 5.0] }
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000003",
            "name": "Ground",
            "components": {
                "TileColliders": { "friction": 0.0 }
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000004",
            "name": "Hero",
            "components": {
                "CharacterController2d": { "max_step_height": 0.25, "jump_height": 2.4 },
                "PassOneWay": {}
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000005",
            "name": "Ledge",
            "components": {
                "OneWay": { "normal": [1.0, 0.0] }
            }
        }
    ]
}"#;

/// The names of the components of the character, and of the platform.
const CHARACTER: [&str; 2] = ["CharacterController2d", "PassOneWay"];
const PLATFORM: &str = "OneWay";

/// Every name of the 2D physics in a scene.
fn all_names() -> impl Iterator<Item = &'static str> {
    let others = CHARACTER.iter().chain(&[PLATFORM, "TileColliders"]);
    NAMES.iter().chain(others).copied()
}

/// The names of the components of the crate.
const NAMES: [&str; 9] = [
    "RigidBody2d",
    "Collider2d",
    "Velocity2d",
    "GravityScale2d",
    "Damping2d",
    "LockedAxes2d",
    "Ccd2d",
    "CollisionGroups2d",
    "ExternalForce2d",
];

fn yard() -> SceneDocument {
    SceneDocument::from_json(YARD).expect("the scene is read")
}

/// A component of an entity, written as text by its type.
fn text<T: Component + Serialize>(world: &World, entity: Entity) -> Value {
    let component = world.get::<T>(entity);
    serde_json::to_value(component.expect("the entity has the component")).expect("written")
}

/// Each component of the crate, by its name, written as text.
fn written(world: &World, entity: Entity) -> Vec<(&'static str, Value)> {
    vec![
        ("RigidBody2d", text::<RigidBodyType>(world, entity)),
        ("Collider2d", text::<Collider>(world, entity)),
        ("Velocity2d", text::<Velocity>(world, entity)),
        ("GravityScale2d", text::<GravityScale>(world, entity)),
        ("Damping2d", text::<Damping>(world, entity)),
        ("LockedAxes2d", text::<LockedAxes>(world, entity)),
        ("Ccd2d", text::<Ccd>(world, entity)),
        ("CollisionGroups2d", text::<CollisionGroups>(world, entity)),
        ("ExternalForce2d", text::<ExternalForce>(world, entity)),
    ]
}

/// The components of the character and of the platform, by their names, written as text.
fn written_others(world: &World, entities: &[Entity]) -> Vec<(&'static str, Value)> {
    vec![
        (
            "CharacterController2d",
            text::<CharacterController>(world, entities[2]),
        ),
        ("PassOneWay", text::<PassOneWay>(world, entities[2])),
        ("OneWay", text::<OneWay>(world, entities[3])),
    ]
}

/// Spawns the scene with the registry of a game with the physics in 2D, without a warning; the world and the
/// entities of the scene in their order.
fn spawned(scene: &SceneDocument) -> (World, Vec<Entity>) {
    let mut world = World::new();
    world.insert_resource(registry());
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, scene).expect("spawned");
    assert_eq!(warnings, []);
    let ids = world.resource::<EntityIdMap>().clone();
    let entities = scene
        .entities
        .iter()
        .map(|entity| ids.get_entity(entity.id));
    let entities = entities.collect::<Option<Vec<_>>>();
    (world, entities.expect("every entity is spawned"))
}

/// Criterion 7: the values of the file, and the defaults of the 2D crate for the fields that
/// the file leaves out.
#[test]
fn req_phys_007_the_2d_components_of_a_scene_file_have_its_values() {
    let (world, entities) = spawned(&yard());
    let (body, ground) = (entities[0], entities[1]);

    assert_eq!(
        world.get::<RigidBodyType>(body),
        Some(&RigidBodyType::Dynamic)
    );
    let collider = world.get::<Collider>(body).expect("a collider");
    assert!(
        matches!(collider.shape, ColliderShape::Box { half_extents } if half_extents == Vec2::new(0.5, 0.25))
    );
    assert_eq!(collider.friction, 0.0);
    assert_eq!(collider.density, Collider::default().density);
    let velocity = world.get::<Velocity>(body).expect("a velocity");
    assert_eq!(
        (velocity.linear, velocity.angular),
        (Vec2::new(2.0, 0.0), 0.0)
    );
    assert_eq!(world.get::<GravityScale>(body).map(|g| g.0), Some(0.0));
    let damping = world.get::<Damping>(body).expect("a damping");
    assert_eq!((damping.linear, damping.angular), (0.3, 0.0));
    let locked = world.get::<LockedAxes>(body).expect("locked axes");
    assert!(locked.rotation && !locked.translation_x && !locked.translation_y);
    assert!(matches!(world.get::<Ccd>(body), Some(Ccd::Enabled)));
    let groups = world.get::<CollisionGroups>(body).expect("groups");
    assert_eq!((groups.memberships, groups.filters), (2, u32::MAX));
    let force = world.get::<ExternalForce>(body).expect("a force");
    assert_eq!((force.force, force.torque), (Vec2::new(0.0, 5.0), 0.0));
    let tiles = world.get::<TileColliders>(ground);
    assert_eq!(tiles, Some(&TileColliders::default().with_friction(0.0)));
    // A component of 3D with the name that the 2D one has in Rust is not given.
    assert!(world.get::<vibe_physics::Collider>(body).is_none());
    assert!(world.get::<vibe_physics::RigidBodyType>(body).is_none());

    let (hero, ledge) = (entities[2], entities[3]);
    let controller = world
        .get::<CharacterController>(hero)
        .expect("a controller");
    let expected = CharacterController {
        max_step_height: 0.25,
        jump_height: 2.4,
        ..CharacterController::default()
    };
    assert_eq!(controller, &expected);
    assert!(world
        .get::<vibe_physics::CharacterController>(hero)
        .is_none());
    assert_eq!(world.get::<PassOneWay>(hero), Some(&PassOneWay));
    assert_eq!(world.get::<OneWay>(ledge), Some(&OneWay::new(Vec2::X)));
}

/// Criterion 7: every 2D shape is read as written, and `{}` is the default of each type.
#[test]
fn req_phys_007_every_2d_shape_and_every_default_is_read() {
    let shapes = [
        json!({ "Box": { "half_extents": [1.0, 2.0] } }),
        json!({ "Circle": { "radius": 0.5 } }),
        json!({ "Capsule": { "half_height": 1.0, "radius": 0.25 } }),
        json!({ "ConvexPolygon": { "points": [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] } }),
        json!({ "Segment": { "a": [0.0, 0.0], "b": [4.0, 0.0] } }),
        json!({ "Segments": { "segments": [[[0.0, 0.0], [4.0, 0.0]], [[4.0, 0.0], [4.0, 2.0]]] } }),
        json!({ "Triangle": { "a": [0.0, 0.0], "b": [1.0, 0.0], "c": [0.0, 1.0] } }),
    ];
    for shape in shapes {
        let mut scene = yard();
        let collider = json!({ "shape": shape.clone() });
        let components = &mut scene.entities[0].components;
        components.insert("Collider2d".to_owned(), collider.into());
        let (world, entities) = spawned(&scene);
        let collider = world.get::<Collider>(entities[0]).expect("a collider");
        assert_eq!(serde_json::to_value(&collider.shape).ok(), Some(shape));
    }

    let mut scene = yard();
    for name in all_names() {
        if !matches!(name, "RigidBody2d" | "GravityScale2d" | "Ccd2d") {
            let components = &mut scene.entities[0].components;
            components.insert(name.to_owned(), json!({}).into());
        }
    }
    let (world, entities) = spawned(&scene);
    let expected = [
        ("Collider2d", json!(Collider::default())),
        ("Velocity2d", json!(Velocity::default())),
        ("Damping2d", json!(Damping::default())),
        ("LockedAxes2d", json!(LockedAxes::default())),
        ("CollisionGroups2d", json!(CollisionGroups::default())),
        ("ExternalForce2d", json!(ExternalForce::default())),
    ];
    let written = written(&world, entities[0]);
    for (name, value) in expected {
        let found = written.iter().find(|(written, _)| *written == name);
        assert_eq!(found.map(|(_, value)| value), Some(&value), "{name}");
    }
    let tiles = world.get::<TileColliders>(entities[0]);
    assert_eq!(tiles, Some(&TileColliders::default()));
    let controller = world.get::<CharacterController>(entities[0]);
    assert_eq!(controller, Some(&CharacterController::default()));
    assert_eq!(world.get::<OneWay>(entities[0]), Some(&OneWay::default()));
    assert_eq!(world.get::<PassOneWay>(entities[0]), Some(&PassOneWay));
}

/// REQ-PHYS-032, criterion 9: a `Collider2d` has the impacts of a `Collider`.
#[test]
fn req_phys_032_a_2d_collider_has_the_impacts_of_a_scene_file() {
    let mut scene = yard();
    let collider = json!({ "shape": { "Circle": { "radius": 0.5 } }, "impact_events": true });
    let components = &mut scene.entities[0].components;
    components.insert("Collider2d".to_owned(), collider.into());
    let (world, entities) = spawned(&scene);
    let collider = world.get::<Collider>(entities[0]).expect("a collider");
    assert!(collider.impact_events);
    assert_eq!(collider.impact_threshold, 0.5);
    let types = registry().component_types();
    let described = types.get("Collider2d").expect("described");
    assert_eq!(described.unit_of("impact_threshold"), Some("N·s"));
}

/// Criterion 8: the scene saved and read again, and the scene that is written from the
/// spawned components, give the same components; each has a binary encoding.
#[test]
fn req_phys_007_the_2d_components_round_trip_through_a_scene_file() {
    let scene = yard();
    let (world, entities) = spawned(&scene);
    let first = written(&world, entities[0]);
    let tiles = text::<TileColliders>(&world, entities[1]);
    let others = written_others(&world, &entities);
    assert_eq!(others[1], ("PassOneWay", json!({})));

    let saved = scene.to_json().expect("the scene is written");
    let (world, entities) = spawned(&SceneDocument::from_json(&saved).expect("read"));
    assert_eq!(written(&world, entities[0]), first);
    assert_eq!(text::<TileColliders>(&world, entities[1]), tiles);
    assert_eq!(written_others(&world, &entities), others);

    let mut from_world = SceneDocument::from_json(&saved).expect("read");
    for (name, value) in &first {
        let set = from_world.set_component(from_world.entities[0].id, name, value);
        set.expect("the component is written into the scene");
    }
    let ground = from_world.entities[1].id;
    let set = from_world.set_component(ground, "TileColliders", &tiles);
    set.expect("the component is written into the scene");
    for (name, value) in &others {
        let index = if *name == PLATFORM { 3 } else { 2 };
        let id = from_world.entities[index].id;
        let set = from_world.set_component(id, name, value);
        set.expect("the component is written into the scene");
    }
    let saved = from_world.to_json().expect("the scene is written");
    let (world, entities) = spawned(&SceneDocument::from_json(&saved).expect("read"));
    assert_eq!(written(&world, entities[0]), first);
    assert_eq!(text::<TileColliders>(&world, entities[1]), tiles);
    assert_eq!(written_others(&world, &entities), others);

    let registry = registry();
    let data = |entity: usize, name: &str| scene.entities[entity].components[name].0.clone();
    let all = NAMES.iter().map(|name| (0, *name)).chain([
        (1, "TileColliders"),
        (2, CHARACTER[0]),
        (2, CHARACTER[1]),
        (3, PLATFORM),
    ]);
    for (entity, name) in all {
        let encoded = registry.encode(name, &data(entity, name)).expect("encoded");
        let binary = matches!(encoded.data, EncodedComponent::Binary(_));
        assert!(binary, "{name}: {encoded:?}");
    }
}

/// Criterion 7: an impulse in 2D is not in a scene, as in 3D: its name is a warning, and the
/// rest of the entity is spawned.
#[test]
fn req_phys_007_an_impulse_in_2d_is_not_a_component_of_a_scene() {
    let mut scene = yard();
    let components = &mut scene.entities[0].components;
    components.insert("ExternalImpulse2d".to_owned(), json!({}).into());
    let mut world = World::new();
    world.insert_resource(registry());

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &scene).expect("spawned");

    let found: Vec<_> = warnings
        .iter()
        .map(|w| (w.component.as_str(), &w.problem))
        .collect();
    assert_eq!(
        found,
        [("ExternalImpulse2d", &SpawnProblem::UnknownComponent)]
    );
}

/// Criterion 9: in a game with the physics in 2D, the body of the scene starts where its
/// transform is, turned by its angle about z, and moves with its velocity; z and the scale
/// stay those of the file.
#[test]
fn req_phys_007_a_2d_body_of_a_game_starts_and_moves_as_its_scene_says() {
    let mut scene = yard();
    let components = &mut scene.entities[0].components;
    for name in ["Damping2d", "ExternalForce2d"] {
        components.remove(name);
    }
    let game = Game::new().register_physics_2d();
    let game = game.scene_document(scene.clone());
    let mut app = game.plugin(vibe_physics_2d::PhysicsPlugin).into_app();

    let step = app.world().resource::<FixedTime>().step();
    let steps = 60;
    for _ in 0..steps {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }

    let ids = app.world().resource::<EntityIdMap>().clone();
    let body = ids.get_entity(scene.entities[0].id).expect("spawned");
    let transform = app.world().get::<Transform>(body).expect("a transform");
    let time = step.as_secs_f32() * steps as f32;
    let expected = Vec3::new(3.0 + 2.0 * time, 2.0, -1.5);
    assert!(
        (transform.position - expected).length() < 0.1,
        "{transform:?}"
    );
    assert_eq!(transform.position.z, -1.5);
    let angle = Quat::from_rotation_z(30f32.to_radians());
    assert!(
        transform.rotation.angle_between(angle) < 1e-3,
        "{transform:?}"
    );
    assert_eq!(transform.scale, Vec3::new(2.0, 2.0, 1.0));
}

#[test]
fn req_phys_007_a_2d_collider_adds_its_rectangle_to_the_box_of_its_entity() {
    let local = |collider: Collider| match extent_of_collider(&collider) {
        Some(Extent::Local(AxisBox { min, max })) => (min, max),
        other => panic!("a box in the space of the entity, not {other:?}"),
    };
    let flat = |x: f32, y: f32| (Vec3::new(-x, -y, 0.0), Vec3::new(x, y, 0.0));
    assert_eq!(local(Collider::cuboid(2.0, 0.5)), flat(2.0, 0.5));
    assert_eq!(local(Collider::circle(0.25)), flat(0.25, 0.25));
    assert_eq!(local(Collider::capsule(1.0, 0.5)), flat(0.5, 1.5));
    let line = Collider::new(ColliderShape::Segments {
        segments: vec![[Vec2::new(0.0, -14.0), Vec2::new(4.0, -14.0)]],
    });
    let ends = (Vec3::new(0.0, -14.0, 0.0), Vec3::new(4.0, -14.0, 0.0));
    assert_eq!(local(line), ends);
    let empty = ColliderShape::ConvexPolygon { points: Vec::new() };
    assert!(extent_of_collider(&Collider::new(empty)).is_none());
}

/// Criterion 11: the registry of every game has none of the names, also when the feature is
/// on, so that a 3D game describes the same types in every build.
#[test]
fn req_phys_007_the_registry_of_the_engine_has_no_2d_names() {
    let engine = component_registry();
    let with_2d = registry();
    for name in all_names() {
        assert!(!engine.is_registered(name), "{name}");
        assert!(with_2d.is_registered(name), "{name}");
        assert!(with_2d.component_types().get(name).is_some(), "{name}");
    }
}
