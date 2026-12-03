//! Project state management for the editor.
//!
//! This module handles project browser dialog, project loading/opening,
//! and recent projects tracking.

use std::path::Path;

use super::EditorApp;
use crate::dialogs::ProjectBrowserResult;
use crate::panels::asset_browser::AssetBrowser;
use crate::panels::LogLevel;
use crate::project::{ProjectError, ProjectState};

impl EditorApp {
    /// Shows the project browser dialog with the current list of recent projects.
    ///
    /// This updates the dialog with the latest recent projects list before showing it.
    pub fn show_project_browser(&mut self) {
        // Update the dialog with current recent projects
        let projects: Vec<_> = self.session.recent_projects.projects().to_vec();
        self.project_browser.set_projects(projects);

        // Show the dialog centered on screen
        let screen_size = self.ui.size();
        self.project_browser.show_centered(screen_size);

        log::info!(
            "Showing project browser with {} recent projects",
            self.session.recent_projects.len()
        );
    }

    /// Opens the project in the directory `path` and shows it.
    ///
    /// # Errors
    ///
    /// Returns the error of [`crate::session::EditorSession::open_project`].
    pub fn open_project(&mut self, path: &Path) -> Result<(), ProjectError> {
        let result = self.session.open_project(path);
        self.flush_notices();
        result?;
        self.update_asset_browser_for_project();
        self.sync_hierarchy_tree();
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

    /// Returns the currently loaded project, if any.
    #[allow(dead_code)] // Public API for accessing project state
    pub fn current_project(&self) -> Option<&ProjectState> {
        self.session.project.as_ref()
    }

    /// Returns the project name, or None if no project is loaded.
    #[allow(dead_code)] // Public API for accessing project name
    pub fn project_name(&self) -> Option<&str> {
        self.session.project.as_ref().map(ProjectState::name)
    }

    /// Checks if a project is currently loaded.
    #[allow(dead_code)] // Public API for checking project state
    pub fn has_project(&self) -> bool {
        self.session.project.is_some()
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
        if self.session.preferences.project.auto_load_last_project {
            if let Some(last_project_path) =
                &self.session.preferences.project.last_project_path.clone()
            {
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

        if let Some(project) = &self.session.project {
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

    /// Saves the project: changed scenes, project settings and the asset registry.
    pub fn save_project(&mut self) {
        let saved = self.session.save_project();
        self.flush_notices();
        if saved {
            // Clears the dirty indicators and lists newly saved scenes.
            self.update_window_title();
            self.refresh_asset_browser();
        }
    }
}
