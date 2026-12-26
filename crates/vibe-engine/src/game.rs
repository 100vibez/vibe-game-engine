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

use crate::asset_pack::AssetPack;
use crate::convenience::DefaultPlugins;
use crate::core::{App, Plugin, WindowConfig, WindowTheme};
use crate::open_worlds::{add_worlds, do_scene_and_world_requests, WorldRequest};
use crate::packed_scenes::{PackedScenes, ScenePackSource};
use crate::render::setup_renderer;
use crate::render::{RenderConfigResource, TextureSettings};
use crate::scene::{
    ComponentRegistry, SceneDocument, SceneError, SceneHandle, SceneSpawner, SpawnWarning,
};
use crate::scene_settings::{insert_scene_settings, SettingsOf};
use crate::scenes::{do_scene_requests, Scenes};
use std::path::PathBuf;
use std::sync::Arc;
use vibe_assets::AssetReader;
use vibe_core::ecs::{world_system, Component, Resource, SystemOrder, World};
use vibe_core::{Phase, WindowInput};
use vibe_renderer::RenderConfig;

mod build_packs;
mod component_types;
mod project;
mod rendering;
mod shown;
mod start;
mod start_scene;
pub use build_packs::{BuildPacksError, ProjectPacksReport, BUILD_PACKS};
pub use component_types::WRITE_COMPONENT_TYPES;
pub use rendering::{read_render_choices, rendering_file, write_render_choices, RENDERING_FILE};
pub use shown::{REPORT_SHOWN, SHOWN_LINE};
use start::Start;
pub use start_scene::START_SCENE;

/// Source of scene data.
#[derive(Clone)]
pub enum SceneSource {
    /// Load from a file path at runtime, or by the identity of the scene (REQ-ASSET-014).
    File(PathBuf),
    /// Embedded JSON string (compiled into binary).
    Embedded(&'static str),
    /// Pre-parsed scene document.
    Document(SceneDocument),
}

/// High-level game builder for scene-driven games.
///
/// This provides a simplified API compared to using `App` directly.
/// Games built with `Game` are primarily data-driven, with scenes
/// created in the editor defining most of the content.
pub struct Game {
    app: App,
    /// The window, unless the game gives a [`WindowConfig`] of its own.
    window: WindowConfig,
    /// The scene or the world that the game starts with: the last that was named.
    start: Option<Start>,
    pipeline_config: Option<RenderConfig>,
    /// The render settings of the project, which go over `pipeline_config` (ADR-0045).
    render_choices: Option<vibe_renderer::RenderChoices>,
    components: ComponentRegistry,
    asset_pack: Option<AssetPack>,
    scene_pack: Option<ScenePackSource>,
    /// The assets that only the code names, for a build ([`Game::assets_named_by_code`]).
    named_assets: Vec<String>,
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
            window: WindowConfig::new("Vibe Game", 1280, 720),
            start: None,
            pipeline_config: None,
            render_choices: None,
            components: crate::component_registry(),
            asset_pack: None,
            scene_pack: None,
            named_assets: Vec::new(),
        }
    }

    /// Sets the window title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.window.title = title.into();
        self
    }

    /// Sets the window size.
    pub fn window_size(mut self, width: u32, height: u32) -> Self {
        self.window.width = width;
        self.window.height = height;
        self
    }

    /// Sets the colours of the title bar and the borders of the window (REQ-CORE-018). The
    /// system's own by default; a game with a dark picture asks for [`WindowTheme::Dark`].
    pub fn window_theme(mut self, theme: WindowTheme) -> Self {
        self.window.theme = theme;
        self
    }

    /// Adds a plugin to the game.
    ///
    /// Use this to add custom behaviors and systems.
    pub fn plugin<P: Plugin>(mut self, plugin: P) -> Self {
        self.app.add_plugin(plugin);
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

    /// Says that an entity with a component of the type `T` is always loaded in a world,
    /// with every entity under it, as an entity with a `DirectionalLight` is
    /// ([`ComponentRegistry::always_loaded`]). `T` is registered first, with
    /// [`Game::register_component`].
    #[must_use]
    pub fn always_loaded_component<T: Component>(mut self) -> Self {
        self.components.always_loaded::<T>();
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

    /// Sets the render configuration. The render settings of a project go over it ([`Game::project`]).
    pub fn render_pipeline_config(mut self, config: RenderConfig) -> Self {
        self.pipeline_config = Some(config);
        self
    }

    /// Sets how textures are compressed, and where the result is kept.
    pub fn textures(self, settings: TextureSettings) -> Self {
        self.resource(settings)
    }

    /// Makes the game read every asset from a pack: the pack file and its index file, as
    /// `vibe_engine::assets::build_asset_pack_files` writes them.
    ///
    /// The game names its assets as before, in its components and its scenes, by their
    /// paths against the asset root. No file under the root is opened. An asset that the
    /// pack does not have fails, with a reason that names the asset and the pack; the file
    /// is not read in its place. A pack that cannot be opened is written to the log once,
    /// and every asset fails with that reason.
    ///
    /// The pack takes the place of an `AssetReader` that the game gave as a resource.
    ///
    /// ```no_run
    /// use vibe_engine::Game;
    ///
    /// Game::new()
    ///     .asset_pack("game.vpack", "game.vidx")
    ///     .scene("assets/main.vscene")
    ///     .run();
    /// ```
    #[must_use]
    pub fn asset_pack(mut self, pack: impl Into<PathBuf>, index: impl Into<PathBuf>) -> Self {
        self.asset_pack = Some(AssetPack::Files(pack.into(), index.into()));
        self
    }

    /// Makes the game read every asset from a pack that is in memory, as
    /// [`Game::asset_pack`] does from files. A game on the web carries its pack this way,
    /// for example with `include_bytes!`.
    #[must_use]
    pub fn asset_pack_bytes(mut self, pack: Vec<u8>, index: Vec<u8>) -> Self {
        self.asset_pack = Some(AssetPack::Bytes(pack, index));
        self
    }

    /// Makes the game load its scenes from a pack of runtime scenes: the pack file and its
    /// index file, as [`build_scene_pack_files`](crate::build_scene_pack_files) writes them.
    ///
    /// The game names its scenes as before. The path that is given to [`Game::scene`] and
    /// in [`SceneSource::File`] is the name of the scene in the pack, and no scene file is
    /// opened. A scene that the pack does not have fails, with an error that names the
    /// scene and the pack; the file is not read in its place. A pack that cannot be opened,
    /// or that was built for other component types, is written to the log once, and every
    /// such scene fails with that reason.
    ///
    /// A scene that the game carries itself ([`Game::scene_embedded`],
    /// [`Game::scene_document`]) has no name, and is spawned from its text as before.
    ///
    /// ```no_run
    /// use vibe_engine::Game;
    ///
    /// Game::new()
    ///     .scene_pack("scenes.vpack", "scenes.vidx")
    ///     .scene("assets/main.vscene")
    ///     .run();
    /// ```
    #[must_use]
    pub fn scene_pack(mut self, pack: impl Into<PathBuf>, index: impl Into<PathBuf>) -> Self {
        self.scene_pack = Some(ScenePackSource::Files(pack.into(), index.into()));
        self
    }

    /// Makes the game load its scenes from a pack that is in memory, as
    /// [`Game::scene_pack`] does from files. A game on the web carries its pack this way,
    /// for example with `include_bytes!`.
    #[must_use]
    pub fn scene_pack_bytes(mut self, pack: Vec<u8>, index: Vec<u8>) -> Self {
        self.scene_pack = Some(ScenePackSource::Bytes(pack, index));
        self
    }

    /// Makes the game load its scenes from a pack that it reads through `reader`, as
    /// [`Game::scene_pack`] does from files. The reader gives each entry of the pack by its
    /// name: the reader of a pack file with an empty asset root does, and so does a reader
    /// of the game's own, for example one that fetches the entries.
    #[must_use]
    pub fn scene_pack_from(mut self, reader: AssetReader) -> Self {
        self.scene_pack = Some(ScenePackSource::Reader(reader));
        self
    }

    /// Runs the game.
    ///
    /// This method does not return until the game exits. When the environment variable
    /// [`WRITE_COMPONENT_TYPES`] names a file, the game writes its component types there
    /// and returns at once, without a window (ADR-0028). When [`BUILD_PACKS`] names a
    /// folder, the game writes the packs of its project there ([`Game::build_packs`]) and
    /// returns, or ends the process with the exit code 1 when they cannot be built
    /// (ADR-0034). When [`START_SCENE`] names a scene file, the game starts on it
    /// (ADR-0033). When [`EDITOR_CHANNEL`](crate::EDITOR_CHANNEL) is set, the game plays in
    /// the editor's Viewport without a window, until the editor closes the channel (ADR-0076).
    /// In a window and in the Viewport, the game ends after a frame in which a system asked
    /// to end with [`EndRequest`](vibe_core::EndRequest) (REQ-CORE-024).
    pub fn run(self) {
        if self.write_component_types_if_asked() || self.build_packs_if_asked() {
            return;
        }
        crate::editor_channel::run_app(self.into_app());
    }

    /// Puts the game together and gives its [`App`], without opening a window.
    ///
    /// [`Game::run`] runs this app. A test, or a program with a loop of its own, calls
    /// `App::update` on it: the first update loads the initial scene and runs the startup
    /// systems, and nothing is drawn.
    ///
    /// When the environment variable [`START_SCENE`] names a scene file, that scene is the
    /// initial scene, whatever [`Game::project`] or [`Game::scene`] set (ADR-0033). When
    /// [`REPORT_SHOWN`] is set, the game says when its window shows its first picture
    /// (ADR-0042).
    ///
    /// A [`WindowConfig`] that the game gave with [`Game::resource`] is kept as it is, for
    /// example to turn vertical sync off; [`Game::title`], [`Game::window_size`] and
    /// [`Game::window_theme`] then do not apply. Without one, the window has the title, size
    /// and theme of the builder.
    #[must_use]
    pub fn into_app(mut self) -> App {
        self.start_scene_from(std::env::var_os(START_SCENE));
        self.report_shown_from(std::env::var_os(REPORT_SHOWN));
        let config = self.take_render_config();
        // Configure the window, unless the game did
        if self.app.world().get_resource::<WindowConfig>().is_none() {
            self.app.insert_resource(std::mem::take(&mut self.window));
        }

        // The assets come from the pack, read against the root that the game named
        if let Some(pack) = self.asset_pack.take() {
            crate::asset_pack::read_from(&mut self.app, pack);
        }
        crate::asset_identities::start(self.app.world_mut());

        // Add default plugins (Core, Render, Physics)
        self.app.add_plugin(DefaultPlugins);

        self.app.insert_resource(RenderConfigResource(config));

        // The initial scene is loaded before every startup system and every system of a
        // frame. It is the first request for a scene; the later ones are done at the start
        // of a frame, before the systems of the game.
        let mut scenes = Scenes::default();
        // The pack of scenes is opened for the components of this game
        let pack = self.scene_pack.take();
        let pack = pack.map(|pack| Arc::new(PackedScenes::open(pack, &self.components)));
        if let Some(pack) = &pack {
            scenes.read_from_pack(Arc::clone(pack));
        }
        let (scene, world) = match self.start.take() {
            Some(Start::Scene(scene)) => (Some(scene), None),
            Some(Start::World(world)) => (None, Some(world)),
            None => (None, None),
        };
        add_worlds(&mut self.app, pack, world);

        // The components that a scene of this game can have
        self.app.insert_resource(self.components);

        if let Some(scene_source) = scene {
            scenes.load_initial(scene_source);
            self.app.add_pre_startup_system(do_scene_requests);
        }
        self.app.insert_resource(scenes);
        self.app.add_system_in(
            Phase::Input,
            crate::frame_trace::enter_frame
                .after(vibe_core::StartOfFrame)
                .before(WindowInput),
        );
        self.app.add_system_in(
            Phase::Input,
            // A menu of a scene loaded in this frame takes the input and commands of the frame.
            world_system(do_scene_and_world_requests)
                .after(WindowInput)
                .before(crate::ui::MenuControls),
        );
        let quieten = crate::open_worlds::quieten.before(vibe_audio::AudioSystems);
        self.app.add_system_in(Phase::Derive, quieten);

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
/// The person is told too: a panel over the picture has the name of the scene and the error,
/// until a scene or a world is loaded. A game that shows something of its own removes this
/// resource, and the panel goes. Without a logger the error is also on the error output.
///
/// It is also the failure of the world given to [`Game::world`] (REQ-SCENE-053). The engine
/// inserts it in the frame in which the request [`Worlds::initial`](crate::Worlds::initial)
/// fails, before the systems of the game run: in the first frame without a pack of scenes,
/// and later with one, once the world was read. Nothing of the world is then in the running
/// world.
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
    /// What went wrong. The state of the request [`Scenes::initial`], or of
    /// [`Worlds::initial`](crate::Worlds::initial), has the same error.
    pub error: Arc<SceneError>,
}
vibe_core::resource!(InitialSceneError);

/// Reads the document of a scene from where the game said it is.
pub(crate) fn read_scene(source: SceneSource) -> Result<SceneDocument, SceneError> {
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
///
/// Returns what the spawner could not use, in the components and in the settings
/// (`AmbientLight`, `FogSettings`) of the entities; each is also written to the log.
pub(crate) fn spawn_scene_document(
    world: &mut World,
    scene_doc: SceneDocument,
) -> Result<Vec<SpawnWarning>, SceneError> {
    spawn_document_reporting(world, scene_doc).map(|(_, warnings)| warnings)
}

/// Spawns a scene as [`spawn_scene_document`] does, and returns the handle of the spawn.
pub(crate) fn spawn_document(
    world: &mut World,
    scene_doc: SceneDocument,
) -> Result<SceneHandle, SceneError> {
    spawn_document_reporting(world, scene_doc).map(|(handle, _)| handle)
}

/// Spawns the text scene of a world as [`spawn_document`] spawns a scene, without the
/// content of its layers: a layer of a world is off (REQ-SCENE-035).
pub(crate) fn spawn_world_document(
    world: &mut World,
    scene_doc: SceneDocument,
    request: WorldRequest,
) -> Result<SceneHandle, SceneError> {
    let spawn = SceneSpawner::spawn_without_layers_reporting;
    spawn_document_with(world, scene_doc, spawn, Some(request)).map(|(handle, _)| handle)
}

pub(crate) fn spawn_document_reporting(
    world: &mut World,
    scene_doc: SceneDocument,
) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
    spawn_document_with(world, scene_doc, SceneSpawner::spawn_reporting, None)
}

type Spawned = (SceneHandle, Vec<SpawnWarning>);

fn spawn_document_with(
    world: &mut World,
    scene_doc: SceneDocument,
    spawn: fn(&mut World, &SceneDocument) -> Result<Spawned, SceneError>,
    of: Option<WorldRequest>,
) -> Result<Spawned, SceneError> {
    let (handle, mut warnings) = spawn(world, &scene_doc)?;
    log::info!(
        "Spawned {} entities from scene '{}'",
        SceneSpawner::entities(world, handle).map_or(0, |entities| entities.len()),
        scene_doc.name
    );
    let of = of.map_or(SettingsOf::Scene(handle), SettingsOf::World);
    warnings.extend(insert_scene_settings(world, &scene_doc, of));
    for warning in &warnings {
        log::warn!("Scene '{}': {warning}", scene_doc.name);
    }
    world.insert_resource(scene_doc);
    Ok((handle, warnings))
}

#[cfg(test)]
mod tests;
