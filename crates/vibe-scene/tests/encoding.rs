//! The binary encoding of a registered component type (REQ-SCENE-027).
//!
//! The test of a field that names an entity (criterion 6) is next to the code, in
//! `src/registry/encoding.rs`, because it needs the entities of a scene that is spawned.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vibe_core::ecs::*;
use vibe_renderer::{Camera, DirectionalLight, Material, Mesh, PointLight, Skybox, SpotLight};
use vibe_scene::{
    read_setting, ComponentData, ComponentRegistry, Encoded, EncodedComponent, EntityData,
    SpawnProblem,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Mood {
    #[default]
    Calm,
    Angry {
        since: f32,
    },
    Following(String),
}

/// A type of a game with the kinds of fields that an encoding by position has to carry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Creature {
    name: String,
    health: u32,
    speed: f32,
    mood: Mood,
    path: Vec<[f32; 3]>,
    target: Option<String>,
}
vibe_core::component!(Creature);

/// A type whose text leaves a field out. An encoding by position reads it wrong.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Label {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    size: u32,
}
vibe_core::component!(Label);

/// A type that only a function of its own reads.
#[derive(Debug, PartialEq)]
struct Marker(String);
vibe_core::component!(Marker);

#[derive(Debug, PartialEq, Deserialize)]
struct Ambient {
    intensity: f32,
}

fn creature() -> Value {
    json!({
        "name": "Wolf",
        "health": 70,
        "speed": 4.25,
        "mood": { "Angry": { "since": 1.5 } },
        "path": [[0.0, 0.0, 0.0], [1.0, 0.5, -2.0]],
        "target": "Hero",
    })
}

/// What the type writes for the component that the data of a text scene gives.
fn from_text<T: Component + Serialize>(
    registry: &ComponentRegistry,
    name: &str,
    data: &Value,
) -> Value {
    let mut world = World::new();
    let entity = world.spawn_empty();
    registry
        .spawn(name, &mut world, entity, data)
        .expect("the text is read");
    serde_json::to_value(world.get::<T>(entity).expect("the component is there")).expect("written")
}

/// What the type writes for the component that the encoded data gives, in a new world.
fn from_encoded<T: Component + Serialize>(
    registry: &ComponentRegistry,
    name: &str,
    data: &EncodedComponent,
) -> Value {
    let mut world = World::new();
    let entity = world.spawn_empty();
    let unknown = registry.spawn_encoded(name, &mut world, entity, data);
    assert_eq!(unknown, Ok(Vec::new()), "{name}");
    serde_json::to_value(world.get::<T>(entity).expect("the component is there")).expect("written")
}

/// Encodes the data, puts it on an entity, and compares the text of that component with
/// the text of the component that the spawner makes from the same data.
fn through<T: Component + Serialize>(
    registry: &ComponentRegistry,
    name: &str,
    data: &Value,
) -> Encoded {
    let encoded = registry.encode(name, data).expect("the data is encoded");
    let before = from_text::<T>(registry, name, data);
    assert_eq!(
        from_encoded::<T>(registry, name, &encoded.data),
        before,
        "{name}"
    );
    encoded
}

/// [`through`], for a component of the registry of built-in types.
fn built_in<T: Component + Serialize>(name: &str, component: &T) -> Encoded {
    let registry = ComponentRegistry::with_builtins();
    through::<T>(&registry, name, &written(component))
}

fn is_binary(encoded: &Encoded) -> bool {
    matches!(encoded.data, EncodedComponent::Binary(_)) && encoded.kept_as_text.is_none()
}

fn text_of(encoded: &Encoded) -> Value {
    let EncodedComponent::Text(text) = &encoded.data else {
        panic!("{encoded:?}");
    };
    serde_json::from_str(text).expect("the text is JSON")
}

fn written<T: Serialize>(component: &T) -> Value {
    serde_json::to_value(component).expect("the component is written")
}

/// Criteria 1 and 2: a type of a game that is registered once is encoded and read back, and
/// is written as the same text as before.
#[test]
fn req_scene_027_one_registration_gives_the_encoding() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Creature>("Creature");

    let encoded = through::<Creature>(&registry, "Creature", &creature());

    assert!(is_binary(&encoded), "{encoded:?}");
    assert!(encoded.unknown_fields.is_empty());
    let calm = json!({ "name": "", "health": 0, "speed": 0.0, "mood": "Calm", "path": [], "target": null });
    assert!(is_binary(&through::<Creature>(
        &registry, "Creature", &calm
    )));
}

/// Criterion 2: the bytes have no names of fields, so they are smaller than the text.
#[test]
fn req_scene_027_the_bytes_carry_no_names() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Creature>("Creature");

    let encoded = registry.encode("Creature", &creature()).expect("encoded");

    let EncodedComponent::Binary(bytes) = &encoded.data else {
        panic!("{encoded:?}");
    };
    assert!(
        bytes.len() < creature().to_string().len() / 2,
        "{} bytes",
        bytes.len()
    );
    assert!(!bytes.windows(6).any(|part| part == b"health"));
}

/// Criteria 1 and 2: every built-in component goes through the encoding and gives the same
/// component as the text. Whether `Material` is binary depends on its values, so it is not
/// asked here.
#[test]
fn req_scene_027_every_built_in_component_goes_through_the_encoding() {
    let camera = Camera::perspective(50.0, 0.2, 400.0);
    let textured = Material {
        base_color_texture: Some("textures/stone.png".to_owned()),
        ..Default::default()
    };

    assert!(is_binary(&built_in("Camera", &camera)));
    assert!(is_binary(&built_in(
        "DirectionalLight",
        &DirectionalLight::default()
    )));
    assert!(is_binary(&built_in("PointLight", &PointLight::default())));
    assert!(is_binary(&built_in("SpotLight", &SpotLight::default())));
    assert!(is_binary(&built_in("Mesh", &Mesh::default())));
    assert!(is_binary(&built_in("Mesh", &Mesh::asset("models/a.glb"))));
    assert!(is_binary(&built_in("Skybox", &Skybox::default())));
    assert!(is_binary(&built_in(
        "Skybox",
        &Skybox::from_picture("skies/day.hdr")
    )));
    built_in("Material", &Material::default());
    built_in("Material", &textured);
}

/// A material with every value that may be missing: a pack keeps it as bytes, not as text.
fn full_material() -> Material {
    let picture = || Some("textures/stone.png".to_owned());
    Material {
        base_color_texture: picture(),
        metallic_roughness_texture: picture(),
        normal_texture: picture(),
        emissive_texture: picture(),
        ao_texture: picture(),
        alpha_cutoff: Some(0.5),
        look: Some("stone".to_owned()),
        ..Default::default()
    }
}

/// REQ-RND-085, criterion 1: a material without the option repeats its textures. The choice comes
/// back from the text and from the bytes of a pack, for a material with few values and with all.
#[test]
fn req_rnd_085_the_choice_to_hide_repeats_is_kept_in_text_and_in_bytes() {
    let registry = ComponentRegistry::with_builtins();
    let old = from_text::<Material>(&registry, "Material", &json!({}));
    assert_eq!(old["hide_repeats"], json!(false));

    for material in [Material::default(), full_material()] {
        for hide_repeats in [false, true] {
            let material = written(&Material {
                hide_repeats,
                ..material.clone()
            });
            let encoded = through::<Material>(&registry, "Material", &material);
            let read = from_encoded::<Material>(&registry, "Material", &encoded.data);
            assert_eq!(read["hide_repeats"], json!(hide_repeats));
            assert_eq!(read, material);
        }
    }
}

/// REQ-RND-175, criterion 6: a material without the choice has its reflections of the screen, and
/// the choice comes back from the text and from the bytes of a pack.
#[test]
fn req_rnd_175_the_choice_is_kept_in_text_and_in_bytes() {
    let registry = ComponentRegistry::with_builtins();
    let old = from_text::<Material>(&registry, "Material", &json!({}));
    assert_eq!(old["skip_screen_reflections"], json!(false));
    for skip_screen_reflections in [false, true] {
        for (material, is_bytes) in [(Material::default(), false), (full_material(), true)] {
            let material = written(&Material {
                skip_screen_reflections,
                ..material
            });
            let encoded = through::<Material>(&registry, "Material", &material);
            assert_eq!(is_binary(&encoded), is_bytes, "{encoded:?}");
            let read = from_encoded::<Material>(&registry, "Material", &encoded.data);
            let expected = json!(skip_screen_reflections);
            assert_eq!(read["skip_screen_reflections"], expected);
            assert_eq!(read, material);
        }
    }
}

/// REQ-RND-157, criterion 1: what a mesh does about shadows comes back from the text and from
/// the bytes of a pack, and a mesh that says nothing has nothing about it in the text.
#[test]
fn req_rnd_157_the_shadow_of_a_mesh_is_kept_in_text_and_in_bytes() {
    let registry = ComponentRegistry::with_builtins();
    let meshes = [
        (Mesh::cube(), None),
        (Mesh::cube().without_shadow(), Some("none")),
        (Mesh::asset("kits/tree.glb").shadow_only(), Some("only")),
    ];
    for (mesh, shadow) in meshes {
        let text = written(&mesh);
        assert_eq!(text.get("shadow"), shadow.map(Value::from).as_ref());
        let encoded = through::<Mesh>(&registry, "Mesh", &text);
        assert!(is_binary(&encoded), "{text}");
        assert_eq!(from_encoded::<Mesh>(&registry, "Mesh", &encoded.data), text);
    }
}

/// Criterion 3: a type that takes missing fields from its default is encoded with those
/// fields filled in.
#[test]
fn req_scene_027_missing_fields_are_encoded_with_their_defaults() {
    let mut registry = ComponentRegistry::new();
    registry.register_with_defaults::<Creature>("Creature");
    let data = json!({ "name": "Wolf", "health": 70 });

    let encoded = through::<Creature>(&registry, "Creature", &data);

    assert!(is_binary(&encoded), "{encoded:?}");
    let wolf = Creature {
        name: "Wolf".to_owned(),
        health: 70,
        ..Default::default()
    };
    assert_eq!(
        from_encoded::<Creature>(&registry, "Creature", &encoded.data),
        written(&wolf)
    );

    // Without the defaults, the type asks for every field.
    registry.register::<Creature>("Creature");
    let failed = registry.encode("Creature", &data);
    assert!(
        matches!(failed, Err(SpawnProblem::InvalidData(_))),
        "{failed:?}"
    );
}

/// Criterion 4: the data of a type that is registered with a function of its own is carried
/// as its text, and that function reads it at load.
#[test]
fn req_scene_027_a_type_with_its_own_function_is_carried_as_text() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let mut registry = ComponentRegistry::new();
    registry.register_spawner::<Marker, _>("Marker", move |world, entity, data| {
        counted.fetch_add(1, Ordering::Relaxed);
        let label = data
            .get("label")
            .and_then(Value::as_str)
            .ok_or("no label")?;
        world.insert(entity, Marker(label.to_owned()));
        Ok(())
    });
    let data = json!({ "label": "start", "more": [1, 2] });

    let encoded = registry
        .encode("Marker", &data)
        .expect("the data is carried");

    assert_eq!(text_of(&encoded), data);
    assert_eq!(encoded.kept_as_text, None);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let mut world = World::new();
    let entity = world.spawn_empty();
    let spawned = registry.spawn_encoded("Marker", &mut world, entity, &encoded.data);
    assert_eq!(spawned, Ok(Vec::new()));
    assert_eq!(
        world.get::<Marker>(entity),
        Some(&Marker("start".to_owned()))
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    // Bytes for such a type are refused: nothing can read them.
    let bytes = EncodedComponent::Binary(vec![1, 2, 3]);
    let refused = registry.spawn_encoded("Marker", &mut world, entity, &bytes);
    assert!(
        matches!(refused, Err(SpawnProblem::InvalidData(_))),
        "{refused:?}"
    );
}

/// Criterion 5: a setting of the scene is carried as its text, and `read_setting` reads it
/// as before.
#[test]
fn req_scene_027_a_setting_is_carried_as_text() {
    let mut registry = ComponentRegistry::new();
    registry.register_setting("Ambient");
    let data = json!({ "intensity": 0.5 });

    let encoded = registry
        .encode("Ambient", &data)
        .expect("the setting is carried");

    assert_eq!(encoded.kept_as_text, None);
    let carried = ComponentData::from(text_of(&encoded));
    let entity = EntityData::new("Settings").with_component("Ambient", carried);
    let mut warnings = Vec::new();
    let ambient: Option<Ambient> = read_setting(&entity, "Ambient", &mut warnings);
    assert_eq!(ambient, Some(Ambient { intensity: 0.5 }));
    assert!(warnings.is_empty());
}

/// The check of the decision of issue #446: a component whose bytes do not give it back is
/// carried as text, with the reason, and is read from that text at load.
#[test]
fn req_scene_027_a_component_that_its_bytes_do_not_give_back_is_carried_as_text() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Label>("Label");
    let plain = json!({ "size": 12 });

    let encoded = through::<Label>(&registry, "Label", &plain);

    assert_eq!(text_of(&encoded), plain);
    assert!(encoded.kept_as_text.is_some(), "{encoded:?}");
    // With the field written, nothing is left out, and the bytes are right.
    let full = json!({ "text": "Exit", "size": 12 });
    assert!(is_binary(&through::<Label>(&registry, "Label", &full)));
}

/// The fields of the data that the type does not have are reported when the component is
/// encoded, because the bytes do not have them.
#[test]
fn req_scene_027_unknown_fields_are_reported_at_the_encoding() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Label>("Label");
    let data = json!({ "text": "Exit", "size": 12, "colour": "red", "bold": true });

    let encoded = through::<Label>(&registry, "Label", &data);

    assert!(is_binary(&encoded));
    let mut unknown = encoded.unknown_fields.clone();
    unknown.sort();
    assert_eq!(unknown, ["bold", "colour"]);
}

/// A name that is not registered and data that the type cannot read are the problems that
/// the spawner reports for a text scene.
#[test]
fn req_scene_027_a_component_that_cannot_be_read_is_not_encoded() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Label>("Label");

    let unknown = registry.encode("Missing", &json!({}));
    let invalid = registry.encode("Label", &json!({ "size": "large" }));

    assert_eq!(unknown, Err(SpawnProblem::UnknownComponent));
    assert!(
        matches!(invalid, Err(SpawnProblem::InvalidData(_))),
        "{invalid:?}"
    );
}

/// Bytes that are not those of the type are a problem at load, and nothing is put on the
/// entity.
#[test]
fn req_scene_027_damaged_bytes_are_refused() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Creature>("Creature");
    let encoded = registry.encode("Creature", &creature()).expect("encoded");
    let EncodedComponent::Binary(bytes) = encoded.data else {
        panic!("not binary");
    };
    let mut longer = bytes.clone();
    longer.push(0);
    let mut world = World::new();
    let entity = world.spawn_empty();

    for damaged in [bytes[..bytes.len() - 3].to_vec(), longer, Vec::new()] {
        let data = EncodedComponent::Binary(damaged);
        let refused = registry.spawn_encoded("Creature", &mut world, entity, &data);
        assert!(
            matches!(refused, Err(SpawnProblem::InvalidData(_))),
            "{refused:?}"
        );
    }
    let text = EncodedComponent::Text("{ not json".to_owned());
    let refused = registry.spawn_encoded("Creature", &mut world, entity, &text);
    assert!(
        matches!(refused, Err(SpawnProblem::InvalidData(_))),
        "{refused:?}"
    );
    let unknown = registry.spawn_encoded(
        "Missing",
        &mut world,
        entity,
        &EncodedComponent::Binary(bytes),
    );
    assert_eq!(unknown, Err(SpawnProblem::UnknownComponent));
    assert!(world.get::<Creature>(entity).is_none());
}

/// The encoded data of a component is itself carried by the encoding, in both forms.
#[test]
fn req_scene_027_encoded_data_is_carried_by_the_encoding() {
    for data in [
        EncodedComponent::Binary(vec![0, 255, 7]),
        EncodedComponent::Text("{\"a\":1}".to_owned()),
    ] {
        let bytes = postcard::to_allocvec(&data).expect("written");
        let back: EncodedComponent = postcard::from_bytes(&bytes).expect("read");
        assert_eq!(back, data);
    }
}
