//! Scene tab synchronization and event handling.
//!
//! This module handles synchronizing the scene tabs widget (`TabControl`) with
//! the `SceneManager` state, and processing tab change/close events.

use vibe_ui::widgets::TabControl;

use super::super::EditorApp;

impl EditorApp {
    /// Synchronizes the scene tabs widget with the `SceneManager` state.
    ///
    /// This method keeps the `TabControl` in sync with open scenes:
    /// - Adds tabs for newly opened scenes
    /// - Removes tabs for closed scenes
    /// - Updates tab titles (with dirty indicator)
    /// - Sets the active tab to match `SceneManager`'s active scene
    ///
    /// Should be called each frame in the render loop.
    pub(crate) fn sync_scene_tabs(&mut self) {
        let Some(tab_handle) = self.scene_tabs else {
            log::trace!("sync_scene_tabs: no tab handle");
            return;
        };

        // Get tab info from scene manager
        let tab_infos = self.scene_manager.tab_info();
        log::trace!("sync_scene_tabs: {} scenes in manager", tab_infos.len());
        let active_index = self.scene_manager.active_index();

        // Get current tabs from TabControl
        let Some(tab_control) = self.ui.get_mut::<TabControl>(tab_handle) else {
            return;
        };

        // Build a map of existing tab IDs for comparison
        let existing_tab_ids: Vec<String> = tab_control.tabs().map(|t| t.id.clone()).collect();
        let scene_tab_ids: Vec<String> = tab_infos.iter().map(|t| t.tab_id.to_string()).collect();

        // Remove tabs that no longer exist in scene manager
        let tabs_to_remove: Vec<String> = existing_tab_ids
            .iter()
            .filter(|id| !scene_tab_ids.contains(id))
            .cloned()
            .collect();

        for id in tabs_to_remove {
            tab_control.remove_tab(&id);
            log::debug!("Removed scene tab: {id}");
        }

        // Add or update tabs from scene manager
        for (i, info) in tab_infos.iter().enumerate() {
            let tab_id = info.tab_id.to_string();

            // Build title with dirty indicator
            let title = if info.dirty {
                format!("{} \u{2022}", info.name) // Unicode bullet for dirty indicator
            } else {
                info.name.clone()
            };

            // Check if tab exists
            if existing_tab_ids.contains(&tab_id) {
                // Update existing tab title if it changed
                if let Some(tab) = tab_control.tab_mut(i) {
                    if tab.title != title {
                        tab.title = title;
                    }
                }
            } else {
                // Add new tab - use a placeholder widget handle (tabs don't need content widgets for this use case)
                // The TabControl is used just for the tab bar, actual content is rendered separately
                let placeholder_handle = vibe_ui::handle::WidgetHandle::new();
                tab_control.add_tab(&tab_id, &title, placeholder_handle, true);
                log::debug!("Added scene tab: {} ({})", info.name, tab_id);
            }
        }

        // Set active tab
        if let Some(active) = active_index {
            // Only update if different to avoid redundant events
            if tab_control.active_tab() != Some(active) {
                tab_control.set_active_tab(active);
            }
        }
    }

    /// Handles events from the scene tabs widget.
    ///
    /// Processes tab change and close events:
    /// - Tab change: switches active scene in `SceneManager`
    /// - Tab close: warns if dirty, closes scene in `SceneManager`
    ///
    /// After any tab change, syncs hierarchy tree and inspector panel.
    /// Should be called each frame in the render loop.
    pub(crate) fn handle_scene_tab_events(&mut self) {
        let Some(tab_handle) = self.scene_tabs else {
            return;
        };

        // Take pending events from TabControl
        let (tab_changed, tab_closed) = {
            let Some(tab_control) = self.ui.get_mut::<TabControl>(tab_handle) else {
                return;
            };

            (
                tab_control.take_tab_changed_event(),
                tab_control.take_tab_closed_event(),
            )
        };

        let mut needs_panel_sync = false;

        // Handle tab changed event
        if let Some(event) = tab_changed {
            log::info!("Scene tab changed to index {}: {}", event.index, event.id);

            // Switch active scene in SceneManager
            if self.scene_manager.set_active(event.index) {
                needs_panel_sync = true;

                // Update window title to reflect active scene
                self.update_window_title();
            }
        }

        // Handle tab closed event
        if let Some(event) = tab_closed {
            log::info!(
                "Scene tab close requested: index={}, id={}",
                event.index,
                event.id
            );

            // Check if scene is dirty before closing
            if let Some(scene) = self.scene_manager.get(event.index) {
                if scene.is_dirty() {
                    log::warn!(
                        "Closing scene '{}' with unsaved changes (save dialog is future work)",
                        scene.display_name()
                    );
                    // TODO: Show save dialog in future phase
                    // For now, just log a warning and proceed with close
                }
            }

            // Close the scene
            if let Some(closed_scene) = self.scene_manager.close_scene(event.index) {
                log::info!("Closed scene: {}", closed_scene.display_name());
                needs_panel_sync = true;

                // Update window title
                self.update_window_title();
            }
        }

        // Sync panels if any tab change occurred
        if needs_panel_sync {
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();
        }
    }
}
