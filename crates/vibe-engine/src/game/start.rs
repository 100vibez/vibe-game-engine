//! What a game starts with: a scene, or a world (REQ-SCENE-053). The last that the game
//! names is the one.

use std::path::PathBuf;

use super::{Game, SceneSource};
use crate::scene::SceneDocument;

/// What a game starts with (REQ-SCENE-053, criterion 6).
pub(super) enum Start {
    /// The initial scene.
    Scene(SceneSource),
    /// A world, by the path of its text scene.
    World(PathBuf),
}

impl Game {
    /// Loads a scene from a file path.
    ///
    /// The scene will be loaded and spawned when the game starts.
    pub fn scene(mut self, path: impl Into<PathBuf>) -> Self {
        self.start = Some(Start::Scene(SceneSource::File(path.into())));
        self
    }

    /// Loads a scene from an embedded JSON string.
    ///
    /// Use this with `include_str!` for release builds:
    /// ```rust,ignore
    /// Game::new()
    ///     .scene_embedded(include_str!("../assets/main.vscene"))
    ///     .run();
    /// ```
    pub fn scene_embedded(mut self, json: &'static str) -> Self {
        self.start = Some(Start::Scene(SceneSource::Embedded(json)));
        self
    }

    /// Loads a pre-parsed scene document.
    pub fn scene_document(mut self, doc: SceneDocument) -> Self {
        self.start = Some(Start::Scene(SceneSource::Document(doc)));
        self
    }

    /// Starts the game with a world, named by the path of its text scene, as
    /// [`Worlds::open`](crate::Worlds::open) names it (REQ-SCENE-053).
    ///
    /// The engine opens it from the first frame on, as if the first startup system had
    /// opened it. Its request is [`Worlds::initial`](crate::Worlds::initial). Every startup
    /// system finds the request waiting and no entity of the world. A world that cannot
    /// be opened is the resource [`InitialSceneError`](super::InitialSceneError).
    ///
    /// A game starts with one scene or world: the last of [`Game::scene`],
    /// [`Game::scene_embedded`], [`Game::scene_document`], [`Game::world`] and
    /// [`Game::project`] with a start scene. A game that starts with a world has no
    /// initial scene.
    ///
    /// ```no_run
    /// use vibe_engine::Game;
    ///
    /// Game::new()
    ///     .scene_pack("scenes.vpack", "scenes.vidx")
    ///     .world("worlds/town.vscene")
    ///     .run();
    /// ```
    pub fn world(mut self, path: impl Into<PathBuf>) -> Self {
        self.start = Some(Start::World(path.into()));
        self
    }
}
