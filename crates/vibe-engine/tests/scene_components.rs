//! Tests of the components that a scene of a game can have: the physics components
//! (REQ-SCENE-003) and a type that the game registers (REQ-SCENE-006).

use serde::{Deserialize, Serialize};
use serde_json::json;
use vibe_engine::core::{Transform, World};
use vibe_engine::physics::{Collider, ColliderShape, RigidBodyType};
use vibe_engine::scene::{
    ColliderShape as SceneColliderShape, ComponentData, EncodedComponent, EntityIdMap,
    RigidBodyType as SceneRigidBodyType, SceneBuilderExt, SceneDocument, SceneSpawner,
    SpawnProblem,
};
use vibe_engine::{component_registry, Game};

/// A world that spawns scenes with the registry of the engine.
fn world() -> World {
    let mut world = World::new();
    world.insert_resource(component_registry());
    world
}

fn through_json(scene: &SceneDocument) -> SceneDocument {
    let text = scene.to_json().expect("the scene is written");
    SceneDocument::from_json(&text).expect("the scene is read")
}

// --- REQ-SCENE-003 ---

/// A dynamic body with a box collider and a static body with a sphere collider.
const TWO_BODIES: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Physics",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Crate",
            "components": {
                "RigidBody": "Dynamic",
                "Collider": {
                    "shape": { "Box": { "half_extents": [0.5, 1.0, 1.5] } },
                    "friction": 0.9
                }
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000003",
            "name": "Floor",
            "components": {
                "RigidBody": "Static",
                "Collider": { "shape": { "Sphere": { "radius": 2.0 } }, "sensor": true }
            }
        }
    ]
}"#;

#[test]
fn req_scene_003_a_body_and_a_collider_of_a_scene_file_are_spawned() {
    let scene = SceneDocument::from_json(TWO_BODIES).expect("the scene is read");
    let mut world = world();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    let entity = |index: usize| ids.get_entity(scene.entities[index].id).expect("spawned");
    assert_eq!(
        world.get::<RigidBodyType>(entity(0)),
        Some(&RigidBodyType::Dynamic)
    );
    assert_eq!(
        world.get::<RigidBodyType>(entity(1)),
        Some(&RigidBodyType::Static)
    );
    let collider = world.get::<Collider>(entity(0)).expect("a collider");
    let ColliderShape::Box { half_extents } = collider.shape else {
        panic!("expected a box, got {:?}", collider.shape);
    };
    assert_eq!(half_extents.to_array(), [0.5, 1.0, 1.5]);
    // What the file says, and the defaults of the physics crate for the rest.
    let default = Collider::default();
    assert_eq!(collider.friction, 0.9);
    assert_eq!(
        (collider.sensor, collider.restitution, collider.density),
        (default.sensor, default.restitution, default.density)
    );
    let floor = world.get::<Collider>(entity(1)).expect("a collider");
    assert!(floor.sensor);
    assert!(matches!(floor.shape, ColliderShape::Sphere { radius } if radius == 2.0));
}

/// REQ-PHYS-032, criterion 9: the impacts of a collider are read from a scene, and the
/// editor is told the unit of the threshold.
#[test]
fn req_phys_032_a_scene_file_has_the_impacts_of_a_collider() {
    let mut scene = SceneDocument::from_json(TWO_BODIES).expect("the scene is read");
    let impacts = json!({ "shape": { "Sphere": { "radius": 1.0 } }, "impact_events": true, "impact_threshold": 2.0 });
    scene.entities[0]
        .components
        .insert("Collider".to_owned(), impacts.into());
    let mut world = world();
    SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();
    let entity = |index: usize| ids.get_entity(scene.entities[index].id).expect("spawned");
    let collider = world.get::<Collider>(entity(0)).expect("a collider");
    assert!(collider.impact_events);
    assert_eq!(collider.impact_threshold, 2.0);
    let left_out = world.get::<Collider>(entity(1)).expect("a collider");
    assert!(!left_out.impact_events);
    assert_eq!(left_out.impact_threshold, 0.5);

    let types = component_registry().component_types();
    let collider = types.get("Collider").expect("described");
    assert_eq!(collider.unit_of("impact_threshold"), Some("N·s"));
}

#[test]
fn req_scene_003_every_body_type_of_the_builder_spawns_as_that_type() {
    let cases = [
        (SceneRigidBodyType::Dynamic, RigidBodyType::Dynamic),
        (SceneRigidBodyType::Static, RigidBodyType::Static),
        (
            SceneRigidBodyType::KinematicPositionBased,
            RigidBodyType::KinematicPositionBased,
        ),
        (
            SceneRigidBodyType::KinematicVelocityBased,
            RigidBodyType::KinematicVelocityBased,
        ),
    ];
    let mut scene = SceneDocument::new("Bodies");
    let built: Vec<_> = cases
        .iter()
        .map(|(body, _)| scene.spawn("Body").rigid_body(*body).build())
        .collect();
    let mut world = world();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &through_json(&scene)).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    for (id, (_, expected)) in built.iter().zip(cases) {
        let entity = ids.get_entity(*id).expect("spawned");
        assert_eq!(world.get::<RigidBodyType>(entity), Some(&expected));
    }
}

#[test]
fn req_scene_003_every_collider_of_the_builder_spawns_without_loss() {
    let mut scene = SceneDocument::new("Colliders");
    let cube = scene.spawn("Box").collider_box(0.5, 1.0, 1.5).build();
    let sphere = scene.spawn("Sphere").collider_sphere(0.25).build();
    let capsule = scene.spawn("Capsule").collider_capsule(0.4, 0.9).build();
    let cylinder = scene.spawn("Cylinder").collider_cylinder(0.3, 0.7).build();
    let mut world = world();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &through_json(&scene)).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    let shape = |id| {
        let entity = ids.get_entity(id).expect("spawned");
        world
            .get::<Collider>(entity)
            .expect("a collider")
            .shape
            .clone()
    };
    assert!(matches!(
        shape(cube),
        ColliderShape::Box { half_extents } if half_extents.to_array() == [0.5, 1.0, 1.5]
    ));
    assert!(matches!(shape(sphere), ColliderShape::Sphere { radius } if radius == 0.25));
    assert!(matches!(
        shape(capsule),
        ColliderShape::Capsule { half_height, radius } if half_height == 0.9 && radius == 0.4
    ));
    assert!(matches!(
        shape(cylinder),
        ColliderShape::Cylinder { half_height, radius } if half_height == 0.7 && radius == 0.3
    ));
}

#[test]
fn req_scene_003_the_shape_of_the_builder_is_the_shape_of_the_physics_crate() {
    let shapes = [
        (
            SceneColliderShape::Box {
                half_x: 1.0,
                half_y: 2.0,
                half_z: 3.0,
            },
            ColliderShape::cuboid(1.0, 2.0, 3.0),
        ),
        (
            SceneColliderShape::Sphere { radius: 0.5 },
            ColliderShape::sphere(0.5),
        ),
        (
            SceneColliderShape::Capsule {
                radius: 0.5,
                half_height: 1.0,
            },
            ColliderShape::capsule(1.0, 0.5),
        ),
        (
            SceneColliderShape::Cylinder {
                radius: 0.5,
                half_height: 1.0,
            },
            ColliderShape::cylinder(1.0, 0.5),
        ),
    ];

    for (scene_shape, physics_shape) in shapes {
        let written = serde_json::to_value(&scene_shape).expect("the shape is written");
        let expected = serde_json::to_value(&physics_shape).expect("the shape is written");
        assert_eq!(written, expected);
    }
}

#[test]
fn req_scene_003_a_name_that_the_spawner_does_not_know_is_a_warning() {
    let mut scene = SceneDocument::new("Test");
    let id = scene
        .spawn("Door")
        .rigid_body(SceneRigidBodyType::Static)
        .build();
    scene
        .get_entity_mut(id)
        .expect("the entity was built")
        .components
        .insert(
            "Hinge".to_string(),
            ComponentData::from(json!({ "angle": 90 })),
        );
    let mut world = world();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    assert_eq!(warnings.len(), 1);
    assert_eq!(
        (warnings[0].entity.as_str(), warnings[0].component.as_str()),
        ("Door", "Hinge")
    );
    assert_eq!(warnings[0].problem, SpawnProblem::UnknownComponent);
}

#[test]
fn req_scene_003_without_the_registry_of_the_engine_the_physics_names_are_unknown() {
    let mut scene = SceneDocument::new("Test");
    scene
        .spawn("Crate")
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_sphere(0.5)
        .build();
    // A world without the registry: the scene crate alone has no physics type.
    let mut world = World::new();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    let mut unknown: Vec<&str> = warnings.iter().map(|w| w.component.as_str()).collect();
    unknown.sort_unstable();
    assert_eq!(unknown, ["Collider", "RigidBody"]);
    assert!(warnings
        .iter()
        .all(|w| w.problem == SpawnProblem::UnknownComponent));
}

#[test]
fn req_scene_003_a_body_of_the_initial_scene_of_a_game_has_the_physics_components() {
    let mut scene = SceneDocument::new("Fall");
    let id = scene
        .spawn("Ball")
        .position(0.0, 10.0, 0.0)
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_sphere(0.5)
        .build();
    let mut app = Game::new().scene_document(through_json(&scene)).into_app();

    app.update();

    let ids = app
        .world()
        .get_resource::<EntityIdMap>()
        .expect("the id map");
    let ball = ids.get_entity(id).expect("spawned");
    assert_eq!(
        app.world().get::<RigidBodyType>(ball),
        Some(&RigidBodyType::Dynamic)
    );
    assert!(app.world().get::<Collider>(ball).is_some());
    assert_eq!(
        app.world().get::<Transform>(ball).map(|t| t.position.y),
        Some(10.0)
    );
}

// --- REQ-SCENE-006 ---

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Health {
    current: u32,
    max: u32,
}
vibe_engine::component!(Health);

const HERO: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Level",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Hero",
            "components": { "Health": { "current": 80, "max": 100 } }
        }
    ]
}"#;

fn health_of_the_hero(game: Game) -> Option<Health> {
    let mut app = game.into_app();
    app.update();
    let mut query = app.world_mut().query::<&Health>();
    query.iter(app.world()).next().map(|health| Health {
        current: health.current,
        max: health.max,
    })
}

#[test]
fn req_scene_006_a_type_that_the_game_registers_is_on_the_entity_of_the_initial_scene() {
    let game = Game::new()
        .register_component::<Health>("Health")
        .scene_embedded(HERO);

    assert_eq!(
        health_of_the_hero(game),
        Some(Health {
            current: 80,
            max: 100
        })
    );
}

#[test]
fn req_scene_006_the_order_of_registering_and_naming_the_scene_does_not_matter() {
    let game = Game::new()
        .scene_embedded(HERO)
        .register_component::<Health>("Health");

    assert!(health_of_the_hero(game).is_some());
}

#[test]
fn req_scene_006_a_type_that_is_not_registered_is_not_on_the_entity() {
    assert_eq!(health_of_the_hero(Game::new().scene_embedded(HERO)), None);
}

// --- REQ-SCENE-027 ---

/// The physics components have a binary encoding from their one registration, and the
/// component from the bytes is the component from the text. The collider leaves fields
/// out, which the encoding fills in.
#[test]
fn req_scene_027_the_physics_components_go_through_the_encoding() {
    let registry = component_registry();
    let body = json!("KinematicPositionBased");
    let collider =
        json!({ "shape": { "Box": { "half_extents": [0.5, 1.0, 1.5] } }, "friction": 0.9 });
    let mut world = World::new();
    let (from_text, from_bytes) = (world.spawn_empty(), world.spawn_empty());

    for (name, data) in [("RigidBody", &body), ("Collider", &collider)] {
        let spawned = registry.spawn(name, &mut world, from_text, data);
        assert_eq!(spawned, Ok(()), "{name}");
        let encoded = registry.encode(name, data).expect("the data is encoded");
        assert!(
            matches!(encoded.data, EncodedComponent::Binary(_)),
            "{name}: {encoded:?}"
        );
        let spawned = registry.spawn_encoded(name, &mut world, from_bytes, &encoded.data);
        assert_eq!(spawned, Ok(Vec::new()), "{name}");
    }

    let body = |entity| world.get::<RigidBodyType>(entity).copied();
    assert_eq!(
        body(from_bytes),
        Some(RigidBodyType::KinematicPositionBased)
    );
    assert_eq!(body(from_bytes), body(from_text));
    let written = |entity| {
        let collider = world
            .get::<Collider>(entity)
            .expect("the collider is there");
        serde_json::to_value(collider).expect("the collider is written")
    };
    assert_eq!(written(from_bytes), written(from_text));
    assert_eq!(written(from_bytes)["friction"], json!(0.9_f32));
}

// --- REQ-PHYS-046, criterion 7 ---

/// A scene does not hold the heights of a grid. The collider of a ground is written without
/// them; what a scene file gives back has none and makes no collider in the world of
/// physics, while the collider that the grid was made into makes one.
#[test]
fn req_phys_046_a_scene_holds_no_heights_and_what_it_holds_makes_no_collider() {
    use vibe_engine::core::{App, Clock, CorePlugin, FixedTime};
    use vibe_engine::math::Vec3;
    use vibe_engine::physics::{HeightGrid, PhysicsPlugin, PhysicsWorld};

    let heights: Vec<f32> = (0..33 * 33).map(|post| (post % 7) as f32 * 0.37).collect();
    let grid = HeightGrid {
        posts: [33, 33],
        spacing: 0.5,
        heights: &heights,
        holes: &[],
    };
    let made = Collider::heights(&grid).expect("a grid that can be a collider");
    // As a scene writes the component: the shape is named, and not one height is there.
    let written = serde_json::to_value(&made).expect("the collider is written");
    assert_eq!(written["shape"], json!({ "Heights": {} }));

    // In a scene file, through its text, and into a world with physics.
    let mut scene = SceneDocument::from_json(TWO_BODIES).expect("the scene is read");
    let floor = scene.entities[1].id;
    let collider = scene.entities[1].components.get_mut("Collider");
    collider.expect("the collider of the floor").0 = written;
    let read = through_json(&scene);
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app.world_mut().insert_resource(component_registry());
    let (_, warnings) =
        SceneSpawner::spawn_reporting(app.world_mut(), &read).expect("the scene spawns");
    assert_eq!(warnings, []);
    let from_scene = app.world().resource::<EntityIdMap>().get_entity(floor);
    let from_scene = from_scene.expect("the floor is spawned");
    let from_code = app.world_mut().spawn((Transform::default(), made));
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();

    let read = app
        .world()
        .get::<Collider>(from_scene)
        .expect("the component");
    let ColliderShape::Heights(shape) = &read.shape else {
        panic!("expected a grid of heights, got {:?}", read.shape);
    };
    assert_eq!(shape.posts(), None, "what a scene holds has no heights");
    let physics = app.world().resource::<PhysicsWorld>();
    assert!(physics.collider_handle(from_scene).is_none());
    assert!(physics.collider_handle(from_code).is_some());
    // The only ground under a ray is the one that was made from the grid.
    let hit = physics.ray_cast(Vec3::new(1.3, 50.0, -2.1), Vec3::NEG_Y, 100.0, true);
    assert_eq!(hit.map(|hit| hit.entity), Some(from_code));
}

#[path = "scene_components/offsets.rs"]
mod offsets;
