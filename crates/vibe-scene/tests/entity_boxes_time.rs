//! How long the boxes of the entities of a large scene take (REQ-SCENE-033), and its units
//! and cells (REQ-SCENE-034). A measurement, not a check.

use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{
    ComponentData, ComponentRegistry, EntityBoxes, EntityData, GridSettings, ModelBoxes,
    SceneDocument, SceneSources, WorldParts,
};

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn entity(number: u128, name: &str, transform: Transform) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = transform;
    entity
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

/// A scene of 100 000 entities: a thousand streets, each with 99 houses under it.
fn large_scene(mesh: Option<&Value>) -> SceneDocument {
    let mut entities = Vec::with_capacity(100_000);
    for street in 0..1_000_u128 {
        let place = at(street as f32 * 10.0, 0.0, 0.0);
        entities.push(entity(1_000_000 + street, "Street", place));
        for house in 0..99_u128 {
            let number = street * 100 + house + 1;
            let place = at(0.0, 0.0, house as f32 * 10.0);
            let house = entity(number, "House", place).with_parent(id(1_000_000 + street));
            entities.push(match mesh {
                Some(mesh) => house.with_component("Mesh", ComponentData::from(mesh.clone())),
                None => house,
            });
        }
    }
    let mut scene = SceneDocument::new("Large");
    scene.entities = entities;
    scene
}

/// How long the boxes of a large scene take: for entities with nothing, with cubes and with
/// balls. It sets no limit.
/// Run it with
/// `cargo test --release -p vibe-scene --test entity_boxes_time -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn req_scene_033_time_of_the_boxes_of_a_large_scene() {
    let cube = json!({ "source": { "Primitive": "Cube" } });
    let ball = json!({ "source": { "Primitive": { "Sphere": { "subdivisions": 16 } } } });
    for (kind, mesh) in [
        ("nothing", None),
        ("cubes", Some(cube)),
        ("balls", Some(ball)),
    ] {
        let large = large_scene(mesh.as_ref());

        let registry = ComponentRegistry::with_builtins();
        let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
        let start = std::time::Instant::now();
        let boxes = EntityBoxes::of(&large, &SceneSources::files(), &registry, &models);
        let took = start.elapsed().as_millis();
        let boxes = boxes.expect("the boxes");

        let sources = SceneSources::files();
        let start = std::time::Instant::now();
        let parts = WorldParts::of(
            &large,
            &sources,
            &registry,
            &models,
            GridSettings::default(),
        );
        let with_parts = start.elapsed().as_millis();
        let parts = parts.expect("the parts");

        assert_eq!(boxes.len(), 100_000);
        // A street is 980 long, so it fits a cell of the highest level, of 1024.
        assert_eq!((parts.units.len(), parts.always_loaded.len()), (1_000, 0));
        println!(
            "100000 entities with {kind}: the boxes {took} ms, the boxes and the parts \
             {with_parts} ms"
        );
    }
}
