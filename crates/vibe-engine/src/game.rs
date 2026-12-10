//! Simplified game builder for scene-driven development.
//!
//! This module provides a high-level API for creating games where most
//! content is defined in scene files created by the editor.
//!
//! # Example
//!
//! ```rust,ignore
//! use vibe_engine::prelude::*;
//!
//! fn main() {
//!     Game::new()
//!         .title("My Awesome Game")
//!         .scene("assets/levels/main.scene")
//!         .run();
//! }
//! ```
//!
//! # With Custom Behaviors
//!
//! ```rust,ignore
//! use vibe_engine::prelude::*;
//!
//! fn main() {
//!     Game::new()
//!         .title("Platformer")
//!         .plugin(MyGamePlugin)
//!         .scene("assets/levels/world1.scene")
//!         .run();
//! }
//! ```

use crate::convenience::DefaultPlugins;
use crate::core::{App, Plugin, WindowConfig};
use crate::render::setup_renderer;
use crate::render::{RenderPipelineConfigResource, TextureSettings};
use crate::scene::{ComponentRegistry, EntityData, SceneDocument, SceneError, SceneSpawner};
use std::path::PathBuf;
use vibe_core::ecs::{Component, Resource, World};
use vibe_renderer::RenderPipelineConfig;

/// Source of scene data.
#[derive(Clone)]
pub enum SceneSource {
    /// Load from a file path at runtime.
    File(PathBuf),
    /// Embedded JSON string (compiled into binary).
    Embedded(&'static str),
    /// Pre-parsed scene document.
    Document(SceneDocument),
}

/// Resource to hold the initial scene to load.
pub struct InitialScene(pub SceneSource);
vibe_core::resource!(InitialScene);

/// High-level game builder for scene-driven games.
///
/// This provides a simplified API compared to using `App` directly.
/// Games built with `Game` are primarily data-driven, with scenes
/// created in the editor defining most of the content.
pub struct Game {
    app: App,
    title: String,
    width: u32,
    height: u32,
    initial_scene: Option<SceneSource>,
    pipeline_config: Option<RenderPipelineConfig>,
    components: ComponentRegistry,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// Creates a new game with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            app: App::new(),
            title: "Vibe Game".to_string(),
            width: 1280,
            height: 720,
            initial_scene: None,
            pipeline_config: None,
            components: crate::component_registry(),
        }
    }

    /// Sets the window title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the window size.
    pub fn window_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Adds a plugin to the game.
    ///
    /// Use this to add custom behaviors and systems.
    pub fn plugin<P: Plugin>(mut self, plugin: P) -> Self {
        self.app.add_plugin(plugin);
        self
    }

    /// Loads a scene from a file path.
    ///
    /// The scene will be loaded and spawned when the game starts.
    pub fn scene(mut self, path: impl Into<PathBuf>) -> Self {
        self.initial_scene = Some(SceneSource::File(path.into()));
        self
    }

    /// Loads a scene from an embedded JSON string.
    ///
    /// Use this with `include_str!` for release builds:
    /// ```rust,ignore
    /// Game::new()
    ///     .scene_embedded(include_str!("../assets/main.scene.json"))
    ///     .run();
    /// ```
    pub fn scene_embedded(mut self, json: &'static str) -> Self {
        self.initial_scene = Some(SceneSource::Embedded(json));
        self
    }

    /// Loads a pre-parsed scene document.
    pub fn scene_document(mut self, doc: SceneDocument) -> Self {
        self.initial_scene = Some(SceneSource::Document(doc));
        self
    }

    /// Registers a component type of the game under a name, so that a scene can have it.
    ///
    /// An entity of a scene with `"Health": { "current": 80, "max": 100 }` is then spawned
    /// with the component. The built-in components and the physics components are
    /// registered already, see [`component_registry`](crate::component_registry).
    ///
    /// ```
    /// use serde::{Deserialize, Serialize};
    /// use vibe_engine::ecs::component;
    /// use vibe_engine::Game;
    ///
    /// #[derive(Serialize, Deserialize)]
    /// struct Health {
    ///     current: u32,
    ///     max: u32,
    /// }
    /// component!(Health);
    ///
    /// let game = Game::new().register_component::<Health>("Health");
    /// ```
    #[must_use]
    pub fn register_component<T>(mut self, name: &str) -> Self
    where
        T: Component + serde::Serialize + serde::de::DeserializeOwned,
    {
        self.components.register::<T>(name);
        self
    }

    /// Adds a custom resource to the game.
    pub fn resource<R: Resource>(mut self, resource: R) -> Self {
        self.app.insert_resource(resource);
        self
    }

    /// Adds an event type to the game, as [`App::add_event`] does.
    pub fn event<E: vibe_core::ecs::Event>(mut self) -> Self {
        self.app.add_event::<E>();
        self
    }

    /// Sets the render pipeline configuration used at startup.
    pub fn render_pipeline_config(mut self, config: RenderPipelineConfig) -> Self {
        self.pipeline_config = Some(config);
        self
    }

    /// Sets how textures are compressed, and where the result is kept.
    pub fn textures(self, settings: TextureSettings) -> Self {
        self.resource(settings)
    }

    /// Runs the game.
    ///
    /// This method does not return until the game exits.
    pub fn run(self) {
        self.into_app().run();
    }

    /// Puts the game together and gives its [`App`], without opening a window.
    ///
    /// [`Game::run`] runs this app. A test, or a program with a loop of its own, calls
    /// `App::update` on it: the first update loads the initial scene and runs the startup
    /// systems, and nothing is drawn.
    ///
    /// A [`WindowConfig`] that the game gave with [`Game::resource`] is kept as it is, for
    /// example to turn vertical sync off; [`Game::title`] and [`Game::window_size`] then do
    /// not apply. Without one, the window has the title and size of the builder.
    #[must_use]
    pub fn into_app(mut self) -> App {
        // Configure the window, unless the game did
        if self.app.world().get_resource::<WindowConfig>().is_none() {
            self.app.insert_resource(WindowConfig {
                title: self.title,
                width: self.width,
                height: self.height,
                resizable: true,
                vsync: true,
            });
        }

        // Add default plugins (Core, Render, Physics)
        self.app.add_plugin(DefaultPlugins);

        let config = self.pipeline_config.take().unwrap_or_default();
        self.app
            .insert_resource(RenderPipelineConfigResource(config));

        // The components that a scene of this game can have
        self.app.insert_resource(self.components);

        // The initial scene is loaded before every startup system and every system of a frame
        if let Some(scene_source) = self.initial_scene {
            self.app.insert_resource(InitialScene(scene_source));
            self.app.add_pre_startup_system(load_initial_scene);
        }

        // Set up render graph-based rendering
        setup_renderer(&mut self.app);

        self.app
    }
}

/// The reason why the initial scene of a game is not in the world.
///
/// The engine inserts this resource when the scene given to [`Game::scene`],
/// [`Game::scene_embedded`] or [`Game::scene_document`] cannot be read or spawned. It tries
/// once, before the first system of the game runs, and writes the error to the log once. The
/// game goes on with a world that has no entity of the scene.
///
/// # Example
///
/// ```
/// use vibe_engine::ecs::*;
/// use vibe_engine::InitialSceneError;
///
/// fn stop_without_a_scene(failure: OptionalRes<InitialSceneError>) {
///     if let Some(failure) = failure.get() {
///         eprintln!("no scene: {}", failure.error);
///     }
/// }
/// ```
#[derive(Debug)]
pub struct InitialSceneError {
    /// What went wrong.
    pub error: SceneError,
}
vibe_core::resource!(InitialSceneError);

/// Loads and spawns the initial scene. Runs once, see [`App::add_pre_startup_system`].
fn load_initial_scene(world: &mut World) {
    let Some(InitialScene(source)) = world.remove_resource::<InitialScene>() else {
        return;
    };
    let loaded = read_scene(source).and_then(|scene| spawn_scene_document(world, scene));
    match loaded {
        Ok(()) => log::info!("Initial scene spawned successfully"),
        Err(error) => {
            log::error!("The initial scene is not loaded: {error}");
            world.insert_resource(InitialSceneError { error });
        }
    }
}

/// Reads the document of a scene from where the game said it is.
fn read_scene(source: SceneSource) -> Result<SceneDocument, SceneError> {
    match source {
        SceneSource::File(path) => {
            log::info!("Loading scene from {path:?}");
            SceneDocument::load(&path)
        }
        SceneSource::Embedded(json) => SceneDocument::from_json(json),
        SceneSource::Document(document) => Ok(document),
    }
}

/// Spawns a scene's entities and inserts its global settings as resources.
pub(crate) fn spawn_scene_document(
    world: &mut World,
    scene_doc: SceneDocument,
) -> Result<(), SceneError> {
    // Spawn all entities from the scene into the ECS world
    let id_map = SceneSpawner::spawn(world, &scene_doc)?;
    log::info!(
        "Spawned {} entities from scene '{}'",
        id_map.len(),
        scene_doc.name
    );
    // AmbientLight and FogSettings are resources of the world, not components. They are read
    // from the entities that were spawned: a disabled entity gives none.
    let spawned = |entity: &&EntityData| id_map.get_entity(entity.id).is_some();
    let ambient = scene_setting::<vibe_renderer::AmbientLight>(&scene_doc, "AmbientLight", spawned);
    let fog = scene_setting::<vibe_renderer::fog::FogSettings>(&scene_doc, "FogSettings", spawned);
    if let Some(ambient) = ambient {
        log::info!(
            "Inserting AmbientLight as resource: color={:?}, intensity={}",
            ambient.color,
            ambient.intensity
        );
        world.insert_resource(ambient);
    }
    if let Some(fog) = fog {
        log::info!(
            "Inserting FogSettings as resource: enabled={}, mode={:?}, density={}",
            fog.enabled,
            fog.mode,
            fog.density
        );
        world.insert_resource(fog);
    }

    // Store the ID map for later reference
    world.insert_resource(id_map);
    // Store scene document as resource for later access
    world.insert_resource(scene_doc);
    Ok(())
}

/// The first component named `name`, on an entity that passes `spawned`, that reads as a `T`.
fn scene_setting<T: serde::de::DeserializeOwned>(
    scene: &SceneDocument,
    name: &str,
    spawned: impl Fn(&&EntityData) -> bool,
) -> Option<T> {
    scene
        .entities
        .iter()
        .filter(spawned)
        .filter_map(|entity| entity.components.get(name))
        .find_map(|data| data.to_value::<T>().ok())
}

#[cfg(test)]
mod tests {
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
        let json = r#"{"id":"00000000-0000-0000-0000-000000000000","name":"Test","entities":[]}"#;
        let _game = Game::new().scene_embedded(json);
    }
}
