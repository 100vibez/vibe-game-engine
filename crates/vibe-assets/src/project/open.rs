//! A project as a game reads it: its folder, its project file and its start scene
//! (REQ-ASSET-019, REQ-ASSET-020, ADR-0023).

use std::path::{Path, PathBuf};

use super::{is_project_file, project_file_in, ProjectDescriptor, ProjectError, ResolvedPaths};
use crate::AssetRoot;

/// A project that a game runs, read from its project file (`<name>.vproject`).
///
/// [`Project::open`] reads the file and writes nothing: a game does not make the folders of
/// the editor. The paths of assets in the scenes of a project are against its folder
/// ([`Project::asset_root`]), as the editor writes them (REQ-SCENE-011). A scene that the
/// project file names is in the first content folder ([`Project::start_scene`]).
///
/// It is a resource, so the systems of a game started on a project can read it.
///
/// ```no_run
/// use std::path::Path;
/// use vibe_assets::project::Project;
///
/// let project = Project::open(Path::new("demo/project")).expect("the project opens");
/// println!("{} starts with {:?}", project.name(), project.start_scene());
/// ```
#[derive(Debug, Clone)]
pub struct Project {
    file: PathBuf,
    descriptor: ProjectDescriptor,
    paths: ResolvedPaths,
}
vibe_core::resource!(Project);

impl Project {
    /// Opens a project: a folder that has one project file, or the project file itself.
    ///
    /// A relative path is made absolute against the working directory, so the paths of the
    /// project do not change when the working directory does later.
    ///
    /// # Errors
    ///
    /// [`ProjectError::NotFound`] with the path when it is neither a project file nor a
    /// folder with one, [`ProjectError::SeveralProjectFiles`] when the folder has more than
    /// one, and the errors of [`ProjectDescriptor::load`] when the file cannot be read.
    pub fn open(path: &Path) -> Result<Self, ProjectError> {
        let path = std::path::absolute(path)?;
        let file = if path.is_file() && is_project_file(&path) {
            path
        } else if path.is_dir() {
            project_file_in(&path)?.ok_or(ProjectError::NotFound(path))?
        } else {
            return Err(ProjectError::NotFound(path));
        };
        let descriptor = ProjectDescriptor::load(&file)?;
        let root = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let paths = ResolvedPaths::from_project(&root, &descriptor.paths);
        Ok(Self {
            file,
            descriptor,
            paths,
        })
    }

    /// The name of the project.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.descriptor.project.name
    }

    /// The folder of the project: the folder that holds the project file.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.paths.project_root
    }

    /// The project file.
    #[must_use]
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// What the project file says.
    #[must_use]
    pub fn descriptor(&self) -> &ProjectDescriptor {
        &self.descriptor
    }

    /// The folders of the project, absolute.
    #[must_use]
    pub fn paths(&self) -> &ResolvedPaths {
        &self.paths
    }

    /// The asset root of a game on this project: the folder of the project.
    #[must_use]
    pub fn asset_root(&self) -> AssetRoot {
        AssetRoot::new(self.root())
    }

    /// The file of a scene that is named by its path in the first content folder, such as
    /// `Scenes/Level2.vscene`. `None` when the project has no content folder.
    #[must_use]
    pub fn scene_file(&self, path: &str) -> Option<PathBuf> {
        self.paths.content_file(path)
    }

    /// The file of the start scene, see [`start_scene_file`].
    #[must_use]
    pub fn start_scene(&self) -> Option<PathBuf> {
        start_scene_file(&self.descriptor, &self.paths)
    }
}

/// The file of the scene that a project starts with: `startup.default_scene` of the project
/// file, in the first content folder. The editor opens this file and a game runs it.
///
/// `None` when the project file names no start scene, or the project has no content folder.
/// An absolute path is given as it is.
#[must_use]
pub fn start_scene_file(descriptor: &ProjectDescriptor, paths: &ResolvedPaths) -> Option<PathBuf> {
    let scene = descriptor.startup.default_scene.as_deref()?;
    paths.content_file(scene)
}
