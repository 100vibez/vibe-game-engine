//! Tests of `SceneSpawner` with a `ComponentRegistry` (REQ-SCENE-006).

use serde::{Deserialize, Serialize};
use serde_json::json;
use vibe_core::ecs::*;
use vibe_renderer::{
    BodyShade, Camera, DirectionalLight, Material, Mesh, PixelArtView, PointLight, ProbeVolume,
    ReflectionProbe, Skybox, SpotLight, Sprite, TextInWorld, TextOnScreen,
};
use vibe_scene::{
    ComponentData, ComponentRegistry, EntityIdMap, SceneBuilderExt, SceneDocument, SceneSpawner,
    SpawnProblem, SpawnWarning,
};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Health {
    current: u32,
    max: u32,
}
vibe_core::component!(Health);

/// A scene with one entity "Hero" that has the given components.
fn hero(components: &[(&str, serde_json::Value)]) -> SceneDocument {
    let mut scene = SceneDocument::new("Test");
    let id = scene.create_entity("Hero");
    let entity = scene.get_entity_mut(id).expect("the entity was created");
    for (name, data) in components {
        entity
            .components
            .insert((*name).to_string(), ComponentData::from(data.clone()));
    }
    scene
}

fn with_health() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Health>("Health");
    registry
}

fn spawn_with(
    world: &mut World,
    scene: &SceneDocument,
    registry: &ComponentRegistry,
) -> (EntityIdMap, Vec<SpawnWarning>) {
    let (_, warnings) = SceneSpawner::spawn_with(world, scene, registry).expect("the scene spawns");
    (world.resource::<EntityIdMap>().clone(), warnings)
}

fn problems(warnings: &[SpawnWarning]) -> Vec<(&str, &str, &SpawnProblem)> {
    warnings
        .iter()
        .map(|w| (w.entity.as_str(), w.component.as_str(), &w.problem))
        .collect()
}

#[test]
fn req_scene_006_a_registered_type_of_the_game_is_spawned_with_its_values() {
    let scene = hero(&[("Health", json!({ "current": 80, "max": 100 }))]);
    let mut world = World::new();

    let (ids, warnings) = spawn_with(&mut world, &scene, &with_health());

    assert_eq!(warnings, []);
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert_eq!(
        world.get::<Health>(entity),
        Some(&Health {
            current: 80,
            max: 100
        })
    );
}

#[test]
fn req_scene_006_spawn_uses_the_registry_of_the_world() {
    let scene = hero(&[("Health", json!({ "current": 1, "max": 2 }))]);
    let mut world = World::new();
    world.insert_resource(with_health());

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert!(world.get::<Health>(entity).is_some());
    assert!(world.contains_resource::<ComponentRegistry>());
}

#[test]
fn req_scene_006_the_built_in_names_spawn_with_no_registration() {
    let mut scene = SceneDocument::new("Test");
    let camera = scene.spawn_camera().build();
    let cube = scene.spawn_cube().build();
    let lights = hero(&[
        ("BodyShade", json!({})),
        ("DirectionalLight", json!({})),
        ("PixelArtView", json!({})),
        ("PointLight", json!({})),
        ("ProbeVolume", json!({})),
        ("ReflectionProbe", json!({})),
        ("SpotLight", json!({})),
        ("Skybox", json!({})),
        ("Sprite", json!({})),
        ("TextInWorld", json!({})),
        ("TextOnScreen", json!({})),
    ]);
    scene.add_entity(lights.entities[0].clone());
    let lamp = lights.entities[0].id;
    let mut world = World::new();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();

    assert_eq!(warnings, []);
    let entity = |id| ids.get_entity(id).expect("spawned");
    assert!(world.get::<Camera>(entity(camera)).is_some());
    assert!(world.get::<Mesh>(entity(cube)).is_some());
    assert!(world.get::<Material>(entity(cube)).is_some());
    assert!(world.get::<BodyShade>(entity(lamp)).is_some());
    assert!(world.get::<DirectionalLight>(entity(lamp)).is_some());
    let art = world.get::<PixelArtView>(entity(lamp));
    assert_eq!(art, Some(&PixelArtView::new(100.0)));
    assert!(world.get::<PointLight>(entity(lamp)).is_some());
    let probe = world.get::<ReflectionProbe>(entity(lamp));
    assert_eq!(probe, Some(&ReflectionProbe::default()));
    let volume = world.get::<ProbeVolume>(entity(lamp));
    assert_eq!(volume, Some(&ProbeVolume::default()));
    assert!(world.get::<SpotLight>(entity(lamp)).is_some());
    assert!(world.get::<Skybox>(entity(lamp)).is_some());
    assert_eq!(world.get::<Sprite>(entity(lamp)), Some(&Sprite::default()));
    assert!(world.get::<TextInWorld>(entity(lamp)).is_some());
    assert!(world.get::<TextOnScreen>(entity(lamp)).is_some());
    assert_built_in_names();
}

/// The names that the registry knows without a registration.
fn assert_built_in_names() {
    let registry = ComponentRegistry::with_builtins();
    let mut names: Vec<&str> = registry.registered_names().collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "AlwaysLoaded",
            "BodyShade",
            "Camera",
            "CameraExposure",
            "DirectionalLight",
            "InLayer",
            "LevelWater",
            "Material",
            "Mesh",
            "PixelArtView",
            "PointLight",
            "ProbeVolume",
            "ReflectionProbe",
            "Skybox",
            "SpotLight",
            "Sprite",
            "SurfaceLooks",
            "TextInWorld",
            "TextOnScreen",
            "Tint",
            "WaterDepth",
            "WaterWind"
        ]
    );
}

#[test]
fn req_scene_006_with_an_empty_registry_every_name_is_unknown() {
    let mut scene = SceneDocument::new("Test");
    let cube = scene.spawn_cube().build();
    let mut world = World::new();

    let (ids, warnings) = spawn_with(&mut world, &scene, &ComponentRegistry::new());

    let entity = ids.get_entity(cube).expect("the entity itself is spawned");
    assert!(world.get::<Mesh>(entity).is_none());
    assert!(world.get::<Material>(entity).is_none());
    let mut found = problems(&warnings);
    found.sort_by_key(|(_, component, _)| *component);
    assert_eq!(
        found,
        [
            ("Cube", "Material", &SpawnProblem::UnknownComponent),
            ("Cube", "Mesh", &SpawnProblem::UnknownComponent),
        ]
    );
}

#[test]
fn req_scene_006_a_name_that_is_not_registered_gives_one_warning() {
    let scene = hero(&[
        ("Health", json!({ "current": 80, "max": 100 })),
        ("Hinge", json!({ "angle": 90 })),
    ]);
    let mut world = World::new();

    let (ids, warnings) = spawn_with(&mut world, &scene, &with_health());

    assert_eq!(
        problems(&warnings),
        [("Hero", "Hinge", &SpawnProblem::UnknownComponent)]
    );
    assert_eq!(warnings[0].entity_id, scene.entities[0].id);
    let text = warnings[0].to_string();
    assert!(text.contains("Hero") && text.contains("Hinge"), "{text}");
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert!(world.get::<Health>(entity).is_some());
}

#[test]
fn req_scene_006_data_that_the_type_cannot_read_gives_one_warning() {
    let scene = hero(&[
        ("Health", json!({ "current": "many" })),
        ("Mesh", json!({})),
    ]);
    let mut world = World::new();

    let (ids, warnings) = spawn_with(&mut world, &scene, &with_health());

    assert_eq!(warnings.len(), 1);
    let warning = &warnings[0];
    assert_eq!(
        (warning.entity.as_str(), warning.component.as_str()),
        ("Hero", "Health")
    );
    assert!(matches!(warning.problem, SpawnProblem::InvalidData(_)));
    let text = warning.to_string();
    assert!(text.contains("Hero") && text.contains("Health"), "{text}");
    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert!(world.get::<Health>(entity).is_none());
    assert!(world.get::<Mesh>(entity).is_some());
}

#[test]
fn req_scene_006_the_settings_of_a_scene_are_not_reported() {
    let scene = hero(&[
        (
            "AmbientLight",
            json!({ "color": [1, 1, 1], "intensity": 0.2 }),
        ),
        ("FogSettings", json!({})),
        ("SceneBloom", json!({ "strength": 5.0 })),
        ("SceneGrade", json!({ "contrast": 1.2 })),
        ("SceneFilm", json!({ "grain": 0.2 })),
        ("SceneBouncedLight", json!({ "largest_step": 1.0 })),
        ("SceneSmoothing", json!({ "keep_thin_things": false })),
    ]);
    let mut world = World::new();

    let (_, warnings) =
        SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

    assert_eq!(warnings, []);
}

#[test]
fn req_scene_006_update_entity_uses_the_same_registry() {
    let mut scene = hero(&[]);
    let id = scene.entities[0].id;
    let mut world = World::new();
    world.insert_resource(with_health());
    SceneSpawner::spawn(&mut world, &scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();
    let entity = ids.get_entity(id).expect("spawned");

    let data = scene
        .get_entity_mut(id)
        .expect("the entity is in the scene");
    data.components.insert(
        "Health".to_string(),
        ComponentData::from(json!({ "current": 5, "max": 9 })),
    );
    SceneSpawner::update_entity(&mut world, entity, data).expect("the entity is updated");

    assert_eq!(
        world.get::<Health>(entity),
        Some(&Health { current: 5, max: 9 })
    );
}

#[test]
fn req_scene_006_a_field_left_out_takes_the_default_of_the_type() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Armor {
        points: u32,
        kind: String,
    }
    vibe_core::component!(Armor);
    impl Default for Armor {
        fn default() -> Self {
            Self {
                points: 10,
                kind: "leather".to_string(),
            }
        }
    }
    let mut registry = ComponentRegistry::new();
    registry.register_with_defaults::<Armor>("Armor");
    let scene = hero(&[("Armor", json!({ "points": 25, "colour": "red" }))]);
    let mut world = World::new();

    let (ids, warnings) = spawn_with(&mut world, &scene, &registry);

    let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
    assert_eq!(
        world.get::<Armor>(entity),
        Some(&Armor {
            points: 25,
            kind: "leather".to_string()
        })
    );
    assert_eq!(
        problems(&warnings),
        [(
            "Hero",
            "Armor",
            &SpawnProblem::UnknownField("colour".to_string())
        )]
    );
}

#[test]
fn req_rnd_163_a_scene_gives_the_depth_of_water() {
    let registry = ComponentRegistry::with_builtins();
    let depth = json!({"loss": [0.9, 0.4, 0.5], "deepest": 4.5, "highest": 0.4, "map": "pond.png", "size": [8, 5]});
    let scene = hero(&[("WaterDepth", depth)]);
    let mut world = World::new();
    let (ids, warnings) = spawn_with(&mut world, &scene, &registry);
    assert!(warnings.is_empty());
    let entity = ids.get_entity(scene.entities[0].id).expect("water entity");
    let expected = vibe_renderer::WaterDepth {
        loss: [0.9, 0.4, 0.5],
        deepest: 4.5,
        highest: 0.4,
        map: Some("pond.png".into()),
        size: [8.0, 5.0],
        ..Default::default()
    };
    assert_eq!(
        world.get::<vibe_renderer::WaterDepth>(entity),
        Some(&expected)
    );
}

#[test]
fn req_rnd_093_editor_description_and_scene_preserve_ripple_strength() {
    let registry = ComponentRegistry::with_builtins();
    assert!(registry.component_types().get("LevelWater").is_some());
    let scene = hero(&[("LevelWater", json!({"ripples": 0.35}))]);
    let mut world = World::new();
    let (ids, warnings) = spawn_with(&mut world, &scene, &registry);
    assert!(warnings.is_empty());
    let entity = ids.get_entity(scene.entities[0].id).expect("water entity");
    assert_eq!(
        world.get::<vibe_renderer::LevelWater>(entity),
        Some(&vibe_renderer::LevelWater { ripples: 0.35 })
    );
}
