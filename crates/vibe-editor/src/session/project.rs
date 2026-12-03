//! Project operations: open, save, and the asset registry of the project.

use std::path::{Path, PathBuf};

use vibe_assets::AssetRegistry;

use crate::project::{ProjectError, ProjectState};

use super::{EditorSession, NoticeLevel};

/// File name of the registry cache inside the project's asset database directory.
const REGISTRY_CACHE_FILE: &str = "registry.bin";

impl EditorSession {
    /// Opens the project in the directory `path`.
    ///
    /// Records it in the recent projects and in the preferences, scans its assets, and opens
    /// its default scene when that file exists.
    ///
    /// # Errors
    ///
    /// Returns the error of [`ProjectState::load`]; the session is unchanged then.
    pub fn open_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        log::info!("Opening project at: {}", path.display());
        let project = ProjectState::load(path)?;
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
        self.initialize_asset_registry();
        self.notify(NoticeLevel::Info, format!("Opened project: {name}"));

        match default_scene {
            Some(scene) if scene.exists() => {
                log::info!("Loading default scene: {}", scene.display());
                self.open_scene(&scene);
            }
            Some(scene) => log::debug!("Default scene not found at: {}", scene.display()),
            None => {}
        }
        Ok(())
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
    /// the asset registry. Scenes without a file are skipped and counted in the notice.
    ///
    /// Returns `false` when no project is loaded.
    pub fn save_project(&mut self) -> bool {
        let Some(project) = &self.project else {
            self.notify(NoticeLevel::Warn, "No project loaded to save");
            return false;
        };
        let project_name = project.name().to_string();
        let descriptor_path = project.root.join("vibe.project.toml");
        let descriptor_result = project.descriptor.save(&descriptor_path);

        let (saved, unsaved) = self.save_dirty_scenes();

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
    /// were skipped because they have no file.
    fn save_dirty_scenes(&mut self) -> (usize, usize) {
        let mut saved = 0;
        let mut without_file = 0;
        let mut failures = Vec::new();
        for scene in self.scenes.iter_mut().filter(|scene| scene.is_dirty()) {
            if scene.path().is_none() {
                without_file += 1;
                continue;
            }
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
