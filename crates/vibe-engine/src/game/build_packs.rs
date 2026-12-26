//! A game writes the packs of its project, with its own component types, for a build
//! (REQ-ASSET-024, ADR-0034).

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use vibe_assets::project::{Project, ProjectPacks};
use vibe_assets::{AssetPackReport, AssetReader};
use vibe_scene::SceneSources;

use crate::asset_identities::read_scene_of;

use super::Game;
use crate::scene_assets::{assets_of_project, ListOfTheGame, SceneAssetsError, TypesOfTheGame};
use crate::scene_pack::{self, ScenePackError, ScenePackReport, ScenePackSettings};

/// The environment variable that makes [`Game::run`] write the packs of its project into
/// the folder that it names, and end without a window. The editor sets it for a build.
pub const BUILD_PACKS: &str = "VIBE_BUILD_PACKS";

/// The folder in the project's `.vibe/Built/` folder where a build keeps the runtime scenes
/// that it built, so that the next build builds again only the scenes that changed.
const KEPT_SCENES: &str = "Scenes";

/// What [`Game::build_packs`] wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectPacksReport {
    /// The files of the packs.
    pub packs: ProjectPacks,
    /// The pack of scenes.
    pub scenes: ScenePackReport,
    /// The pack of assets.
    pub assets: AssetPackReport,
    /// What the build found in the names of the assets and could build all the same: one line
    /// for each absolute name of a scene, with the scene and the entity.
    pub asset_warnings: Vec<String>,
}

/// Why the packs of a project were not written.
#[derive(Debug)]
pub enum BuildPacksError {
    /// The game was not started on a project ([`Game::project`]).
    NoProject,
    /// The folder of the packs cannot be made.
    Folder {
        /// The folder.
        folder: PathBuf,
        /// What the file system said.
        error: std::io::Error,
    },
    /// The content folders of the project have no scene.
    NoScenes,
    /// The project file names no start scene (`startup.default_scene`), so the build
    /// would start on nothing.
    NoStartScene,
    /// The start scene is not among the scenes of the content folders: the file is not
    /// there, or it is outside the content folders. The build would not start.
    StartSceneNotPacked(PathBuf),
    /// The pack of scenes cannot be built.
    Scenes(ScenePackError),
    /// The assets of the scenes cannot be found, or their pack cannot be built: a file of
    /// a scene or of [`Game::assets_named_by_code`] cannot be read, or a name of
    /// [`Game::assets_named_by_code`] is one that a build cannot take.
    Assets(SceneAssetsError),
}

impl fmt::Display for BuildPacksError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => write!(out, "the game was not started on a project"),
            Self::Folder { folder, error } => {
                write!(
                    out,
                    "the folder {} cannot be made: {error}",
                    folder.display()
                )
            }
            Self::NoScenes => write!(out, "the content folders of the project have no scene"),
            Self::NoStartScene => write!(
                out,
                "the project names no start scene (startup.default_scene), so the build would \
                 start on nothing"
            ),
            Self::StartSceneNotPacked(file) => write!(
                out,
                "the start scene {} is not a scene of the content folders of the project (the \
                 file is missing, or outside them; the case of the name matters), so the build \
                 would not start",
                file.display()
            ),
            Self::Scenes(error) => error.fmt(out),
            Self::Assets(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for BuildPacksError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Folder { error, .. } => Some(error),
            Self::Scenes(error) => Some(error),
            Self::Assets(error) => Some(error),
            Self::NoProject
            | Self::NoScenes
            | Self::NoStartScene
            | Self::StartSceneNotPacked(_) => None,
        }
    }
}

impl Game {
    /// Names assets that only the code of the game names, so that a build has them
    /// ([`Game::build_packs`]).
    ///
    /// A build finds the assets that the scenes of the project name, also in a field that a
    /// component type of the game declares as an asset ([`Game::describe_component`]). It cannot
    /// find a model that a system spawns, a sound that the code plays by its name, or an asset
    /// in a field that is not declared: the game says them here. Each name is the path of
    /// the file against the folder of the project, as the code gives it to the engine. The
    /// names of every call are kept. They change nothing in a game that does not build.
    ///
    /// - The kind of an asset is told by the ending of its name only. A model comes with
    ///   the pictures that it shows, and a sheet (`.vsheet`) with its picture. Every other
    ///   name is the bytes of its file: what such a file names is not followed.
    /// - A name that is absolute, that begins with a drive of Windows (`C:`), or that leaves
    ///   the folder of the project, fails the build
    ///   ([`SceneAssetsError::OutsideTheRoot`]), also when its file is in the folder. A
    ///   build finds an asset by the text of its name, and only the path against the folder
    ///   is the same name wherever the build is. The check reads the text of the name and
    ///   never the file system: `a/../b.png` is the name `b.png`, and a link in the folder
    ///   that points out of it is taken, and is packed under its name in the folder.
    /// - A scene (`.vscene`) is not named here, and fails the build
    ///   ([`SceneAssetsError::ListedScene`]). The scenes of a build are those of the content
    ///   folders of the project.
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use vibe_engine::assets::project::Project;
    /// use vibe_engine::Game;
    ///
    /// let project = Project::open(Path::new("my-game")).expect("the project opens");
    /// Game::new()
    ///     .project(project)
    ///     .assets_named_by_code(["Content/Models/Coin.gltf", "Content/Sounds/Win.ogg"])
    ///     .run();
    /// ```
    #[must_use]
    pub fn assets_named_by_code<N: Into<String>>(
        mut self,
        names: impl IntoIterator<Item = N>,
    ) -> Self {
        self.named_assets.extend(names.into_iter().map(Into::into));
        self
    }

    /// Writes the packs of the project of the game into `folder`: the files of
    /// [`ProjectPacks::in_folder`].
    ///
    /// - The pack of scenes has every scene of the project ([`Project::scenes`]), built with
    ///   the component types of this game, under its path against the folder of the
    ///   project, such as `Content/Scenes/Main.vscene`.
    /// - The pack of assets has every asset that these scenes name
    ///   ([`assets_of_scenes`](crate::assets_of_scenes)), also in a field that a component
    ///   type of this game declares as an asset, and every asset that the game named with
    ///   [`Game::assets_named_by_code`], under its path against the folder of the project.
    ///   An asset that a scene names by an absolute path is under that path, with a warning
    ///   in the report: it is a path of the computer that builds.
    ///
    /// A game that runs on a folder with these packs reads its scenes and assets from them
    /// ([`Game::project`]). The runtime scenes are kept in `.vibe/Built/Scenes` of the
    /// project, so that the next build builds again only what changed.
    ///
    /// # Errors
    ///
    /// [`BuildPacksError::NoProject`] when the game was not started on a project,
    /// [`BuildPacksError::NoScenes`] when the content folders have no scene,
    /// [`BuildPacksError::NoStartScene`] and [`BuildPacksError::StartSceneNotPacked`] when the
    /// start scene of the project would not be in the pack, and the error of the first scene
    /// or asset that cannot be built.
    ///
    /// Every scene is built, every name of [`Game::assets_named_by_code`] is checked and
    /// every file of an asset is read before the first file of a pack is written. So a
    /// build that fails for a scene, an asset or a name leaves the files of an earlier
    /// build in `folder` as they were. Only the file system can still stop a build between
    /// its two packs. Two things are written by a build that fails all the same:
    ///
    /// - The runtime scenes in `.vibe/Built/Scenes` of the project, which are kept while
    ///   the scenes are built. The next build takes them from there.
    /// - `folder`, when it is not there and a file that is not a model or a sheet cannot
    ///   be read, such as a picture or a sound: such files are read after the folder is
    ///   made, and it stays empty. It is not made when a scene cannot be built, when a
    ///   model or a sheet cannot be read, or when a name is one that a build cannot take.
    pub fn build_packs(&self, folder: &Path) -> Result<ProjectPacksReport, BuildPacksError> {
        let project = self.app.world().get_resource::<Project>();
        let project = project.ok_or(BuildPacksError::NoProject)?;
        let names = scenes_of(project)?;
        let packs = ProjectPacks::in_folder(folder);
        let root = project.asset_root();
        let sources = {
            let root = root.clone();
            SceneSources::new(move |name| read_scene_of(&root, name))
        };
        let reader = AssetReader::default();
        let settings = ScenePackSettings {
            models: Some(crate::model_boxes(&root, &reader)),
            kept_in: Some(project.paths().built_dir.join(KEPT_SCENES)),
            ..ScenePackSettings::default()
        };
        // Everything is built, read and checked first, and the packs are written last.
        let scenes = scene_pack::build(&names, &sources, &self.components, &settings)
            .map_err(BuildPacksError::Scenes)?;
        let game = TypesOfTheGame::among(self.components.component_types());
        let assets = assets_of_project(&names, &sources, (&root, &reader), &game);
        let assets = assets.map_err(BuildPacksError::Assets)?;
        let listed = ListOfTheGame::read(&self.named_assets, &root, &reader)
            .map_err(BuildPacksError::Assets)?;
        std::fs::create_dir_all(folder).map_err(|error| BuildPacksError::Folder {
            folder: folder.to_owned(),
            error,
        })?;
        let asset_warnings = assets.warnings().collect();
        // The pack of assets reads every file before it writes, so it goes first: after
        // it, only the writing of the pack of scenes is left.
        let (pack, index) = (&packs.assets, &packs.asset_index);
        let assets = assets
            .write_pack_files(&root, &reader, (&listed, &names), pack, index)
            .map_err(BuildPacksError::Assets)?;
        let scenes = scenes
            .write_files(&packs.scenes, &packs.scene_index)
            .map_err(BuildPacksError::Scenes)?;
        Ok(ProjectPacksReport {
            packs,
            scenes,
            assets,
            asset_warnings,
        })
    }

    /// Writes the packs when [`BUILD_PACKS`] names a folder, and says what it wrote on the
    /// error output, where the editor shows it. Returns whether it was asked to. A build
    /// that fails ends the process with the exit code 1, so that the editor sees it.
    ///
    /// A game on a build, whose project has packs, does not build: it says on the error
    /// output that it leaves the variable alone, and runs as without it (ADR-0034).
    pub(super) fn build_packs_if_asked(&self) -> bool {
        self.build_packs_into(std::env::var_os(BUILD_PACKS))
    }

    /// [`Game::build_packs_if_asked`] with the value of the variable.
    fn build_packs_into(&self, value: Option<OsString>) -> bool {
        let Some(folder) = value.filter(|f| !f.is_empty()) else {
            return false;
        };
        let project = self.app.world().get_resource::<Project>();
        if project.is_some_and(|project| project.packs().is_some()) {
            eprintln!("warning: {BUILD_PACKS} is left alone: this game runs a build");
            return false;
        }
        let folder = PathBuf::from(folder);
        match self.build_packs(&folder) {
            Ok(report) => tell(&report, &folder),
            Err(error) => {
                eprintln!("error: Cannot build the packs: {error}");
                std::process::exit(1);
            }
        }
        true
    }
}

/// The scenes of the project for its pack, checked: there is at least one, and the start
/// scene is among them.
fn scenes_of(project: &Project) -> Result<Vec<String>, BuildPacksError> {
    let names = project.scenes();
    if names.is_empty() {
        return Err(BuildPacksError::NoScenes);
    }
    let start = project.start_scene().ok_or(BuildPacksError::NoStartScene)?;
    let packed = project
        .name_of(&start)
        .is_some_and(|name| names.contains(&name));
    if !packed {
        return Err(BuildPacksError::StartSceneNotPacked(start));
    }
    Ok(names)
}

/// Writes what a build of the packs found and wrote on the error output: each warning of a
/// scene and of the names of its assets, then what is in the packs.
fn tell(report: &ProjectPacksReport, folder: &Path) {
    for scene in &report.scenes.scenes {
        for warning in &scene.warnings {
            eprintln!("warning: scene '{}': {warning}", scene.name);
        }
    }
    for warning in &report.asset_warnings {
        eprintln!("warning: {warning}");
    }
    eprintln!(
        "Built the packs in {}: {} scenes, {} assets",
        folder.display(),
        report.scenes.scenes.len(),
        report.assets.names.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-ASSET-024, criterion 6: a game on a build leaves the variable alone.
    #[test]
    fn req_asset_024_a_build_does_not_build_again() {
        let dir = std::env::temp_dir().join(format!("vibe-again-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let mut descriptor = vibe_assets::ProjectDescriptor::new("Game");
        descriptor.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
        descriptor.save(&dir.join("Game.vproject")).expect("saved");
        for file in ProjectPacks::in_folder(&dir).files() {
            std::fs::write(file, "").expect("written");
        }
        let project = Project::open(&dir).expect("the build opens");
        let asked = dir.join("Packs");

        let game = Game::new().project(project);

        assert!(!game.build_packs_into(Some(asked.clone().into_os_string())));
        assert!(!asked.exists());
        assert!(!game.build_packs_into(None));
        let _ = std::fs::remove_dir_all(dir);
    }
}
