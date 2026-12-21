use super::*;
use vibe_renderer::fog::FogSettings;
use vibe_renderer::AmbientLight;
use vibe_scene::ComponentData;

/// A scene with one entity that carries `AmbientLight` and `FogSettings`.
fn scene_with_settings(enabled: bool) -> SceneDocument {
    let mut scene = SceneDocument::new("Settings");
    let id = scene.create_entity("Environment");
    let entity = scene.get_entity_mut(id).expect("the entity was created");
    entity.enabled = enabled;
    let ambient = AmbientLight {
        intensity: 0.25,
        ..Default::default()
    };
    let fog = FogSettings {
        density: 0.5,
        ..Default::default()
    };
    entity.components.insert(
        "AmbientLight".to_string(),
        ComponentData::from_value(&ambient).expect("ambient light is data"),
    );
    entity.components.insert(
        "FogSettings".to_string(),
        ComponentData::from_value(&fog).expect("fog is data"),
    );
    scene
}

#[test]
fn req_scene_004_settings_of_a_spawned_entity_become_resources() {
    let mut world = World::new();

    spawn_scene_document(&mut world, scene_with_settings(true)).expect("the scene spawns");

    let ambient = world.get_resource::<AmbientLight>().expect("ambient light");
    assert!((ambient.intensity - 0.25).abs() < f32::EPSILON);
    let fog = world.get_resource::<FogSettings>().expect("fog");
    assert!((fog.density - 0.5).abs() < f32::EPSILON);
}

#[test]
fn req_scene_004_settings_of_a_disabled_entity_are_not_inserted() {
    let mut world = World::new();

    spawn_scene_document(&mut world, scene_with_settings(false)).expect("the scene spawns");

    assert!(world.get_resource::<AmbientLight>().is_none());
    assert!(world.get_resource::<FogSettings>().is_none());
}

#[test]
fn test_game_builder() {
    // Just test that the builder compiles and chains correctly
    let _game = Game::new().title("Test Game").window_size(800, 600);

    // Don't actually run - would block
}

#[test]
fn test_scene_embedded() {
    let json = r#"{"format_version":3,"id":"00000000-0000-0000-0000-000000000000","name":"Test","entities":[]}"#;
    let _game = Game::new().scene_embedded(json);
}

/// REQ-SCENE-035, criterion 5: a game says of a type of its own that it reaches
/// everywhere, and the registry that builds its packs has it so.
#[test]
fn req_scene_035_a_game_says_that_a_type_of_its_own_is_always_loaded() {
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Wind {
        speed: f32,
    }
    vibe_core::component!(Wind);

    let plain = Game::new().register_component::<Wind>("Wind");
    assert!(!plain.components.is_always_loaded("Wind"));
    assert!(plain.components.is_always_loaded("DirectionalLight"));

    let game = plain.always_loaded_component::<Wind>();
    assert!(game.components.is_always_loaded("Wind"));
}
