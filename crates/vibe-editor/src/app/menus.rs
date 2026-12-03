//! Menu bar event handling for the editor.
//!
//! Handles File, Edit, Window, and Help menu actions.

use vibe_ui::widgets::menu::MenuBar;

use crate::layout::LayoutPreset;
use crate::panels::LogLevel;

use super::EditorApp;

impl EditorApp {
    /// Handles events from the application menu bar.
    pub(super) fn handle_menu_bar_events(&mut self) {
        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        // Take events from the menu bar
        let events = if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
            menu_bar.take_events()
        } else {
            return;
        };

        for event in events {
            let item_id = &event.item_id;
            log::debug!("Menu item selected: {item_id}");
            self.handle_menu_action(&event.item_id);
        }
    }

    /// Updates the Edit menu items based on undo/redo availability.
    pub(super) fn update_edit_menu_state(&mut self) {
        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        let can_undo = self.can_undo();
        let can_redo = self.can_redo();

        if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
            // Edit menu is at index 1 (File=0, Edit=1, Window=2, Help=3)
            if let Some((_, edit_menu)) = menu_bar.menus_mut().get_mut(1) {
                for item in edit_menu.items_mut() {
                    match item.id.as_str() {
                        "edit.undo" => item.enabled = can_undo,
                        "edit.redo" => item.enabled = can_redo,
                        _ => {}
                    }
                }
            }
        }
    }

    /// Handles a menu action by ID.
    pub(super) fn handle_menu_action(&mut self, item_id: &str) {
        match item_id {
            // File menu - Project operations
            "file.new_project" => self.show_create_project_dialog(),
            "file.open_project" => self.show_open_project_dialog(),
            "file.save_project" => self.save_project(),

            // File menu - Scene operations
            "file.new" => {
                let screen_size = self.ui.size();
                if self.request_new_scene_with_save_check(screen_size) {
                    self.new_scene();
                }
            }
            "file.open" => self.show_open_dialog(),
            "file.save" => self.save_scene(),
            "file.save_as" => self.show_save_as_dialog(),
            "file.exit" => {
                // Save preferences and check for unsaved changes
                self.save_preferences();
                let screen_size = self.ui.size();
                if self.request_exit_with_save_check(screen_size) {
                    self.exit_requested = true;
                    log::info!("Exit requested via menu");
                }
            }

            // Edit menu
            "edit.undo" => {
                if self.undo() {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                }
            }
            "edit.redo" => {
                if self.redo() {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                }
            }
            "edit.copy" => self.copy_selected_entities(),
            "edit.paste" => self.paste_entities(),
            "edit.duplicate" => {
                // Duplicate is copy + paste
                self.copy_selected_entities();
                self.paste_entities();
            }
            "edit.delete" => self.delete_selected_entity(),
            "edit.select_all" => {
                // Select all entities in scene
                if let Some(scene) = self.active_scene() {
                    let all_ids: Vec<_> = scene.entities.iter().map(|e| e.id).collect();
                    self.set_active_selection(all_ids);
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                    log::info!("Selected all entities");
                }
            }

            // Create submenu
            "edit.create.empty" => {
                self.create_entity("New Entity");
                self.sync_hierarchy_tree();
            }
            "edit.create.cube" => {
                self.create_entity("Cube");
                self.sync_hierarchy_tree();
            }
            "edit.create.sphere" => {
                self.create_entity("Sphere");
                self.sync_hierarchy_tree();
            }
            "edit.create.plane" => {
                self.create_entity("Plane");
                self.sync_hierarchy_tree();
            }

            // Window menu
            "window.console" => self.toggle_console(),
            "window.inspector" => log::info!("Toggle Inspector not implemented yet"),
            "window.hierarchy" => log::info!("Toggle Hierarchy not implemented yet"),
            "window.assets" => log::info!("Toggle Asset Browser not implemented yet"),
            "window.reset" => {
                self.layout_manager.reset_to_default();
                self.rebuild_dock_layout();
                self.save_layout_to_preferences();
                log::info!("Layout reset to default");
            }

            // Layout presets
            "window.layout.standard" => {
                self.apply_layout_preset(LayoutPreset::Standard);
            }
            "window.layout.wide" => {
                self.apply_layout_preset(LayoutPreset::WideViewport);
            }
            "window.layout.debug" => {
                self.apply_layout_preset(LayoutPreset::Debug);
            }

            // Help menu
            "help.docs" => {
                let _ = open::that("https://github.com/paxsonsa/vibe-game-engine#readme");
            }
            "help.github" => {
                let _ = open::that("https://github.com/paxsonsa/vibe-game-engine");
            }
            "help.about" => {
                self.log_to_console(
                    LogLevel::Info,
                    "Vibe Editor - A visual scene editor for Vibe Game Engine",
                );
            }

            // Recent files (file.recent.0, file.recent.1, etc.)
            id if id.starts_with("file.recent.") => {
                if let Some(index_str) = id.strip_prefix("file.recent.") {
                    if let Ok(index) = index_str.parse::<usize>() {
                        let recent_files = self.session.preferences.recent_files.get_recent();
                        if let Some(path) = recent_files.get(index) {
                            let path_str = path.to_string_lossy().to_string();
                            self.open_scene(&path_str);
                        }
                    }
                }
            }

            _ => log::warn!("Unknown menu action: {item_id}"),
        }
    }
}
