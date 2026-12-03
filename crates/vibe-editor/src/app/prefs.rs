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
            self.session
                .preferences
                .update_window_size(logical_width, logical_height);
        }

        // Sync dock layout from DockContainer to LayoutManager and preferences
        self.sync_dock_layout_to_manager();
        if let Some(preset) = self.layout_manager.current_preset() {
            self.session.preferences.set_layout_preset(preset);
        } else {
            let layout = self.layout_manager.current_layout().clone();
            self.session.preferences.set_dock_layout(layout);
        }

        // Save to disk
        if let Err(e) = self.session.save_preferences() {
            log::error!("Failed to save preferences: {e}");
        } else {
            log::info!("Preferences saved (including layout)");
        }
    }
}
