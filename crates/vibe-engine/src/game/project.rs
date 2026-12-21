//! A game that starts on a project (REQ-ASSET-021, ADR-0023), and on a build of a project
//! (REQ-ASSET-025, ADR-0034).

use vibe_assets::project::Project;

#[cfg(doc)]
use super::RENDERING_FILE;
use super::{Game, SceneSource, Start};
use crate::asset_pack::AssetPack;
use crate::packed_scenes::ScenePackSource;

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
    /// - When the folder of the project holds the packs of a build ([`Project::packs`]),
    ///   the game reads its scenes and its assets from them, as [`Game::scene_pack`] and
    ///   [`Game::asset_pack`] make it, and opens no scene or asset file (ADR-0034). A scene
    ///   named by a path in the folder of the project is found in the pack by its path
    ///   against that folder.
    /// - The render settings of the project, in the file [`RENDERING_FILE`] of its folder of
    ///   configuration, go over those of [`Game::render_pipeline_config`] when the app is
    ///   made, whatever the order of the calls: each slot that the file describes replaces
    ///   the one of the code (REQ-RND-052, ADR-0045). Without the file the code's
    ///   configuration stays; a file that cannot be read is written to the log.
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
            Some(scene) => self.start = Some(Start::Scene(SceneSource::File(scene))),
            None => log::warn!(
                "The project '{}' names no start scene ({})",
                project.name(),
                project.file().display()
            ),
        }
        if let Some(packs) = project.packs() {
            log::info!(
                "Reading the scenes and assets of the build {}",
                project.root().display()
            );
            self.scene_pack = Some(ScenePackSource::Files(packs.scenes, packs.scene_index));
            self.asset_pack = Some(AssetPack::Files(packs.assets, packs.asset_index));
        }
        self.read_rendering(&project);
        self.window.title = project.name().to_owned();
        self.app.insert_resource(project.asset_root());
        self.app.insert_resource(project);
        self
    }
}
