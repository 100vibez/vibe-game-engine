//! A collider that a scene stored in its binary form reads back as the same shape
//! (REQ-SCENE-027, REQ-PHYS-025). The binary form names a shape by the place of its variant
//! in `ColliderShape`, so a variant that is put between the others turns every shape after
//! it into another one, in every scene and pack stored before (issue #1709).

use serde_json::Value;
use vibe_engine::component_registry;
use vibe_engine::ecs::World;
use vibe_engine::physics::Collider;
use vibe_engine::scene::EncodedComponent;

/// Colliders as the engine stored them before `ColliderShape::TriMeshAsGiven` came: what
/// they are, their bytes, and the text of the same collider. The bytes were written by the
/// engine as it was before issue #1709; they are not to be made again from the engine of
/// today, because they stand for the scenes and packs that games have on their disks.
const STORED: [(&str, &[u8], &str); 6] = [
    (
        "a box",
        &[
            0, 0, 0, 0, 63, 0, 0, 128, 63, 0, 0, 0, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0,
            63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"Box":{"half_extents":[0.5,1.0,2.0]}}}"#,
    ),
    (
        "triangles made in code",
        &[
            6, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 1, 0, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0,
            63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"TriMesh":{"indices":[[0,2,1]],"vertices":[[0.0,0.0,0.0],[1.0,0.0,0.0],[0.0,0.0,1.0]]}}}"#,
    ),
    (
        "the triangles of the model that the entity draws",
        &[
            7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 63, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"ModelTriMesh":{"mesh":null,"model":null}}}"#,
    ),
    (
        "the hull of the model that the entity draws",
        &[
            8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 63, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"ModelConvexHull":{"mesh":null,"model":null}}}"#,
    ),
    (
        "the triangles of a model file",
        &[
            7, 1, 15, 109, 111, 100, 101, 108, 115, 47, 114, 111, 99, 107, 46, 103, 108, 98, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0,
            0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"ModelTriMesh":{"mesh":null,"model":"models/rock.glb"}}}"#,
    ),
    (
        "the hull of a model file",
        &[
            8, 1, 16, 109, 111, 100, 101, 108, 115, 47, 99, 114, 97, 116, 101, 46, 103, 108, 98, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63,
            0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 63,
        ],
        r#"{"density":1.0,"friction":0.5,"impact_events":false,"impact_threshold":0.5,"local_position":[0.0,0.0,0.0],"local_rotation_degrees":[0.0,0.0,0.0],"restitution":0.0,"sensor":false,"shape":{"ModelConvexHull":{"mesh":null,"model":"models/crate.glb"}}}"#,
    ),
];

#[test]
fn req_scene_027_a_collider_stored_before_a_new_shape_reads_back_the_same() {
    let registry = component_registry();
    for (what, bytes, text) in STORED {
        let mut world = World::new();
        let entity = world.spawn_empty();
        let stored = EncodedComponent::Binary(bytes.to_vec());
        let unknown = registry.spawn_encoded("Collider", &mut world, entity, &stored);
        assert_eq!(unknown, Ok(Vec::new()), "{what}");
        let collider = world
            .get::<Collider>(entity)
            .expect("the collider is there");
        let read = serde_json::to_value(collider).expect("written");
        let wanted: Value = serde_json::from_str(text).expect("the text of the fixture");
        assert_eq!(read, wanted, "{what}");
    }
}

#[test]
fn req_scene_027_a_collider_of_today_is_stored_as_before() {
    // The other way round: what the engine writes today for these colliders is what it
    // wrote then, so a pack built today is read by a game built before.
    let registry = component_registry();
    for (what, bytes, text) in STORED {
        let value: Value = serde_json::from_str(text).expect("the text of the fixture");
        let encoded = registry.encode("Collider", &value).expect("encoded");
        assert_eq!(
            encoded.data,
            EncodedComponent::Binary(bytes.to_vec()),
            "{what}"
        );
    }
}
