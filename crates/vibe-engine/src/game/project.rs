//! A game that starts on a project (REQ-ASSET-021, ADR-0023).

use vibe_assets::project::Project;

use super::{Game, SceneSource};

impl Game {
    /// Starts the game on a project that [`Project::open`] read.
    ///
    /// - The start scene of the project ([`Project::start_scene`]) becomes the initial
    ///   scene, as [`Game::scene`] makes it. A project without a start scene leaves the
    ///   initial scene as it was, with a warning in the log.
    /// - The asset root is the folder of the project, so the paths that the editor writes
    ///   into the scenes are read as the editor reads them.
    /// - The title of the window is the name of the project.
    /// - The project is a resource, for the systems of the game.
    ///
    /// A later call of [`Game::scene`], [`Game::title`] or [`Game::resource`] with an
    /// `AssetRoot` changes what it set.
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use vibe_engine::assets::project::Project;
    /// use vibe_engine::Game;
    ///
    /// let project = Project::open(Path::new("demo/project")).expect("the project opens");
    /// Game::new().project(project).run();
    /// ```
    #[must_use]
    pub fn project(mut self, project: Project) -> Self {
        match project.start_scene() {
            Some(scene) => self.initial_scene = Some(SceneSource::File(scene)),
            None => log::warn!(
                "The project '{}' names no start scene ({})",
                project.name(),
                project.file().display()
            ),
        }
        self.title = project.name().to_owned();
        self.app.insert_resource(project.asset_root());
        self.app.insert_resource(project);
        self
    }
}
