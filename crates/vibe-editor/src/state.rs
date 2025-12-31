//! Editor state management.

use uuid::Uuid;
use vibe_scene::SceneDocument;

/// The editor state, managing scenes, selection, and undo history.
pub struct EditorState {
    /// Current scene document.
    scene: Option<SceneDocument>,

    /// Currently selected entity IDs.
    selection: Vec<Uuid>,

    /// Whether the scene has unsaved changes.
    dirty: bool,

    /// Path to the current scene file.
    scene_path: Option<String>,

    /// Undo stack.
    undo_stack: Vec<UndoAction>,

    /// Redo stack.
    redo_stack: Vec<UndoAction>,
}

impl EditorState {
    /// Creates a new editor state.
    pub fn new() -> Self {
        Self {
            scene: None,
            selection: Vec::new(),
            dirty: false,
            scene_path: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Returns a reference to the current scene.
    pub fn scene(&self) -> Option<&SceneDocument> {
        self.scene.as_ref()
    }

    /// Returns a mutable reference to the current scene.
    pub fn scene_mut(&mut self) -> Option<&mut SceneDocument> {
        self.scene.as_mut()
    }

    /// Creates a new empty scene.
    pub fn new_scene(&mut self) {
        self.scene = Some(SceneDocument::new("Untitled Scene"));
        self.selection.clear();
        self.dirty = false;
        self.scene_path = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Opens a scene from a file path.
    pub fn open_scene(&mut self, path: &str) -> Result<(), String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        let scene: SceneDocument = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse scene: {}", e))?;

        self.scene = Some(scene);
        self.selection.clear();
        self.dirty = false;
        self.scene_path = Some(path.to_string());
        self.undo_stack.clear();
        self.redo_stack.clear();

        log::info!("Opened scene: {}", path);
        Ok(())
    }

    /// Saves the current scene.
    pub fn save_scene(&mut self) -> Result<(), String> {
        let path = self.scene_path.as_ref()
            .ok_or("No scene path set")?;

        self.save_scene_as(path.clone())
    }

    /// Saves the scene to a specific path.
    pub fn save_scene_as(&mut self, path: String) -> Result<(), String> {
        let scene = self.scene.as_ref()
            .ok_or("No scene to save")?;

        let content = serde_json::to_string_pretty(scene)
            .map_err(|e| format!("Failed to serialize scene: {}", e))?;

        std::fs::write(&path, content)
            .map_err(|e| format!("Failed to write file: {}", e))?;

        self.scene_path = Some(path.clone());
        self.dirty = false;

        log::info!("Saved scene: {}", path);
        Ok(())
    }

    /// Returns the current selection.
    pub fn selection(&self) -> &[Uuid] {
        &self.selection
    }

    /// Sets the selection.
    pub fn set_selection(&mut self, selection: Vec<Uuid>) {
        self.selection = selection;
    }

    /// Clears the selection.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Returns whether the scene has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the scene as modified.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Returns the scene file path.
    pub fn scene_path(&self) -> Option<&str> {
        self.scene_path.as_deref()
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

/// An undoable action.
#[derive(Debug, Clone)]
pub enum UndoAction {
    /// Entity transform changed.
    TransformChange {
        entity_id: Uuid,
        old_position: [f32; 3],
        old_rotation: [f32; 4],
        old_scale: [f32; 3],
        new_position: [f32; 3],
        new_rotation: [f32; 4],
        new_scale: [f32; 3],
    },

    /// Entity created.
    CreateEntity {
        entity_id: Uuid,
    },

    /// Entity deleted.
    DeleteEntity {
        entity_id: Uuid,
        // Store serialized entity data for undo
        entity_data: String,
    },

    /// Entity renamed.
    RenameEntity {
        entity_id: Uuid,
        old_name: String,
        new_name: String,
    },
}
