//! Preferences management for the editor.
//!
//! Handles saving and loading editor preferences including window size,
//! dock layout, and recent files.

use super::EditorApp;

impl EditorApp {
    /// Saves current preferences to disk.
    ///
    /// Updates window size and dock layout before saving.
    pub(super) fn save_preferences(&mut self) {
        // Update window size from current window
        if let Some(window) = &self.window {
            let size = window.inner_size();
            // Convert physical to logical pixels
            let logical_width = (size.width as f64 / self.scale_factor) as u32;
            let logical_height = (size.height as f64 / self.scale_factor) as u32;
            self.preferences
                .update_window_size(logical_width, logical_height);
        }

        // Sync dock layout from DockContainer to LayoutManager and preferences
        self.sync_dock_layout_to_manager();
        if let Some(preset) = self.layout_manager.current_preset() {
            self.preferences.set_layout_preset(preset);
        } else {
            let layout = self.layout_manager.current_layout().clone();
            self.preferences.set_dock_layout(layout);
        }

        // Save to disk
        if let Err(e) = self.preferences.save() {
            log::error!("Failed to save preferences: {}", e);
        } else {
            log::info!("Preferences saved (including layout)");
        }
    }

    /// Adds a file to the recent files list and saves preferences.
    pub(super) fn add_to_recent_files(&mut self, path: &str) {
        self.preferences.add_recent_file(path);
        // Save immediately so recent files persist even if editor crashes
        if let Err(e) = self.preferences.save() {
            log::warn!("Failed to save preferences after adding recent file: {}", e);
        }
    }
}
