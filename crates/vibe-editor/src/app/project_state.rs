//! Project state management for the editor.
//!
//! This module handles project browser dialog, project loading/opening,
//! and recent projects tracking.

use std::path::Path;

use vibe_assets::AssetRegistry;

use super::project_ops::{ProjectError, ProjectState};
use super::EditorApp;
use crate::dialogs::ProjectBrowserResult;
use crate::panels::asset_browser::AssetBrowser;
use crate::panels::LogLevel;
use crate::preferences::EditorPreferences;

impl EditorApp {
    /// Shows the project browser dialog with the current list of recent projects.
    ///
    /// This updates the dialog with the latest recent projects list before showing it.
    pub fn show_project_browser(&mut self) {
        // Update the dialog with current recent projects
        let projects: Vec<_> = self.recent_projects.projects().to_vec();
        self.project_browser.set_projects(projects);

        // Show the dialog centered on screen
        let screen_size = self.ui.size();
        self.project_browser.show_centered(screen_size);

        log::info!(
            "Showing project browser with {} recent projects",
            self.recent_projects.len()
        );
    }

    /// Opens a project from the given path.
    ///
    /// This loads the project descriptor, sets up the project state, updates
    /// recent projects, and loads the default scene if one is configured.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the project root directory (containing vibe.project.toml)
    ///
    /// # Returns
    ///
    /// `Ok(())` if the project was loaded successfully, or an error if loading failed.
    pub fn open_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        log::info!("Opening project at: {}", path.display());

        // Load the project
        let project = ProjectState::load(path)?;
        let project_name = project.name().to_string();

        // Update recent projects
        self.recent_projects
            .add_project(project_name.clone(), path.to_path_buf());
        self.save_recent_projects();

        // Update preferences with last project path
        self.preferences.project.last_project_path = Some(path.to_path_buf());
        if let Err(e) = self.preferences.save() {
            log::warn!("Failed to save preferences after opening project: {e}");
        }

        // Check for a default scene to load
        let default_scene_path = project.default_scene_path();

        // Store the project state
        self.current_project = Some(project);

        // Initialize asset registry and scan content directories
        self.initialize_asset_registry();

        // Update asset browser to show project content
        self.update_asset_browser_for_project();

        // Update the window title to show project name
        self.update_window_title();

        // Log to console
        self.log_to_console(LogLevel::Info, &format!("Opened project: {project_name}"));

        // Load the default scene if one is configured and exists
        // Uses unified open_scene() to ensure SceneManager and tabs are updated
        if let Some(scene_path) = default_scene_path {
            if scene_path.exists() {
                let scene_path_str = scene_path.to_string_lossy().to_string();
                log::info!("Loading default scene: {scene_path_str}");
                // Use unified open_scene() from scene_ops
                self.open_scene(&scene_path_str);
            } else {
                log::debug!("Default scene not found at: {}", scene_path.display());
            }
        }

        // Update window title again (now includes scene name if loaded)
        self.update_window_title();

        Ok(())
    }

    /// Handles project browser dialog events and results.
    ///
    /// This should be called each frame to process dialog events and take
    /// appropriate action when the user makes a selection.
    pub(crate) fn handle_project_browser_events(&mut self) {
        // Take result if dialog has one
        let result = self.project_browser.take_result();

        match result {
            Some(ProjectBrowserResult::OpenProject(path)) => {
                log::info!("Project browser: opening project at {}", path.display());
                if let Err(e) = self.open_project(&path) {
                    log::error!("Failed to open project: {e}");
                    self.log_to_console(LogLevel::Error, &format!("Failed to open project: {e}"));
                }
            }
            Some(ProjectBrowserResult::CreateNew) => {
                log::info!("Project browser: create new project requested");
                // Hide project browser and show create project dialog
                self.project_browser.hide();
                self.show_create_project_dialog();
            }
            Some(ProjectBrowserResult::BrowseForProject) => {
                log::info!("Project browser: browse for project requested");
                // Hide the browser and show a file dialog to select a project folder
                self.project_browser.hide();
                self.browse_for_project();
            }
            Some(ProjectBrowserResult::Cancelled) => {
                log::debug!("Project browser cancelled");
            }
            None => {
                // No result yet
            }
        }
    }

    /// Handles project browser events for keyboard/mouse input.
    ///
    /// Returns true if the event was consumed by the project browser.
    pub(crate) fn handle_project_browser_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        if !self.project_browser.is_visible() {
            return false;
        }

        let screen_size = self.ui.size();
        let theme = self.ui.theme().clone();
        self.project_browser
            .handle_event(event, screen_size, &theme)
    }

    /// Draws the project browser dialog overlay.
    pub(crate) fn draw_project_browser_dialog(&mut self) {
        use vibe_ui::draw::DrawContext;

        if !self.project_browser.is_visible() {
            return;
        }

        let theme = self.ui.theme().clone();
        let screen_size = self.ui.size();
        let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
        self.project_browser.draw_overlay(&mut ctx, screen_size);
    }

    /// Opens a file dialog to browse for a project folder.
    fn browse_for_project(&mut self) {
        // Use rfd for native file dialog
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select Project Folder")
            .pick_folder()
        {
            log::info!("Selected folder: {}", folder.display());
            if let Err(e) = self.open_project(&folder) {
                log::error!("Failed to open project from folder: {e}");
                self.log_to_console(LogLevel::Error, &format!("Failed to open project: {e}"));
            }
        } else {
            log::debug!("Browse for project cancelled");
        }
    }

    /// Saves the recent projects list to disk.
    pub(crate) fn save_recent_projects(&self) {
        let config_dir = EditorPreferences::preferences_path()
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        let recent_projects_path = config_dir.join(&self.preferences.project.recent_projects_path);

        if let Err(e) = self.recent_projects.save(&recent_projects_path) {
            log::warn!("Failed to save recent projects: {e}");
        }
    }

    /// Returns the currently loaded project, if any.
    #[allow(dead_code)] // Public API for accessing project state
    pub fn current_project(&self) -> Option<&ProjectState> {
        self.current_project.as_ref()
    }

    /// Returns the project name, or None if no project is loaded.
    #[allow(dead_code)] // Public API for accessing project name
    pub fn project_name(&self) -> Option<&str> {
        self.current_project.as_ref().map(ProjectState::name)
    }

    /// Checks if a project is currently loaded.
    #[allow(dead_code)] // Public API for checking project state
    pub fn has_project(&self) -> bool {
        self.current_project.is_some()
    }

    /// Checks if the project browser should be shown on startup.
    ///
    /// This is determined by:
    /// 1. No project path passed via command line
    /// 2. Auto-load last project is disabled OR no last project exists
    #[allow(dead_code)] // Public API for startup behavior queries
    pub fn should_show_project_browser_on_startup(&self) -> bool {
        self.show_project_browser_on_startup
    }

    /// Handles startup logic - checks for auto-load or shows project browser.
    ///
    /// This should be called after the window and render state are initialized.
    pub(crate) fn handle_startup(&mut self) {
        // Check if we should auto-load the last project
        if self.preferences.project.auto_load_last_project {
            if let Some(last_project_path) = &self.preferences.project.last_project_path.clone() {
                if last_project_path.exists() {
                    log::info!("Auto-loading last project: {}", last_project_path.display());
                    if let Err(e) = self.open_project(last_project_path) {
                        log::warn!("Failed to auto-load last project: {e}");
                        // Fall back to showing the project browser
                        self.show_project_browser();
                    }
                    return;
                }
                log::info!("Last project no longer exists, showing browser");
            }
        }

        // Show project browser if we should
        if self.show_project_browser_on_startup {
            self.show_project_browser();
        }
    }

    /// Returns true if the project browser dialog is currently visible.
    #[allow(dead_code)] // Public API for querying dialog state
    pub fn is_project_browser_visible(&self) -> bool {
        self.project_browser.is_visible()
    }

    /// Updates the asset browser root to show the current project's content directory.
    ///
    /// If no project is loaded, clears the asset browser to show an empty state.
    pub(crate) fn update_asset_browser_for_project(&mut self) {
        let Some(browser_handle) = self.asset_browser else {
            return;
        };

        let Some(browser) = self.ui.get_mut::<AssetBrowser>(browser_handle) else {
            return;
        };

        if let Some(project) = &self.current_project {
            // Set root to the project's primary content directory
            if let Some(content_dir) = project.paths.primary_content_dir() {
                log::info!(
                    "Setting asset browser root to project content: {}",
                    content_dir.display()
                );
                browser.set_root_path(content_dir);
            } else {
                // Fallback to project root if no content directories configured
                log::warn!(
                    "No content directory configured, using project root: {}",
                    project.root.display()
                );
                browser.set_root_path(&project.root);
            }
        } else {
            // No project loaded - could show placeholder or empty state
            log::debug!("No project loaded, asset browser will show default path");
        }
    }

    /// Path to the registry cache file within a project.
    const REGISTRY_CACHE_PATH: &'static str = "registry.bin";

    /// Returns the path to the registry cache file for the current project.
    fn registry_cache_path(&self) -> Option<std::path::PathBuf> {
        self.current_project
            .as_ref()
            .map(|p| p.paths.asset_db_dir.join(Self::REGISTRY_CACHE_PATH))
    }

    /// Initializes the asset registry by loading from cache or scanning content directories.
    ///
    /// If a cached registry exists at `.vibe/AssetDb/registry.bin`, it loads that and then
    /// re-scans for any changes. Otherwise, it performs a full scan of all content directories.
    /// Each asset gets a GUID via `VMeta` sidecar files (created if missing).
    pub(crate) fn initialize_asset_registry(&mut self) {
        let Some(project) = &self.current_project else {
            log::debug!("No project loaded, skipping registry initialization");
            self.asset_registry = None;
            return;
        };

        log::info!(
            "Initializing asset registry for project: {}",
            project.name()
        );

        let cache_path = project.paths.asset_db_dir.join(Self::REGISTRY_CACHE_PATH);

        // Try to load from cache first
        let mut registry = if cache_path.exists() {
            match AssetRegistry::load_binary(&cache_path) {
                Ok(cached) => {
                    log::info!(
                        "Loaded {} cached assets from {}",
                        cached.len(),
                        cache_path.display()
                    );
                    cached
                }
                Err(e) => {
                    log::warn!(
                        "Failed to load cached registry: {}, performing full scan",
                        e
                    );
                    AssetRegistry::new()
                }
            }
        } else {
            log::info!("No cached registry found, performing full scan");
            AssetRegistry::new()
        };

        // Scan each content directory (this updates existing entries and adds new ones)
        for content_dir in &project.paths.content_dirs {
            if !content_dir.exists() {
                log::warn!(
                    "Content directory does not exist: {}",
                    content_dir.display()
                );
                continue;
            }

            log::info!("Scanning content directory: {}", content_dir.display());
            let before_count = registry.len();
            match registry.scan_directory(content_dir, true) {
                Ok(()) => {
                    let added = registry.len() - before_count;
                    if added > 0 {
                        log::info!("Found {} new assets in {}", added, content_dir.display());
                    }
                }
                Err(e) => {
                    log::error!("Failed to scan directory {}: {}", content_dir.display(), e);
                }
            }
        }

        let total_assets = registry.len();
        log::info!("Asset registry initialized with {} assets", total_assets);

        // Log to console
        self.log_to_console(LogLevel::Info, &format!("Scanned {} assets", total_assets));

        self.asset_registry = Some(registry);
    }

    /// Saves the asset registry to the project's cache directory.
    ///
    /// The registry is saved to `.vibe/AssetDb/registry.bin`.
    pub fn save_asset_registry(&self) -> Result<(), String> {
        let Some(registry) = &self.asset_registry else {
            return Ok(()); // Nothing to save
        };

        let Some(cache_path) = self.registry_cache_path() else {
            return Err("No project loaded".to_string());
        };

        // Ensure the directory exists
        if let Some(parent) = cache_path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create cache directory: {e}"))?;
            }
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

    /// Returns a reference to the asset registry, if loaded.
    #[allow(dead_code)] // Public API for accessing asset registry
    pub fn asset_registry(&self) -> Option<&AssetRegistry> {
        self.asset_registry.as_ref()
    }

    /// Returns a mutable reference to the asset registry, if loaded.
    #[allow(dead_code)] // Public API for modifying asset registry
    pub fn asset_registry_mut(&mut self) -> Option<&mut AssetRegistry> {
        self.asset_registry.as_mut()
    }

    /// Saves the current project: all open scenes, project settings, and asset registry.
    ///
    /// This performs a complete project save:
    /// 1. Saves all dirty scenes to their file paths (prompts Save As for unsaved scenes)
    /// 2. Saves the project descriptor (vibe.project.toml)
    /// 3. Saves the asset registry cache
    pub fn save_project(&mut self) {
        // Check if we have a project loaded
        let Some(project) = &self.current_project else {
            log::warn!("No project loaded to save");
            self.log_to_console(LogLevel::Warn, "No project loaded to save");
            return;
        };

        let project_name = project.name().to_string();
        log::info!("Saving project: {project_name}");

        let mut saved_count = 0;
        let mut unsaved_count = 0;

        // Save all dirty scenes via SceneManager
        let dirty_scene_indices: Vec<usize> = self
            .scene_manager
            .iter_enumerated()
            .filter(|(_, s)| s.is_dirty())
            .map(|(i, _)| i)
            .collect();

        for index in dirty_scene_indices {
            if let Some(open_scene) = self.scene_manager.get_mut(index) {
                if open_scene.path().is_some() {
                    // Scene has a path - save it
                    match open_scene.save() {
                        Ok(()) => {
                            let name = open_scene.display_name().to_string();
                            log::info!("Saved scene: {name}");
                            saved_count += 1;
                        }
                        Err(e) => {
                            let name = open_scene.display_name().to_string();
                            log::error!("Failed to save scene {name}: {e}");
                            self.log_to_console(
                                LogLevel::Error,
                                &format!("Failed to save scene {name}: {e}"),
                            );
                        }
                    }
                } else {
                    // Scene has no path - needs Save As
                    let name = open_scene.display_name().to_string();
                    log::info!("Scene '{}' has no path, skipping (use Save Scene As)", name);
                    unsaved_count += 1;
                }
            }
        }

        // Save project descriptor
        if let Some(project) = &self.current_project {
            let toml_path = project.root.join("vibe.project.toml");
            match project.descriptor.save(&toml_path) {
                Ok(()) => {
                    log::info!("Saved project descriptor: {}", toml_path.display());
                }
                Err(e) => {
                    log::error!("Failed to save project descriptor: {e}");
                    self.log_to_console(
                        LogLevel::Error,
                        &format!("Failed to save project settings: {e}"),
                    );
                }
            }
        }

        // Save asset registry
        if let Err(e) = self.save_asset_registry() {
            log::warn!("Failed to save asset registry: {e}");
        }

        // Update window title (clears dirty indicators)
        self.update_window_title();

        // Refresh asset browser to show any newly saved scenes
        self.refresh_asset_browser();

        // Log summary
        let mut msg = format!("Project '{}' saved", project_name);
        if saved_count > 0 {
            msg.push_str(&format!(", {} scenes saved", saved_count));
        }
        if unsaved_count > 0 {
            msg.push_str(&format!(", {} scenes need Save As", unsaved_count));
        }
        log::info!("{msg}");
        self.log_to_console(LogLevel::Info, &msg);
    }
}
