//! Scenes with settings, and what a game has of them. The tests of `scene_settings_order.rs` and
//! `scene_settings_packs.rs` share them.

use std::fmt::Debug;

use serde_json::json;
use vibe_engine::ecs::{Resource, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{SceneBloom, SceneBouncedLight, SceneFilm, SceneGrade, SceneSmoothing};
use vibe_engine::scene::ComponentData;
use vibe_engine::{SceneRequest, SceneState};

/// A scene whose entity carries settings, by name with their data.
pub fn scene(name: &str, settings: &[(&str, serde_json::Value)]) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    let id = scene.create_entity(name);
    let entity = scene.get_entity_mut(id).expect("the entity was made");
    for (setting, data) in settings {
        let data = ComponentData::from(data.clone());
        entity.components.insert((*setting).to_owned(), data);
    }
    scene
}

/// A scene with every setting.
pub fn title() -> SceneDocument {
    let settings = [
        ("AmbientLight", json!({ "intensity": 0.7 })),
        ("AmbientGround", json!({ "color": [0.3, 0.2, 0.1] })),
        ("FogSettings", json!({ "enabled": true, "density": 0.3 })),
        ("SceneBloom", json!({ "width": 9.0 })),
        ("SceneGrade", json!({ "temperature": 4000.0 })),
        ("SceneFilm", json!({ "vignette": 0.3 })),
        ("SceneBouncedLight", json!({ "largest_step": 0.5 })),
        ("SceneSmoothing", json!({ "keep_thin_things": false })),
    ];
    scene("Title", &settings)
}

/// A scene without a setting.
pub fn plain() -> SceneDocument {
    scene("Plain", &[])
}

/// What the picture is made with.
pub fn settings(world: &World) -> [String; 8] {
    fn of<T: Resource + Debug>(world: &World) -> String {
        format!("{:?}", world.get_resource::<T>())
    }
    [
        of::<AmbientLight>(world),
        of::<FogSettings>(world),
        of::<SceneBloom>(world),
        of::<SceneGrade>(world),
        of::<SceneFilm>(world),
        of::<SceneBouncedLight>(world),
        of::<SceneSmoothing>(world),
        of::<AmbientGround>(world),
    ]
}

/// A game without settings of its own, or one that sets the ambient light and the fog.
pub fn game(sets_its_own: bool) -> App {
    let game = Game::new();
    if !sets_its_own {
        return game.into_app();
    }
    let ambient = AmbientLight {
        intensity: 0.05,
        ..AmbientLight::default()
    };
    let fog = FogSettings {
        density: 0.9,
        ..FogSettings::default()
    };
    game.resource(ambient).resource(fog).into_app()
}

/// Runs frames until a scene is loaded.
pub fn wait_for(app: &mut App, request: SceneRequest) {
    for _ in 0..5000 {
        app.update();
        match app.world().resource::<Scenes>().state(request) {
            SceneState::Loaded(_) => return,
            SceneState::Failed(error) => panic!("{error}"),
            _ => std::thread::sleep(std::time::Duration::from_micros(200)),
        }
    }
    panic!("the scene was not loaded");
}

/// Asks for a change of scene.
pub fn change(app: &mut App, _: Option<SceneRequest>, to: SceneDocument) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.change_to(SceneSource::Document(to))
}
