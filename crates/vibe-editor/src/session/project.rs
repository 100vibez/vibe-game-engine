//! Project operations: open, create, switch, save, and the asset registry of the project.

use std::path::{Path, PathBuf};

use vibe_assets::project::has_project_file;
use vibe_assets::AssetRegistry;

use crate::project::{ProjectError, ProjectState};
use crate::scene::OpenScene;

use super::{EditorSession, NoticeLevel};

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
    /// [`ProjectState::load`]; the session is unchanged then.
    pub fn open_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.editing_for_project()?;
        log::info!("Opening project at: {}", path.display());
        let project = ProjectState::load(path)?;
        self.adopt_project(project, path);
        Ok(())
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
    /// [`ProjectState::load`]. Either is also reported as a notice; the open scenes and the
    /// open project are unchanged then.
    pub fn switch_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.editing_for_project()?;
        log::info!("Switching to project at: {}", path.display());
        let project = ProjectState::load(path).inspect_err(|e| {
            self.notify(NoticeLevel::Error, format!("Failed to open project: {e}"));
        })?;
        self.replace_scenes_with(project, path);
        Ok(())
    }

    /// Creates a project named `name` in a new folder of that name inside `location`, and
    /// opens it in place of the open scenes, as [`EditorSession::switch_project`] does.
    ///
    /// Returns the folder of the new project.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::InPlayMode`] in play mode, [`ProjectError::GameRunning`] while a
    /// program of the game runs, [`ProjectError::InvalidPath`] with
    /// the reason of
    /// [`EditorSession::new_project_folder`] when the name or the location cannot be used,
    /// or the error of [`ProjectState::create`]. Either is also reported as a notice, and the
    /// session is unchanged then.
    pub fn create_project(&mut self, location: &Path, name: &str) -> Result<PathBuf, ProjectError> {
        self.editing_for_project()?;
        let result = Self::new_project_folder(location, name)
            .map_err(ProjectError::InvalidPath)
            .and_then(|root| ProjectState::create(&root, name.trim()).map(|p| (root, p)));
        let (root, project) = result.inspect_err(|e| {
            self.notify(NoticeLevel::Error, format!("Failed to create project: {e}"));
        })?;
        self.notify(
            NoticeLevel::Info,
            format!("Created project '{}' at {}", project.name(), root.display()),
        );
        self.replace_scenes_with(project, &root);
        Ok(root)
    }

    /// Refuses to open or create a project in play mode, with a notice.
    fn editing_for_project(&mut self) -> Result<(), ProjectError> {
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
    /// folder; or the project folder is a file or holds a project already.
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
        Ok(root)
    }

    /// Closes every open scene, then makes `project` the open project. The scenes of the
    /// project that was open are remembered first.
    fn replace_scenes_with(&mut self, project: ProjectState, path: &Path) {
        self.remember_open_scenes();
        let closed_scenes = self.scenes.close_all();
        for path in closed_scenes.iter().filter_map(|scene| scene.path()) {
            super::autosave::remove_copy(path);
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
    fn adopt_project(&mut self, project: ProjectState, path: &Path) {
        let name = project.name().to_string();

        self.recent_projects
            .add_project(name.clone(), path.to_path_buf());
        self.save_recent_projects();

        self.preferences.project.last_project_path = Some(path.to_path_buf());
        if let Err(e) = self.save_preferences() {
            log::warn!("Failed to save preferences after opening project: {e}");
        }

        let default_scene = project.default_scene_path();
        self.project = Some(project);
        self.read_render_choices();
        self.remembered_scenes = None;
        self.initialize_asset_registry();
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
        let cache_path = project.paths.asset_db_dir.join(REGISTRY_CACHE_FILE);
        let mut registry = load_cached_registry(&cache_path);

        for content_dir in &project.paths.content_dirs {
            if !content_dir.exists() {
                log::warn!(
                    "Content directory does not exist: {}",
                    content_dir.display()
                );
                continue;
            }
            log::info!("Scanning content directory: {}", content_dir.display());
            if let Err(e) = registry.scan_directory(content_dir, true) {
                log::error!("Failed to scan directory {}: {e}", content_dir.display());
            }
        }

        let total = registry.len();
        self.asset_registry = Some(registry);
        self.notify(NoticeLevel::Info, format!("Scanned {total} assets"));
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

    /// Saves the project: every changed scene that has a file, the project descriptor and
    /// the asset registry. Scenes without a file are skipped and counted in the notice,
    /// except an untitled scene that holds nothing (see [`EditorSession::unsaved_scenes`]).
    /// The shell asks for their files first.
    ///
    /// Returns `false` when no project is loaded.
    pub fn save_project(&mut self) -> bool {
        let Some(project) = &self.project else {
            self.notify(NoticeLevel::Warn, "No project loaded to save");
            return false;
        };
        let project_name = project.name().to_string();
        let descriptor_result = project.descriptor.save(&project.file);

        let (saved, unsaved) = self.save_dirty_scenes();
        self.remember_open_scenes();

        if let Err(e) = descriptor_result {
            self.notify(
                NoticeLevel::Error,
                format!("Failed to save project settings: {e}"),
            );
        }
        if let Err(e) = self.save_asset_registry() {
            log::warn!("Failed to save asset registry: {e}");
        }

        let mut message = format!("Project '{project_name}' saved");
        if saved > 0 {
            message.push_str(&format!(", {saved} scenes saved"));
        }
        if unsaved > 0 {
            message.push_str(&format!(", {unsaved} scenes need Save As"));
        }
        self.notify(NoticeLevel::Info, message);
        true
    }

    /// Saves every changed scene that has a file. Returns how many were saved and how many
    /// were skipped because they have no file; a blank untitled scene is not counted.
    fn save_dirty_scenes(&mut self) -> (usize, usize) {
        let without_file = self
            .unsaved_scenes()
            .iter()
            .filter(|scene| !scene.has_file)
            .count();
        let mut saved = 0;
        let mut failures = Vec::new();
        let with_file = |scene: &&mut OpenScene| scene.is_dirty() && scene.path().is_some();
        for scene in self.scenes.iter_mut().filter(with_file) {
            match scene.save() {
                Ok(()) => saved += 1,
                Err(e) => failures.push(format!(
                    "Failed to save scene {}: {e}",
                    scene.display_name()
                )),
            }
        }
        for failure in failures {
            self.notify(NoticeLevel::Error, failure);
        }
        (saved, without_file)
    }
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
