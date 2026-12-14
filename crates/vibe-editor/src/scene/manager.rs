//! Scene manager for handling multiple open scenes.
//!
//! The `SceneManager` maintains a collection of open scenes and tracks which
//! one is currently active (displayed in the viewport). It provides the
//! core multi-document functionality for the editor.

use std::path::Path;

use vibe_scene::SceneDocument;

use super::OpenScene;

/// Manages multiple open scenes in the editor.
///
/// The `SceneManager` is the central authority for scene state. It tracks
/// all open scenes, which one is active, and provides methods for common
/// operations like creating, opening, closing, and switching scenes.
pub struct SceneManager {
    /// All currently open scenes.
    open_scenes: Vec<OpenScene>,

    /// Index of the active (visible) scene in `open_scenes`.
    /// None if no scenes are open.
    active_index: Option<usize>,

    /// Counter for generating unique untitled scene names.
    untitled_counter: u32,
}

impl SceneManager {
    /// Creates a new empty `SceneManager`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open_scenes: Vec::new(),
            active_index: None,
            untitled_counter: 0,
        }
    }

    // -------------------------------------------------------------------------
    // Scene creation and opening
    // -------------------------------------------------------------------------

    /// Creates a new untitled scene and makes it active.
    ///
    /// Returns a mutable reference to the newly created scene.
    pub fn new_scene(&mut self) -> &mut OpenScene {
        self.new_scene_with(|_| {})
    }

    /// Creates a new untitled scene, whose first entities `fill` adds, and makes it active.
    ///
    /// Returns a mutable reference to the newly created scene.
    pub fn new_scene_with(&mut self, fill: impl FnOnce(&mut SceneDocument)) -> &mut OpenScene {
        let name = self.generate_untitled_name();
        let scene = OpenScene::new_untitled_with(name, fill);

        self.open_scenes.push(scene);
        let index = self.open_scenes.len() - 1;
        self.active_index = Some(index);

        log::info!(
            "Created new scene: {} (tab {})",
            self.open_scenes[index].display_name(),
            self.open_scenes[index].tab_id()
        );

        &mut self.open_scenes[index]
    }

    /// Opens a scene from a file path.
    ///
    /// If the scene is already open, it becomes active instead of opening again.
    /// Returns the index of the scene and a mutable reference to it.
    pub fn open_scene(&mut self, path: &Path) -> Result<(usize, &mut OpenScene), String> {
        // Check if already open
        if let Some(index) = self.find_by_path(path) {
            log::info!("Scene already open, switching to it: {}", path.display());
            self.active_index = Some(index);
            return Ok((index, &mut self.open_scenes[index]));
        }

        // Load the scene
        let scene = OpenScene::from_file(path)?;
        let name = scene.display_name().to_string();

        self.open_scenes.push(scene);
        let index = self.open_scenes.len() - 1;
        self.active_index = Some(index);

        log::info!("Opened scene: {} from {}", name, path.display());

        Ok((index, &mut self.open_scenes[index]))
    }

    /// Generates a unique name for untitled scenes.
    fn generate_untitled_name(&mut self) -> String {
        self.untitled_counter += 1;
        if self.untitled_counter == 1 {
            "Untitled Scene".to_string()
        } else {
            format!("Untitled Scene {}", self.untitled_counter)
        }
    }

    // -------------------------------------------------------------------------
    // Scene closing
    // -------------------------------------------------------------------------

    /// Closes the scene at the given index.
    ///
    /// Returns the closed scene, or None if the index is invalid.
    /// Updates `active_index` appropriately after closing.
    pub fn close_scene(&mut self, index: usize) -> Option<OpenScene> {
        if index >= self.open_scenes.len() {
            return None;
        }

        let scene = self.open_scenes.remove(index);
        log::info!("Closed scene: {}", scene.display_name());

        // Update active index
        if self.open_scenes.is_empty() {
            self.active_index = None;
        } else if let Some(active) = self.active_index {
            if active == index {
                // Closed the active scene - activate the previous or next
                self.active_index = Some(index.min(self.open_scenes.len() - 1));
            } else if active > index {
                // Active scene shifted down
                self.active_index = Some(active - 1);
            }
            // If active < index, no change needed
        }

        Some(scene)
    }

    /// Closes the active scene.
    ///
    /// Returns the closed scene, or None if no scene is active.
    pub fn close_active(&mut self) -> Option<OpenScene> {
        self.active_index.and_then(|i| self.close_scene(i))
    }

    /// Closes all scenes.
    ///
    /// Returns a Vec of all closed scenes (for potential save prompts).
    pub fn close_all(&mut self) -> Vec<OpenScene> {
        self.active_index = None;
        std::mem::take(&mut self.open_scenes)
    }

    // -------------------------------------------------------------------------
    // Active scene management
    // -------------------------------------------------------------------------

    /// Returns a reference to the active scene, if any.
    #[must_use]
    pub fn active_scene(&self) -> Option<&OpenScene> {
        self.active_index.map(|i| &self.open_scenes[i])
    }

    /// Returns a mutable reference to the active scene, if any.
    pub fn active_scene_mut(&mut self) -> Option<&mut OpenScene> {
        self.active_index.map(|i| &mut self.open_scenes[i])
    }

    /// Returns the index of the active scene.
    #[must_use]
    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    /// Sets the active scene by index.
    ///
    /// Returns true if the index was valid and the scene was activated.
    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.open_scenes.len() {
            self.active_index = Some(index);
            log::debug!(
                "Switched to scene: {} (index {})",
                self.open_scenes[index].display_name(),
                index
            );
            true
        } else {
            false
        }
    }

    /// Sets the active scene by tab ID.
    ///
    /// Returns true if a scene with the given tab ID was found and activated.
    pub fn set_active_by_tab_id(&mut self, tab_id: u64) -> bool {
        if let Some(index) = self.find_by_tab_id(tab_id) {
            self.set_active(index)
        } else {
            false
        }
    }

    /// Activates the next scene (wraps around).
    pub fn activate_next(&mut self) {
        if self.open_scenes.is_empty() {
            return;
        }

        let next = match self.active_index {
            Some(i) => (i + 1) % self.open_scenes.len(),
            None => 0,
        };
        self.active_index = Some(next);
    }

    /// Activates the previous scene (wraps around).
    pub fn activate_previous(&mut self) {
        if self.open_scenes.is_empty() {
            return;
        }

        let prev = match self.active_index {
            Some(0) => self.open_scenes.len() - 1,
            Some(i) => i - 1,
            None => self.open_scenes.len() - 1,
        };
        self.active_index = Some(prev);
    }

    // -------------------------------------------------------------------------
    // Query methods
    // -------------------------------------------------------------------------

    /// Returns the number of open scenes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.open_scenes.len()
    }

    /// Returns true if no scenes are open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.open_scenes.is_empty()
    }

    /// Finds a scene by its file path.
    #[must_use]
    pub fn find_by_path(&self, path: &Path) -> Option<usize> {
        self.open_scenes
            .iter()
            .position(|s| s.path().is_some_and(|p| p == path))
    }

    /// Finds a scene by its tab ID.
    #[must_use]
    pub fn find_by_tab_id(&self, tab_id: u64) -> Option<usize> {
        self.open_scenes.iter().position(|s| s.tab_id() == tab_id)
    }

    /// Returns true if any open scene has unsaved changes.
    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        self.open_scenes.iter().any(OpenScene::is_dirty)
    }

    /// Returns a list of all scenes with unsaved changes.
    #[must_use]
    pub fn dirty_scenes(&self) -> Vec<(usize, &OpenScene)> {
        self.open_scenes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_dirty())
            .collect()
    }

    /// Returns a reference to the scene at the given index.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&OpenScene> {
        self.open_scenes.get(index)
    }

    /// Returns a mutable reference to the scene at the given index.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut OpenScene> {
        self.open_scenes.get_mut(index)
    }

    // -------------------------------------------------------------------------
    // Iteration
    // -------------------------------------------------------------------------

    /// Iterates over all open scenes.
    pub fn iter(&self) -> impl Iterator<Item = &OpenScene> {
        self.open_scenes.iter()
    }

    /// Iterates over all open scenes with their indices.
    pub fn iter_enumerated(&self) -> impl Iterator<Item = (usize, &OpenScene)> {
        self.open_scenes.iter().enumerate()
    }

    /// Iterates mutably over all open scenes.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut OpenScene> {
        self.open_scenes.iter_mut()
    }

    // -------------------------------------------------------------------------
    // Tab information (for UI)
    // -------------------------------------------------------------------------

    /// Returns tab information for all open scenes (for rendering the tab bar).
    #[must_use]
    pub fn tab_info(&self) -> Vec<TabInfo> {
        self.open_scenes
            .iter()
            .enumerate()
            .map(|(index, scene)| TabInfo {
                index,
                tab_id: scene.tab_id(),
                name: scene.display_name().to_string(),
                dirty: scene.is_dirty(),
                active: self.active_index == Some(index),
            })
            .collect()
    }
}

impl Default for SceneManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Information about a scene tab for UI rendering.
#[derive(Debug, Clone)]
pub struct TabInfo {
    /// Index of the scene in the manager.
    pub index: usize,
    /// Unique tab identifier.
    pub tab_id: u64,
    /// Display name for the tab.
    pub name: String,
    /// Whether the scene has unsaved changes.
    pub dirty: bool,
    /// Whether this is the active tab.
    pub active: bool,
}

#[cfg(test)]
mod tests;
