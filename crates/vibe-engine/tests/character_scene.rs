//! A character controller is read from a scene file (REQ-PHYS-024).

use serde_json::json;
use vibe_engine::core::{Clock, FixedTime, Transform, World};
use vibe_engine::physics::{CharacterController, CharacterState};
use vibe_engine::scene::{EncodedComponent, EntityIdMap, SceneDocument, SceneSpawner};
use vibe_engine::{component_registry, Game};

/// A floor, and a character 2 m over it that only names a step height.
const CHARACTER: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Character",
    "entities": [
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "Floor",
            "transform": { "position": [0.0, -0.5, 0.0] },
            "components": {
                "RigidBody": "Static",
                "Collider": { "shape": { "Box": { "half_extents": [20.0, 0.5, 20.0] } } }
            }
        },
        {
            "id": "00000000-0000-0000-0000-000000000003",
            "name": "Player",
            "transform": { "position": [0.0, 2.92, 0.0] },
            "components": {
                "RigidBody": "KinematicPositionBased",
                "Collider": { "shape": { "Capsule": { "half_height": 0.6, "radius": 0.3 } } },
                "CharacterController": { "max_step_height": 0.4 }
            }
        }
    ]
}"#;

fn the_controller_of_the_file() -> CharacterController {
    CharacterController {
        max_step_height: 0.4,
        ..CharacterController::default()
    }
}

#[test]
fn req_phys_024_a_character_controller_of_a_scene_file_is_spawned() {
    let scene = SceneDocument::from_json(CHARACTER).expect("the scene is read");
    let mut world = World::new();
    world.insert_resource(component_registry());

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    assert_eq!(warnings, []);
    let ids = world.resource::<EntityIdMap>().clone();
    let player = ids.get_entity(scene.entities[1].id).expect("spawned");
    // What the file says, and the defaults of the physics crate for the rest.
    assert_eq!(
        world.get::<CharacterController>(player),
        Some(&the_controller_of_the_file())
    );
}

#[test]
fn req_phys_024_a_character_controller_goes_through_the_binary_encoding() {
    let registry = component_registry();
    let data = json!({ "max_step_height": 0.4 });
    let mut world = World::new();
    let (from_text, from_bytes) = (world.spawn_empty(), world.spawn_empty());

    let name = "CharacterController";
    assert_eq!(registry.spawn(name, &mut world, from_text, &data), Ok(()));
    let encoded = registry.encode(name, &data).expect("the data is encoded");
    assert!(
        matches!(encoded.data, EncodedComponent::Binary(_)),
        "{encoded:?}"
    );
    let spawned = registry.spawn_encoded(name, &mut world, from_bytes, &encoded.data);
    assert_eq!(spawned, Ok(Vec::new()));

    let controller = |entity| world.get::<CharacterController>(entity).cloned();
    assert_eq!(controller(from_bytes), Some(the_controller_of_the_file()));
    assert_eq!(controller(from_bytes), controller(from_text));
}

#[test]
fn req_phys_024_a_character_of_the_scene_of_a_game_falls_onto_its_floor() {
    let scene = SceneDocument::from_json(CHARACTER).expect("the scene is read");
    let mut app = Game::new().scene_document(scene.clone()).into_app();

    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..90 {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }

    let ids = app.world().resource::<EntityIdMap>().clone();
    let player = ids.get_entity(scene.entities[1].id).expect("spawned");
    let state = app.world().get::<CharacterState>(player).copied();
    assert!(state.is_some_and(|state| state.grounded), "{state:?}");
    let height = app.world().get::<Transform>(player).map(|t| t.position.y);
    let standing = 0.6 + 0.3 + 0.02;
    assert!(
        height.is_some_and(|y| (y - standing).abs() < 0.01),
        "{height:?}"
    );
}
