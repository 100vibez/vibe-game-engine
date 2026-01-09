//! Scene file operations for the editor.
//!
//! Handles new, open, save, and autosave operations.

use std::path::Path;
use std::time::Instant;

use uuid::Uuid;

use crate::commands::{
    CreateEntityCommand, DeleteEntityCommand, PasteEntitiesCommand, RenameEntityCommand,
};
use crate::panels::LogLevel;

use super::EditorApp;

impl EditorApp {
    /// Creates a new empty scene using SceneManager.
    ///
    /// The scene is added to the tab bar and becomes active.
    pub(super) fn new_scene(&mut self) {
        // Create new scene via SceneManager
        let scene = self.scene_manager.new_scene();
        let name = scene.display_name().to_string();

        log::info!("Created new scene: {}", name);
        self.log_to_console(LogLevel::Info, &format!("Created new scene: {}", name));

        // Sync hierarchy tree with new scene
        self.sync_hierarchy_tree();
        // Update window title
        self.update_window_title();
    }

    /// Opens a scene from a file path using SceneManager.
    ///
    /// If the scene is already open, it becomes active.
    /// Otherwise, a new tab is created for the scene.
    pub(super) fn open_scene(&mut self, path: &str) {
        let path = Path::new(path);

        match self.scene_manager.open_scene(path) {
            Ok((_, scene)) => {
                let name = scene.display_name().to_string();
                let path_str = path.to_string_lossy();

                let msg = format!("Opened scene: {} ({})", name, path_str);
                log::info!("{}", msg);
                self.log_to_console(LogLevel::Info, &msg);

                // Sync hierarchy tree with new scene
                self.sync_hierarchy_tree();
                // Track recent file
                self.add_to_recent_files(&path_str);
                // Update window title
                self.update_window_title();
            }
            Err(e) => {
                let msg = format!("Failed to open scene: {}", e);
                log::error!("{}", msg);
                self.log_to_console(LogLevel::Error, &msg);
            }
        }
    }

    /// Shows the Open Scene file dialog.
    pub(super) fn show_open_dialog(&mut self) {
        use rfd::FileDialog;

        // Get default directory from project (Content/Scenes)
        let default_dir = self
            .current_project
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

    /// Saves the active scene, showing Save As dialog if no path is set.
    ///
    /// Also saves the asset registry cache as part of the save operation.
    pub(super) fn save_scene(&mut self) {
        // Try SceneManager first
        if let Some(scene) = self.scene_manager.active_scene() {
            if scene.path().is_some() {
                // Save to existing path
                if let Some(scene) = self.scene_manager.active_scene_mut() {
                    match scene.save() {
                        Ok(()) => {
                            let path = scene
                                .path()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let name = scene.display_name().to_string();
                            let msg = format!("Saved scene: {}", name);
                            log::info!("{}", msg);
                            self.log_to_console(LogLevel::Info, &msg);
                            // Track recent file
                            self.add_to_recent_files(&path);
                            // Update window title (clears dirty indicator)
                            self.update_window_title();
                            // Reset autosave timer
                            self.last_autosave_time = Some(Instant::now());
                            // Also save the asset registry cache
                            if let Err(e) = self.save_asset_registry() {
                                log::warn!("Failed to save asset registry: {}", e);
                            }
                            // Refresh asset browser to show the saved scene
                            self.refresh_asset_browser();
                        }
                        Err(e) => {
                            let msg = format!("Failed to save scene: {}", e);
                            log::error!("{}", msg);
                            self.log_to_console(LogLevel::Error, &msg);
                        }
                    }
                }
            } else {
                // No path set, show Save As dialog
                self.show_save_as_dialog();
            }
        } else if self.state.scene_path().is_some() {
            // Fallback to EditorState for backward compatibility
            match self.state.save_scene() {
                Ok(()) => {
                    let path = self.state.scene_path().unwrap_or_default().to_string();
                    let msg = format!("Saved scene: {}", path);
                    log::info!("{}", msg);
                    self.log_to_console(LogLevel::Info, &msg);
                    self.add_to_recent_files(&path);
                    self.update_window_title();
                    self.last_autosave_time = Some(Instant::now());
                    if let Err(e) = self.save_asset_registry() {
                        log::warn!("Failed to save asset registry: {}", e);
                    }
                    // Refresh asset browser to show the saved scene
                    self.refresh_asset_browser();
                }
                Err(e) => {
                    let msg = format!("Failed to save scene: {}", e);
                    log::error!("{}", msg);
                    self.log_to_console(LogLevel::Error, &msg);
                }
            }
        } else {
            // No path set, show Save As dialog
            self.show_save_as_dialog();
        }
    }

    /// Shows the Save As file dialog.
    pub(super) fn show_save_as_dialog(&mut self) {
        use rfd::FileDialog;

        // Check if we have a scene to save (prefer SceneManager)
        let has_scene = self.scene_manager.active_scene().is_some() || self.state.scene().is_some();
        if !has_scene {
            self.log_to_console(LogLevel::Warn, "No scene to save");
            return;
        }

        // Get default filename from active scene
        let default_name = self
            .scene_manager
            .active_scene()
            .map(|s| format!("{}.scene.json", s.display_name()))
            .unwrap_or_else(|| "untitled.scene.json".to_string());

        // Get default directory from project (Content/Scenes)
        let default_dir = self.current_project.as_ref().map(|p| {
            let scenes_dir = p.root.join("Content").join("Scenes");
            // Create directory if it doesn't exist
            if !scenes_dir.exists() {
                if let Err(e) = std::fs::create_dir_all(&scenes_dir) {
                    log::warn!("Failed to create Scenes directory: {}", e);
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
            let path_str = path.to_string_lossy().to_string();

            // Try SceneManager first
            if let Some(scene) = self.scene_manager.active_scene_mut() {
                match scene.save_as(&path) {
                    Ok(()) => {
                        let name = scene.display_name().to_string();
                        let msg = format!("Saved scene: {} ({})", name, path_str);
                        log::info!("{}", msg);
                        self.log_to_console(LogLevel::Info, &msg);
                        self.add_to_recent_files(&path_str);
                        self.update_window_title();
                        self.last_autosave_time = Some(Instant::now());
                        if let Err(e) = self.save_asset_registry() {
                            log::warn!("Failed to save asset registry: {}", e);
                        }
                        // Refresh asset browser to show the saved scene
                        self.refresh_asset_browser();
                    }
                    Err(e) => {
                        let msg = format!("Failed to save scene: {}", e);
                        log::error!("{}", msg);
                        self.log_to_console(LogLevel::Error, &msg);
                    }
                }
            } else {
                // Fallback to EditorState
                match self.state.save_scene_as(path_str.clone()) {
                    Ok(()) => {
                        let msg = format!("Saved scene: {}", path_str);
                        log::info!("{}", msg);
                        self.log_to_console(LogLevel::Info, &msg);
                        self.add_to_recent_files(&path_str);
                        self.update_window_title();
                        self.last_autosave_time = Some(Instant::now());
                        if let Err(e) = self.save_asset_registry() {
                            log::warn!("Failed to save asset registry: {}", e);
                        }
                        // Refresh asset browser to show the saved scene
                        self.refresh_asset_browser();
                    }
                    Err(e) => {
                        let msg = format!("Failed to save scene: {}", e);
                        log::error!("{}", msg);
                        self.log_to_console(LogLevel::Error, &msg);
                    }
                }
            }
        }
    }

    /// Checks if autosave should be triggered and saves if needed.
    ///
    /// Autosave conditions:
    /// - Autosave is enabled in preferences
    /// - Scene is dirty (has unsaved changes)
    /// - Scene has a file path (not a new unsaved scene)
    /// - Enough time has passed since last autosave
    pub(super) fn check_autosave(&mut self) {
        // Check if autosave is enabled
        if !self.preferences.auto_save {
            return;
        }

        // Check if scene is dirty
        if !self.state.is_dirty() {
            return;
        }

        // Check if scene has a file path (don't autosave new scenes)
        if self.state.scene_path().is_none() {
            return;
        }

        // Check if enough time has passed
        let now = Instant::now();
        let interval =
            std::time::Duration::from_secs(self.preferences.auto_save_interval_secs as u64);

        let should_save = match self.last_autosave_time {
            Some(last_time) => now.duration_since(last_time) >= interval,
            None => true, // Never saved, save now if dirty
        };

        if should_save {
            match self.state.save_scene() {
                Ok(()) => {
                    self.last_autosave_time = Some(now);
                    let path = self.state.scene_path().unwrap_or_default().to_string();
                    log::info!("Autosaved scene: {}", path);
                    self.log_to_console(LogLevel::Info, &format!("Autosaved: {}", path));
                    self.update_window_title();
                }
                Err(e) => {
                    log::error!("Autosave failed: {}", e);
                    self.log_to_console(LogLevel::Error, &format!("Autosave failed: {}", e));
                }
            }
        }
    }

    /// Deletes the currently selected entities using the command system.
    ///
    /// This creates a `DeleteEntityCommand` for each selected entity and executes
    /// them through the command history, allowing the deletions to be undone.
    pub(super) fn delete_selected_entity(&mut self) {
        // Get all selected entities
        let selection = self.active_selection().to_vec();
        if selection.is_empty() {
            log::debug!("No entity selected to delete");
            return;
        }

        let count = selection.len();
        let mut deleted_count = 0;

        // Delete each selected entity (in reverse order to handle parent-child relationships)
        for entity_id in selection.into_iter().rev() {
            // Get the entity name for the command description
            let entity_name = self
                .state
                .scene()
                .and_then(|s| s.get_entity(entity_id))
                .map(|e| e.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            // Create and execute the delete command
            let command = Box::new(DeleteEntityCommand::new(entity_id, &entity_name));
            if self.execute_command(command) {
                deleted_count += 1;
                log::info!("Deleted entity '{}' ({})", entity_name, entity_id);
            }
        }

        if deleted_count > 0 {
            // Clear selection since the entities are gone
            self.clear_active_selection();
            // Sync UI
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();

            if count > 1 {
                log::info!("Deleted {} entities", deleted_count);
            }
        }
    }

    /// Creates a new empty entity using the command system.
    ///
    /// This creates a `CreateEntityCommand` and executes it through the command
    /// history, allowing the creation to be undone.
    pub(super) fn create_entity(&mut self, name: &str) {
        // Check if we have an active scene
        if self.active_scene().is_none() {
            log::warn!(
                "Cannot create entity: no active scene. Create a new scene first (File > New)"
            );
            return;
        }

        let command = Box::new(CreateEntityCommand::new(name.to_string()));
        if self.execute_command(command) {
            // Sync UI
            self.sync_hierarchy_tree();
            log::info!("Created entity '{}'", name);
        } else {
            log::error!("Failed to execute create entity command");
        }
    }

    /// Renames an entity using the command system.
    ///
    /// This creates a `RenameEntityCommand` and executes it through the command
    /// history, allowing the rename to be undone.
    pub(super) fn rename_entity(&mut self, entity_id: Uuid, old_name: String, new_name: String) {
        if old_name == new_name {
            return; // No change needed
        }

        let command = Box::new(RenameEntityCommand::new(
            entity_id,
            old_name.clone(),
            new_name.clone(),
        ));
        if self.execute_command(command) {
            // Sync UI
            self.sync_hierarchy_tree();
            log::info!("Renamed entity '{}' to '{}'", old_name, new_name);
        }
    }

    /// Copies the currently selected entities to the clipboard.
    pub(super) fn copy_selected_entities(&mut self) {
        let selection = self.active_selection().to_vec();
        if selection.is_empty() {
            log::debug!("No entities selected to copy");
            return;
        }

        // Get entity data for all selected entities
        let Some(scene) = self.active_scene() else {
            log::warn!("No scene to copy from");
            return;
        };

        let entities: Vec<_> = selection
            .iter()
            .filter_map(|&id| scene.get_entity(id).cloned())
            .collect();

        if entities.is_empty() {
            log::warn!("Selected entities not found in scene");
            return;
        }

        // Store in clipboard
        self.context_menu.set_clipboard(entities.clone());

        if entities.len() == 1 {
            log::info!("Copied entity '{}'", entities[0].name);
        } else {
            log::info!("Copied {} entities", entities.len());
        }
    }

    /// Pastes entities from the clipboard.
    ///
    /// Creates new entities with new UUIDs and slightly offset positions.
    pub(super) fn paste_entities(&mut self) {
        if !self.context_menu.has_clipboard() {
            log::debug!("Nothing to paste");
            return;
        }

        let clipboard = self.context_menu.clipboard().to_vec();

        // Create new entities with new UUIDs and offset positions
        let mut new_entities = Vec::new();
        let mut old_to_new_id: std::collections::HashMap<Uuid, Uuid> =
            std::collections::HashMap::new();

        // First pass: create new IDs for all entities
        for entity in &clipboard {
            let new_id = Uuid::new_v4();
            old_to_new_id.insert(entity.id, new_id);
        }

        // Second pass: create new entities with updated IDs and parents
        for entity in clipboard {
            let new_id = old_to_new_id[&entity.id];

            // Update parent reference if it was also copied
            let new_parent = entity
                .parent
                .and_then(|old_parent| old_to_new_id.get(&old_parent).copied());

            // Offset position slightly so the paste is visible
            let mut new_transform = entity.transform;
            new_transform.position.x += 1.0;
            new_transform.position.z += 1.0;

            let new_entity = vibe_scene::EntityData {
                id: new_id,
                name: format!("{} (Copy)", entity.name),
                parent: new_parent,
                transform: new_transform,
                components: entity.components.clone(),
                enabled: entity.enabled,
                tags: entity.tags.clone(),
            };

            new_entities.push(new_entity);
        }

        // Execute paste command
        let command = Box::new(PasteEntitiesCommand::new(new_entities.clone()));
        if self.execute_command(command) {
            // Select the pasted entities
            let new_ids: Vec<Uuid> = new_entities.iter().map(|e| e.id).collect();
            self.set_active_selection(new_ids.clone());

            // Sync UI
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();

            if new_entities.len() == 1 {
                log::info!("Pasted entity '{}'", new_entities[0].name);
            } else {
                log::info!("Pasted {} entities", new_entities.len());
            }
        }
    }
}
