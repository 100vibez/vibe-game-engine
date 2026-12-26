//! Per-scene state for open scenes in the editor.
//!
//! Each open scene maintains its own independent state including document,
//! file path, dirty flag, selection, and undo/redo history.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use uuid::Uuid;
use vibe_scene::SceneDocument;

use super::file_name::scene_name;
use super::ViewFlags;
use crate::commands::{Command, CommandHistory};

/// Global counter for generating unique tab IDs.
static NEXT_TAB_ID: AtomicU64 = AtomicU64::new(1);

/// Generates a unique tab ID.
/// The name that the editor shows for the scene of a file: the name of the file without the
/// ending of a scene file.
pub(crate) fn display_name(path: &Path) -> String {
    let stem = || path.file_stem().and_then(|stem| stem.to_str());
    let name = scene_name(path).or_else(stem);
    name.unwrap_or("Unknown").to_string()
}

/// A scene as the text of its file.
pub(crate) fn text_of(document: &SceneDocument) -> Result<String, String> {
    serde_json::to_string_pretty(document).map_err(|e| format!("Failed to serialize scene: {e}"))
}

fn generate_tab_id() -> u64 {
    NEXT_TAB_ID.fetch_add(1, Ordering::SeqCst)
}

/// An open scene in the editor with all its associated state.
///
/// Each open scene is independent - it has its own selection, undo history,
/// and dirty tracking. This enables proper multi-document editing where
/// changes to one scene don't affect others.
pub struct OpenScene {
    /// The scene document containing all entities and components.
    pub document: SceneDocument,

    /// File path to the scene (None for unsaved/untitled scenes).
    pub path: Option<PathBuf>,

    /// Whether the scene has unsaved changes.
    dirty: bool,

    /// How many times it was changed, so that a save that ends later knows whether the
    /// scene changed while it was written.
    revision: u64,

    /// Currently selected entity IDs in this scene.
    selection: Vec<Uuid>,

    /// Command history for undo/redo operations.
    command_history: CommandHistory,

    /// Display name for the tab (derived from path or "Untitled Scene N").
    display_name: String,

    /// Unique identifier for the tab widget.
    tab_id: u64,

    /// For a scene made in the editor: the number of its entities and its text when it was
    /// made, so that an untitled scene the user has not changed is not offered for saving.
    created_as: Option<(usize, String)>,
    /// What the user hid in the viewport and what it cannot select there. Not saved.
    view_flags: ViewFlags,
    /// Whether the viewport shows the scene in the 2D mode: a view of the user, not a change
    /// of the scene (REQ-EDITOR-148, ADR-0110).
    two_d: bool,
    /// Last views of this tab. The active mode is refreshed before leaving or saving.
    pub(crate) orbit: Option<crate::viewport::OrbitCamera>,
    pub(crate) plane: Option<crate::viewport::OrbitCamera>,
}

impl OpenScene {
    /// Default undo history capacity.
    const DEFAULT_HISTORY_CAPACITY: usize = 100;

    /// Creates a new untitled scene with the given name.
    ///
    /// The scene starts with no file path and is marked as dirty since
    /// it has never been saved.
    pub fn new_untitled(name: impl Into<String>) -> Self {
        Self::new_untitled_with(name, |_| {})
    }

    /// Creates a new untitled scene with the given name, whose first entities `fill` adds.
    ///
    /// Until the user changes it, the scene counts as unchanged: see [`Self::is_as_created`].
    pub fn new_untitled_with(
        name: impl Into<String>,
        fill: impl FnOnce(&mut SceneDocument),
    ) -> Self {
        let name = name.into();
        let mut document = SceneDocument::new(&name);
        fill(&mut document);
        let created_as = serde_json::to_string(&document).ok();
        let created_as = created_as.map(|text| (document.entities.len(), text));
        Self {
            document,
            path: None,
            dirty: true, // New scenes need to be saved
            revision: 0,
            selection: Vec::new(),
            command_history: CommandHistory::new(Self::DEFAULT_HISTORY_CAPACITY),
            display_name: name,
            tab_id: generate_tab_id(),
            created_as,
            view_flags: ViewFlags::default(),
            two_d: false,
            orbit: None,
            plane: None,
        }
    }

    /// Whether the scene was made in the editor, has no file, and is still as it was made:
    /// closing it loses nothing.
    #[must_use]
    pub fn is_as_created(&self) -> bool {
        let Some((count, text)) = &self.created_as else {
            return false;
        };
        // Counting the entities first spares writing the text of a scene that has changed.
        self.path.is_none()
            && self.document.entities.len() == *count
            && serde_json::to_string(&self.document).is_ok_and(|now| now == *text)
    }

    /// Creates an `OpenScene` from a file path.
    ///
    /// Loads the scene document from disk and initializes all state.
    /// The scene starts clean (not dirty) since it matches the file.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();

        // Read and parse the scene file
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("Failed to read scene file: {e}"))?;

        let document: SceneDocument =
            serde_json::from_str(&content).map_err(|e| format!("Failed to parse scene: {e}"))?;

        let display_name = display_name(path);

        Ok(Self {
            document,
            path: Some(path.to_path_buf()),
            dirty: false, // Just loaded, matches file
            revision: 0,
            selection: Vec::new(),
            command_history: CommandHistory::new(Self::DEFAULT_HISTORY_CAPACITY),
            display_name,
            tab_id: generate_tab_id(),
            created_as: None,
            view_flags: ViewFlags::default(),
            two_d: false,
            orbit: None,
            plane: None,
        })
    }

    /// Saves the scene to its current path.
    ///
    /// Returns an error if the scene has no path (use `save_as` instead).
    pub fn save(&mut self) -> Result<(), String> {
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| "Scene has no file path - use save_as".to_string())?;

        self.save_to_path(path.clone())
    }

    /// Saves the scene to a specific path.
    ///
    /// Updates the scene's path and display name after saving.
    pub fn save_as(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref().to_path_buf();
        self.save_to_path(path)
    }

    /// Internal save implementation.
    fn save_to_path(&mut self, path: PathBuf) -> Result<(), String> {
        let content = self.save_text()?;
        std::fs::write(&path, content).map_err(|e| format!("Failed to write scene file: {e}"))?;
        self.saved_as(path, self.revision);
        Ok(())
    }

    /// The text of the scene's file.
    ///
    /// # Errors
    ///
    /// When the scene cannot be written as text.
    pub fn save_text(&self) -> Result<String, String> {
        text_of(&self.document)
    }

    /// Records that the scene as it was at `revision` (see [`Self::revision`]) was written
    /// to `path`: the file becomes its own, its name follows the file, and it has no unsaved
    /// changes unless it changed since.
    pub fn saved_as(&mut self, path: PathBuf, revision: u64) {
        self.dirty = self.dirty && revision != self.revision;
        self.display_name = display_name(&path);
        // Also update the document name to match the file
        self.document.name = self.display_name.clone();
        log::info!("Saved scene: {}", path.display());
        self.path = Some(path);
    }

    /// Records that the file of the scene is `path` now. The scene and its unsaved changes stay
    /// as they are; the name in it follows with the next save.
    pub(crate) fn moved_to(&mut self, path: PathBuf) {
        self.display_name = display_name(&path);
        self.path = Some(path);
    }

    /// A number that grows with each change of the scene (see [`Self::mark_dirty`]).
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    // -------------------------------------------------------------------------
    // Dirty state
    // -------------------------------------------------------------------------

    /// Returns whether the scene has unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the scene as having unsaved changes.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// Marks the scene as clean (no unsaved changes).
    ///
    /// This should only be called after saving.
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    // -------------------------------------------------------------------------
    // Selection
    // -------------------------------------------------------------------------

    /// Returns the current selection.
    #[must_use]
    pub fn selection(&self) -> &[Uuid] {
        &self.selection
    }

    /// Sets the selection to the given entity IDs.
    pub fn set_selection(&mut self, selection: Vec<Uuid>) {
        self.selection = selection;
    }

    /// Clears the selection.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Adds an entity to the selection.
    pub fn add_to_selection(&mut self, entity_id: Uuid) {
        if !self.selection.contains(&entity_id) {
            self.selection.push(entity_id);
        }
    }

    /// Removes an entity from the selection.
    pub fn remove_from_selection(&mut self, entity_id: Uuid) {
        self.selection.retain(|&id| id != entity_id);
    }

    /// Returns whether an entity is selected.
    #[must_use]
    pub fn is_selected(&self, entity_id: Uuid) -> bool {
        self.selection.contains(&entity_id)
    }

    /// What the user hid in the viewport and what it cannot select there.
    #[must_use]
    pub fn view_flags(&self) -> &ViewFlags {
        &self.view_flags
    }

    /// The flags of the view, to change them.
    pub fn view_flags_mut(&mut self) -> &mut ViewFlags {
        &mut self.view_flags
    }

    /// Whether the viewport shows the scene in the 2D mode.
    #[must_use]
    pub fn is_2d(&self) -> bool {
        self.two_d
    }

    /// Shows the scene in the 2D mode, or in 3D. The scene does not change.
    pub fn set_2d(&mut self, on: bool) {
        self.two_d = on;
    }

    // -------------------------------------------------------------------------
    // Command history (undo/redo)
    // -------------------------------------------------------------------------

    /// Returns a reference to the command history.
    #[must_use]
    pub fn command_history(&self) -> &CommandHistory {
        &self.command_history
    }

    /// Returns a mutable reference to the command history.
    pub fn command_history_mut(&mut self) -> &mut CommandHistory {
        &mut self.command_history
    }

    /// Clears the command history.
    pub fn clear_history(&mut self) {
        self.command_history.clear();
    }

    /// Executes a command and adds it to the history.
    ///
    /// Returns true if the command was executed successfully.
    pub fn execute_command(&mut self, command: Box<dyn Command>) -> bool {
        self.command_history.execute(command, &mut self.document)
    }

    /// Undoes the last command.
    ///
    /// Returns true if a command was undone.
    pub fn undo(&mut self) -> bool {
        self.command_history.undo(&mut self.document)
    }

    /// Redoes the last undone command.
    ///
    /// Returns true if a command was redone.
    pub fn redo(&mut self) -> bool {
        self.command_history.redo(&mut self.document)
    }

    /// Returns whether there are commands that can be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.command_history.can_undo()
    }

    /// Returns whether there are commands that can be redone.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.command_history.can_redo()
    }

    // -------------------------------------------------------------------------
    // Display properties
    // -------------------------------------------------------------------------

    /// Returns the display name for this scene (shown in tabs).
    #[must_use]
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// Returns the unique tab ID for this scene.
    #[must_use]
    pub fn tab_id(&self) -> u64 {
        self.tab_id
    }

    /// Returns the file path if the scene has been saved.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns the scene name from the document.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.document.name
    }

    // -------------------------------------------------------------------------
    // Document access
    // -------------------------------------------------------------------------

    /// Returns a reference to the scene document.
    #[must_use]
    pub fn document(&self) -> &SceneDocument {
        &self.document
    }

    /// Returns a mutable reference to the scene document.
    pub fn document_mut(&mut self) -> &mut SceneDocument {
        &mut self.document
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_untitled() {
        let scene = OpenScene::new_untitled("Test Scene");
        assert_eq!(scene.display_name(), "Test Scene");
        assert!(scene.path().is_none());
        assert!(scene.is_dirty()); // New scenes are dirty
        assert!(scene.selection().is_empty());
        assert!(scene.tab_id() > 0);
    }

    #[test]
    fn test_unique_tab_ids() {
        let scene1 = OpenScene::new_untitled("Scene 1");
        let scene2 = OpenScene::new_untitled("Scene 2");
        let scene3 = OpenScene::new_untitled("Scene 3");

        assert_ne!(scene1.tab_id(), scene2.tab_id());
        assert_ne!(scene2.tab_id(), scene3.tab_id());
        assert_ne!(scene1.tab_id(), scene3.tab_id());
    }

    #[test]
    fn test_dirty_state() {
        let mut scene = OpenScene::new_untitled("Test");
        assert!(scene.is_dirty());

        scene.mark_clean();
        assert!(!scene.is_dirty());

        scene.mark_dirty();
        assert!(scene.is_dirty());
    }

    #[test]
    fn test_selection() {
        let mut scene = OpenScene::new_untitled("Test");
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();

        assert!(scene.selection().is_empty());

        scene.set_selection(vec![id1, id2]);
        assert_eq!(scene.selection().len(), 2);
        assert!(scene.is_selected(id1));
        assert!(scene.is_selected(id2));

        scene.remove_from_selection(id1);
        assert!(!scene.is_selected(id1));
        assert!(scene.is_selected(id2));

        scene.clear_selection();
        assert!(scene.selection().is_empty());
    }

    #[test]
    fn test_add_to_selection_no_duplicates() {
        let mut scene = OpenScene::new_untitled("Test");
        let id = Uuid::new_v4();

        scene.add_to_selection(id);
        scene.add_to_selection(id); // Add again

        assert_eq!(scene.selection().len(), 1);
    }
}
