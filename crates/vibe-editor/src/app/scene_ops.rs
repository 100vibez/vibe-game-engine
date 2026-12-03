//! Scene actions of the editor window.
//!
//! The operations themselves are in [`crate::session`]; the functions here call them, show
//! the file dialogs and refresh the widgets.

use std::path::Path;
use std::time::Instant;

use uuid::Uuid;

use crate::session::SaveOutcome;

use super::EditorApp;

impl EditorApp {
    /// Creates a new empty scene. It is added to the tab bar and becomes active.
    pub(super) fn new_scene(&mut self) {
        self.session.new_scene();
        self.flush_notices();
        self.sync_hierarchy_tree();
        self.update_window_title();
    }

    /// Opens a scene file, or activates its tab when it is already open.
    pub(super) fn open_scene(&mut self, path: &str) {
        let opened = self.session.open_scene(Path::new(path));
        self.flush_notices();
        if opened {
            self.sync_hierarchy_tree();
            self.update_window_title();
        }
    }

    /// Shows the Open Scene file dialog.
    pub(super) fn show_open_dialog(&mut self) {
        use rfd::FileDialog;

        // Get default directory from project (Content/Scenes)
        let default_dir = self
            .session
            .project
            .as_ref()
            .map(|p| p.root.join("Content").join("Scenes"));

        let mut dialog = FileDialog::new()
            .add_filter("Scene Files", &["json", "scene.json"])
            .add_filter("All Files", &["*"])
            .set_title("Open Scene");

        // Set default directory if project is loaded
        if let Some(ref dir) = default_dir {
            if dir.exists() {
                dialog = dialog.set_directory(dir);
            }
        }

        if let Some(path) = dialog.pick_file() {
            let path_str = path.to_string_lossy().to_string();
            self.open_scene(&path_str);
        }
    }

    /// Saves the active scene, showing the Save As dialog if it has no file yet.
    pub(super) fn save_scene(&mut self) {
        match self.session.save_active_scene(Instant::now()) {
            SaveOutcome::NeedsPath => self.show_save_as_dialog(),
            outcome => self.after_save(outcome),
        }
    }

    /// Shows the result of a save in the console, the title and the asset browser.
    fn after_save(&mut self, outcome: SaveOutcome) {
        self.flush_notices();
        if outcome == SaveOutcome::Saved {
            // Clears the dirty indicator and lists a newly saved scene.
            self.update_window_title();
            self.refresh_asset_browser();
        }
    }

    /// Shows the Save As file dialog.
    pub(super) fn show_save_as_dialog(&mut self) {
        use rfd::FileDialog;

        // Check if we have a scene to save
        if self.session.scenes.active_scene().is_none() {
            self.log_to_console(crate::panels::LogLevel::Warn, "No scene to save");
            return;
        }

        // Get default filename from active scene
        let default_name = self.session.scenes.active_scene().map_or_else(
            || "untitled.scene.json".to_string(),
            |s| format!("{}.scene.json", s.display_name()),
        );

        // Get default directory from project (Content/Scenes)
        let default_dir = self.session.project.as_ref().map(|p| {
            let scenes_dir = p.root.join("Content").join("Scenes");
            // Create directory if it doesn't exist
            if !scenes_dir.exists() {
                if let Err(e) = std::fs::create_dir_all(&scenes_dir) {
                    log::warn!("Failed to create Scenes directory: {e}");
                }
            }
            scenes_dir
        });

        let mut dialog = FileDialog::new()
            .add_filter("Scene Files", &["json"])
            .set_title("Save Scene As")
            .set_file_name(&default_name);

        // Set default directory if project is loaded
        if let Some(dir) = default_dir {
            dialog = dialog.set_directory(&dir);
        }

        if let Some(path) = dialog.save_file() {
            let outcome = self.session.save_active_scene_as(&path, Instant::now());
            self.after_save(outcome);
        }
    }

    /// Autosaves the active scene when it is due.
    pub(super) fn check_autosave(&mut self) {
        let saved = self.session.autosave_if_due(Instant::now());
        self.flush_notices();
        if saved {
            self.update_window_title();
        }
    }

    /// Deletes the selected entities; each deletion can be undone.
    pub(super) fn delete_selected_entity(&mut self) {
        if self.session.delete_selected() > 0 {
            self.update_window_title();
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();
        }
    }

    /// Creates a new empty entity; the creation can be undone.
    pub(super) fn create_entity(&mut self, name: &str) {
        if self.session.create_entity(name) {
            self.update_window_title();
            self.sync_hierarchy_tree();
        }
    }

    /// Renames an entity; the rename can be undone.
    pub(super) fn rename_entity(&mut self, entity_id: Uuid, old_name: String, new_name: String) {
        if self.session.rename_entity(entity_id, old_name, new_name) {
            self.update_window_title();
            self.sync_hierarchy_tree();
        }
    }

    /// Copies the selected entities to the clipboard.
    pub(super) fn copy_selected_entities(&mut self) {
        if self.session.copy_selected() == 0 {
            log::debug!("No entities selected to copy");
        }
    }

    /// Pastes the clipboard as new entities and selects them.
    pub(super) fn paste_entities(&mut self) {
        if self.session.paste() > 0 {
            self.update_window_title();
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();
        }
    }
}
