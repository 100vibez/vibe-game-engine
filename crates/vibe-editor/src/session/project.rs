//! Project operations: open, create, switch, save, and the asset registry of the project.

mod program;

use std::path::{Path, PathBuf};

use vibe_assets::project::{has_project_file, ResolvedPaths};
use vibe_assets::{AssetRegistry, RegistryError};

use crate::project::{ProjectError, ProjectState};
use crate::scene::{starter, OpenScene};

use super::{EditorSession, NoticeLevel};

/// What the start scene of a new project holds (REQ-EDITOR-203).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectTemplate {
    /// No entities, as File > New Empty Scene makes a scene (REQ-EDITOR-098).
    Empty,
    /// A sun, a sky, a camera and a floor, as File > New Scene makes a scene (REQ-EDITOR-097).
    #[default]
    SunAndSky,
}

/// The start scene of a new project, in its first content folder: the value of its
/// `startup.default_scene` (REQ-ASSET-020).
pub const NEW_PROJECT_START_SCENE: &str = "Scenes/Main.vscene";

/// The name of the start scene of a new project.
const START_SCENE_NAME: &str = "Main";

/// Publish the descriptor only once the launcher, settings and scene are ready.
fn create_from_template(
    root: &Path,
    name: &str,
    template: ProjectTemplate,
) -> Result<ProjectState, ProjectError> {
    let mut project = ProjectState::blank(root, name);
    let mut creation = program::Creation::default();
    std::fs::create_dir_all(root)?;
    creation.write_program(&mut project)?;
    let config = &project.paths.config_dir;
    std::fs::create_dir_all(config)?;
    creation.reserve(&vibe_engine::rendering_file(config))?;
    project.create_folders()?;
    project.descriptor.startup.default_scene = Some(NEW_PROJECT_START_SCENE.to_owned());
    let path = project
        .default_scene_path()
        .ok_or_else(|| ProjectError::CreateError("the project has no content folder".to_owned()))?;
    creation.reserve(&path)?;
    let mut scene = match template {
        ProjectTemplate::Empty => OpenScene::new_untitled(START_SCENE_NAME),
        ProjectTemplate::SunAndSky => {
            OpenScene::new_untitled_with(START_SCENE_NAME, starter::add_daylight)
        }
    };
    scene.save_as(&path).map_err(ProjectError::CreateError)?;
    creation.reserve(&project.file)?;
    project.save()?;
    creation.commit();
    Ok(project)
}

/// File name of the registry cache inside the project's asset database directory.
const REGISTRY_CACHE_FILE: &str = "registry.bin";

impl EditorSession {
    /// Opens the project in the directory `path`.
    ///
    /// Records it in the recent projects and in the preferences, scans its assets, and opens
    /// the scenes that were open in it last, or else its default scene when that file
    /// exists. The scenes that are open stay open.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::InPlayMode`] in play mode, [`ProjectError::GameRunning`] while a
    /// program of the game runs, or the error of
    /// [`ProjectState::load`]; the session is unchanged then. When the project takes longer
    /// than [`super::QUIET_TIME`] to read, it goes on opening in the background as a task
    /// (REQ-EDITOR-192): `Ok` then, and a failure is a toast and
    /// [`EditorSession::take_failed_open`].
    pub fn open_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.editing_for_project()?;
        log::info!("Opening project at: {}", path.display());
        self.open_in_background(path, false)
    }

    /// Opens the project in the directory `path` in place of the open scenes.
    ///
    /// When the project loads, every open scene is closed, whatever its changes: the caller
    /// asks the user first (see [`EditorSession::unsaved_scenes`]). Then the project is
    /// opened as by [`EditorSession::open_project`], and a new empty scene is added when it
    /// has no scene to open.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::InPlayMode`] in play mode, [`ProjectError::GameRunning`] while a
    /// program of the game runs, or the error of
    /// [`ProjectState::load`]. Either is also reported as a notice and a toast; the open
    /// scenes and the open project are unchanged then. A project that takes long to read
    /// opens in the background, as for [`EditorSession::open_project`].
    pub fn switch_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.editing_for_project()?;
        log::info!("Switching to project at: {}", path.display());
        self.open_in_background(path, true)
    }

    /// Creates a project named `name` in a new folder of that name inside `location`, and
    /// opens it in place of the open scenes, as [`EditorSession::switch_project`] does, with
    /// the scene of [`ProjectTemplate::SunAndSky`].
    ///
    /// Returns the folder of the new project.
    ///
    /// # Errors
    ///
    /// As [`EditorSession::create_project_from`].
    pub fn create_project(&mut self, location: &Path, name: &str) -> Result<PathBuf, ProjectError> {
        self.create_project_from(location, name, ProjectTemplate::SunAndSky)
    }

    /// Creates a project named `name` in a new folder of that name inside `location`, and
    /// opens it in place of the open scenes, as [`EditorSession::switch_project`] does.
    ///
    /// The project starts with the scene [`NEW_PROJECT_START_SCENE`], made as `template` says
    /// and saved, as its start scene (`startup.default_scene`), so that it plays and builds
    /// without the user saving anything; it opens with that scene (REQ-EDITOR-203).
    ///
    /// Returns the folder of the new project.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::InPlayMode`] in play mode, [`ProjectError::GameRunning`] while a
    /// program of the game runs, [`ProjectError::InvalidPath`] with
    /// the reason of
    /// [`EditorSession::new_project_folder`] when the name or the location cannot be used,
    /// or a creation error for the program or scene. Errors are reported as notices, and the
    /// session is unchanged then.
    pub fn create_project_from(
        &mut self,
        location: &Path,
        name: &str,
        template: ProjectTemplate,
    ) -> Result<PathBuf, ProjectError> {
        self.editing_for_project()?;
        let result = Self::new_project_folder(location, name)
            .map_err(ProjectError::InvalidPath)
            .and_then(|root| {
                let project = create_from_template(&root, name.trim(), template)?;
                Ok((root, project))
            });
        let (root, project) = result.inspect_err(|e| {
            self.notify(NoticeLevel::Error, format!("Failed to create project: {e}"));
        })?;
        self.notify(
            NoticeLevel::Info,
            format!("Created project '{}' at {}", project.name(), root.display()),
        );
        // Where the next project is made; saved with the preferences as the project opens.
        self.preferences.project.projects_folder = Some(location.to_path_buf());
        self.replace_scenes_with(LoadedProject::scan(project), &root);
        Ok(root)
    }

    /// Refuses to open or create a project in play mode, with a notice.
    pub(super) fn editing_for_project(&mut self) -> Result<(), ProjectError> {
        let error = if !self.play_state.is_editing() {
            ProjectError::InPlayMode
        } else if self.game.is_some() {
            ProjectError::GameRunning
        } else {
            return Ok(());
        };
        self.notify(NoticeLevel::Warn, error.to_string());
        Err(error)
    }

    /// The folder in which a project named `name` is created inside `location`.
    ///
    /// # Errors
    ///
    /// Returns a sentence for the user when the project cannot be created there: the name
    /// is empty, contains a path separator or is `.` or `..`; the location is empty or not a
    /// folder; or the project folder is a file, already holds a project or has an entry named `Source`.
    pub fn new_project_folder(location: &Path, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("The project needs a name.".to_string());
        }
        if name.contains(['/', '\\']) || name == "." || name == ".." {
            return Err("A project name cannot contain / or \\, or be . or ..".to_string());
        }
        if location.as_os_str().is_empty() {
            return Err("The project needs a location.".to_string());
        }
        if !location.is_dir() {
            return Err(format!(
                "The location is not a folder: {}",
                location.display()
            ));
        }
        let root = location.join(name);
        if root.is_file() {
            return Err(format!("A file is in the way: {}", root.display()));
        }
        if has_project_file(&root) {
            return Err(format!("A project exists already in {}", root.display()));
        }
        let source = root.join("Source");
        if source.symlink_metadata().is_ok() {
            return Err(format!(
                "Choose a different project folder. {} already exists.",
                source.display()
            ));
        }
        Ok(root)
    }

    /// Closes every open scene, then makes `project` the open project. The scenes of the
    /// project that was open are remembered first. When the project opens no scene, a new
    /// one is made as File > New Scene makes it.
    pub(super) fn replace_scenes_with(&mut self, project: LoadedProject, path: &Path) {
        self.keep_view();
        self.remember_open_scenes();
        let closed_scenes = self.scenes.close_all();
        for path in closed_scenes.iter().filter_map(|scene| scene.path()) {
            self.drop_autosave(path);
        }
        let closed = closed_scenes.len();
        if closed > 0 {
            log::info!("Closed {closed} scenes to open another project");
        }
        self.selected_asset_path = None;
        self.adopt_project(project, path);
        if self.scenes.is_empty() {
            self.new_daylight_scene();
        }
    }

    /// Makes `project`, loaded from `path`, the open project: records it, scans its assets
    /// and opens the scenes that were open in it last (see
    /// [`EditorSession::remember_open_scenes`]), or else its default scene when that file
    /// exists.
    pub(super) fn adopt_project(&mut self, loaded: LoadedProject, path: &Path) {
        let LoadedProject {
            project,
            registry,
            problems,
        } = loaded;
        let name = project.name().to_string();

        self.recent_projects
            .add_project(name.clone(), path.to_path_buf());
        self.save_recent_projects();

        self.preferences.project.last_project_path = Some(path.to_path_buf());
        if let Err(e) = self.save_preferences() {
            log::warn!("Failed to save preferences after opening project: {e}");
        }

        let default_scene = project.default_scene_path();
        self.project_generation += 1;
        self.selected_asset_path = None;
        self.scene_views = super::scene_views::SceneViews::read(&project);
        self.asset_root = super::asset_root::SessionRoot::of(&project.root);
        self.project = Some(project);
        self.read_render_choices();
        self.remembered_scenes = None;
        self.imports.duplicates.leave();
        if !self.importing() {
            self.remove_left_imports();
        }
        let total = registry.len();
        self.asset_registry = Some(registry);
        self.notify(NoticeLevel::Info, format!("Scanned {total} assets"));
        self.tell_asset_problems(&problems);
        self.read_game_component_types();
        self.notify(NoticeLevel::Info, format!("Opened project: {name}"));

        if self.reopen_scenes() > 0 {
            return;
        }
        match default_scene {
            Some(scene) if scene.exists() => {
                log::info!("Loading default scene: {}", scene.display());
                self.open_scene(&scene);
            }
            Some(scene) => log::debug!("Default scene not found at: {}", scene.display()),
            None => {}
        }
    }

    /// Selects the asset at `path` and clears the entity selection: the two are mutually
    /// exclusive.
    pub fn select_asset(&mut self, path: PathBuf) {
        self.clear_selection();
        self.selected_asset_path = Some(path);
    }

    /// The registry cache file of the loaded project.
    fn registry_cache_path(&self) -> Option<PathBuf> {
        self.project
            .as_ref()
            .map(|project| project.paths.asset_db_dir.join(REGISTRY_CACHE_FILE))
    }

    /// Builds the asset registry of the loaded project: the cached registry if there is one,
    /// updated by a scan of every content directory.
    pub fn initialize_asset_registry(&mut self) {
        let Some(project) = &self.project else {
            log::debug!("No project loaded, skipping registry initialization");
            self.asset_registry = None;
            return;
        };
        let (registry, problems) = scan_registry(&project.paths);
        let total = registry.len();
        self.asset_registry = Some(registry);
        self.notify(NoticeLevel::Info, format!("Scanned {total} assets"));
        self.tell_asset_problems(&problems);
    }

    /// Writes what a scan of the content found wrong into the Console, one line for each.
    pub(super) fn tell_asset_problems(&mut self, problems: &[RegistryError]) {
        for problem in problems {
            self.notify(NoticeLevel::Error, format!("Asset identities: {problem}"));
        }
    }

    /// Saves the asset registry to the project's cache. Does nothing without a registry.
    ///
    /// # Errors
    ///
    /// Returns the reason when no project is loaded or the file cannot be written.
    pub fn save_asset_registry(&self) -> Result<(), String> {
        let Some(registry) = &self.asset_registry else {
            return Ok(());
        };
        let Some(cache_path) = self.registry_cache_path() else {
            return Err("No project loaded".to_string());
        };
        if let Some(parent) = cache_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create cache directory: {e}"))?;
        }
        registry
            .save_binary(&cache_path)
            .map_err(|e| format!("Failed to save registry: {e}"))?;
        log::info!(
            "Saved {} assets to registry cache at {}",
            registry.len(),
            cache_path.display()
        );
        Ok(())
    }
}

/// A project read from its folder, with the asset registry of its content.
pub(super) struct LoadedProject {
    pub(super) project: ProjectState,
    pub(super) registry: AssetRegistry,
    /// What the scan of its content found wrong.
    problems: Vec<RegistryError>,
}

impl LoadedProject {
    /// `project` with its registry, read and scanned here.
    pub(super) fn scan(project: ProjectState) -> Self {
        let (registry, problems) = scan_registry(&project.paths);
        Self {
            project,
            registry,
            problems,
        }
    }
}

/// The asset registry of a project with `paths`: the cached registry if there is one,
/// updated by a scan of every content directory, and what the scan found wrong.
fn scan_registry(paths: &ResolvedPaths) -> (AssetRegistry, Vec<RegistryError>) {
    let mut registry = load_cached_registry(&paths.asset_db_dir.join(REGISTRY_CACHE_FILE));
    let (folders, missing): (Vec<_>, Vec<_>) =
        (paths.content_dirs.iter().cloned()).partition(|folder| folder.exists());
    for folder in missing {
        log::warn!("Content directory does not exist: {}", folder.display());
    }
    let problems = registry.scan_folders(&paths.project_root, &folders);
    (registry, problems)
}

/// Loads the cached registry, or an empty one when there is no usable cache.
fn load_cached_registry(cache_path: &Path) -> AssetRegistry {
    if !cache_path.exists() {
        log::info!("No cached registry found, performing full scan");
        return AssetRegistry::new();
    }
    match AssetRegistry::load_binary(cache_path) {
        Ok(cached) => {
            log::info!(
                "Loaded {} cached assets from {}",
                cached.len(),
                cache_path.display()
            );
            cached
        }
        Err(e) => {
            log::warn!("Failed to load cached registry: {e}, performing full scan");
            AssetRegistry::new()
        }
    }
}
