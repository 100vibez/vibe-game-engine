//! A build of a project: the packs beside its project file, the scenes that go into them,
//! and the project that a built program finds beside itself (REQ-ASSET-024 to
//! REQ-ASSET-026, ADR-0034).

use std::path::{Path, PathBuf};

use super::{project_file_in, Project};

/// The file name of the pack of runtime scenes of a build.
pub const SCENE_PACK_FILE: &str = "Scenes.vpack";
/// The file name of the index of [`SCENE_PACK_FILE`].
pub const SCENE_INDEX_FILE: &str = "Scenes.vidx";
/// The file name of the pack of assets of a build.
pub const ASSET_PACK_FILE: &str = "Assets.vpack";
/// The file name of the index of [`ASSET_PACK_FILE`].
pub const ASSET_INDEX_FILE: &str = "Assets.vidx";

/// The ending of the name of a scene file.
const SCENE_FILE_ENDING: &str = "vscene";

/// The four files of the packs of a build, in one folder: the pack of scenes and the pack
/// of assets, each with its index.
///
/// ```
/// use std::path::Path;
/// use vibe_assets::project::ProjectPacks;
///
/// let packs = ProjectPacks::in_folder(Path::new("/games/demo/Build"));
/// assert_eq!(packs.scenes, Path::new("/games/demo/Build/Scenes.vpack"));
/// assert_eq!(packs.asset_index, Path::new("/games/demo/Build/Assets.vidx"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPacks {
    /// The pack of runtime scenes, [`SCENE_PACK_FILE`].
    pub scenes: PathBuf,
    /// Its index, [`SCENE_INDEX_FILE`].
    pub scene_index: PathBuf,
    /// The pack of assets, [`ASSET_PACK_FILE`].
    pub assets: PathBuf,
    /// Its index, [`ASSET_INDEX_FILE`].
    pub asset_index: PathBuf,
}

impl ProjectPacks {
    /// The files of the packs in `folder`, whether they exist or not.
    #[must_use]
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            scenes: folder.join(SCENE_PACK_FILE),
            scene_index: folder.join(SCENE_INDEX_FILE),
            assets: folder.join(ASSET_PACK_FILE),
            asset_index: folder.join(ASSET_INDEX_FILE),
        }
    }

    /// The four files.
    #[must_use]
    pub fn files(&self) -> [&Path; 4] {
        [
            &self.scenes,
            &self.scene_index,
            &self.assets,
            &self.asset_index,
        ]
    }

    /// Whether all four files exist.
    #[must_use]
    pub fn exist(&self) -> bool {
        self.files().iter().all(|file| file.is_file())
    }
}

impl Project {
    /// The packs of a build of this project: the four files of [`ProjectPacks`] in the
    /// folder of the project, when all of them are there. `None` for a project that is
    /// made in the editor, which reads its scenes and assets from its files.
    #[must_use]
    pub fn packs(&self) -> Option<ProjectPacks> {
        let packs = ProjectPacks::in_folder(self.root());
        packs.exist().then_some(packs)
    }

    /// Every scene file in the content folders of the project and in the folders under
    /// them, named by its path against the folder of the project with `/` between the
    /// parts, as a scene names an asset (`Content/Scenes/Main.vscene`), sorted.
    ///
    /// Files and folders whose names begin with a dot are left out, as the autosaved copies
    /// of the editor (`.Main.vscene.autosave`). A content folder that does not exist has no
    /// scene.
    #[must_use]
    pub fn scenes(&self) -> Vec<String> {
        let mut files = Vec::new();
        for folder in &self.paths().content_dirs {
            scene_files_in(folder, &mut files);
        }
        let mut names: Vec<String> = files.iter().filter_map(|f| self.name_of(f)).collect();
        names.sort();
        names.dedup();
        names
    }
}

impl Project {
    /// The name of a file of the project as a pack names it: its path against the folder of
    /// the project with `/` between the parts, as [`Project::scenes`] gives it. `None` for a
    /// file outside the folder.
    #[must_use]
    pub fn name_of(&self, file: &Path) -> Option<String> {
        file.strip_prefix(self.root()).ok().map(name_of)
    }
}

/// The folder of the project that a built program finds beside itself: the folder of
/// `program` when it has one project file. A build has its project file beside the
/// program, so a game that is started without the folder of its project as an argument
/// runs the build that it is in.
#[must_use]
pub fn project_beside(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?;
    let file = project_file_in(folder).ok().flatten()?;
    file.parent().map(Path::to_path_buf)
}

/// [`project_beside`] the program of this process.
#[must_use]
pub fn project_beside_program() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    project_beside(&program)
}

/// Adds the scene files in `folder` and its folders to `files`. A folder that cannot be
/// read adds nothing.
fn scene_files_in(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            scene_files_in(&path, files);
        } else if path.extension().is_some_and(|e| e == SCENE_FILE_ENDING) {
            files.push(path);
        }
    }
}

/// A relative path with `/` between its parts.
fn name_of(path: &Path) -> String {
    let parts = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectDescriptor;

    /// A project `Game` in `dir` with the given files, each with the text `{}`.
    fn project_with(dir: &Path, files: &[&str]) -> Project {
        let mut descriptor = ProjectDescriptor::new("Game");
        descriptor.paths.content_roots = vec!["Content".to_owned(), "More".to_owned()];
        descriptor
            .save(&dir.join("Game.vproject"))
            .expect("the project file is written");
        for file in files {
            let path = dir.join(file);
            let folder = path.parent().expect("a folder");
            std::fs::create_dir_all(folder).expect("the folder is made");
            std::fs::write(&path, "{}").expect("the file is written");
        }
        Project::open(dir).expect("the project opens")
    }

    #[test]
    fn req_asset_024_the_scenes_of_a_project_are_those_of_its_content_folders() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let project = project_with(
            dir.path(),
            &[
                "Content/Scenes/Main.vscene",
                "Content/Scenes/Levels/Two.vscene",
                "Content/Scenes/.Main.vscene.autosave",
                "Content/.hidden/Secret.vscene",
                "Content/Models/box.glb",
                "More/Extra.vscene",
                "Outside.vscene",
                ".vibe/Play/Untitled.vscene",
            ],
        );
        assert_eq!(
            project.scenes(),
            [
                "Content/Scenes/Levels/Two.vscene",
                "Content/Scenes/Main.vscene",
                "More/Extra.vscene",
            ]
        );
    }

    #[test]
    fn req_asset_025_a_project_has_packs_only_with_all_four_files() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let project = project_with(
            dir.path(),
            &[SCENE_PACK_FILE, SCENE_INDEX_FILE, ASSET_PACK_FILE],
        );
        assert_eq!(project.packs(), None);
        std::fs::write(dir.path().join(ASSET_INDEX_FILE), "").expect("written");
        let packs = project.packs().expect("the packs");
        assert_eq!(packs, ProjectPacks::in_folder(project.root()));
    }

    #[test]
    fn req_asset_026_a_program_finds_the_project_beside_it() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let program = dir.path().join("game");
        assert_eq!(project_beside(&program), None);
        project_with(dir.path(), &[]);
        assert_eq!(project_beside(&program), Some(dir.path().to_path_buf()));
        std::fs::write(dir.path().join("Other.vproject"), "").expect("written");
        assert_eq!(project_beside(&program), None, "two project files");
    }
}
