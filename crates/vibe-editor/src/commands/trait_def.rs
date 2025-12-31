//! Command trait definition.
//!
//! Defines the `Command` trait for reversible scene operations.

use uuid::Uuid;
use vibe_scene::SceneDocument;

/// A reversible command that can be executed and undone.
///
/// Commands capture enough state to both apply a change and reverse it.
/// Each command should be independent and not rely on external state
/// beyond what is passed to execute/undo.
pub trait Command: Send + Sync + 'static {
    /// Returns a human-readable description of this command.
    ///
    /// This is displayed in the UI for undo/redo menu items.
    fn description(&self) -> &str;

    /// Executes the command, applying the change to the scene.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene document to modify
    ///
    /// # Returns
    ///
    /// `true` if the command was executed successfully, `false` otherwise.
    fn execute(&mut self, scene: &mut SceneDocument) -> bool;

    /// Undoes the command, reversing the change.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene document to modify
    ///
    /// # Returns
    ///
    /// `true` if the command was undone successfully, `false` otherwise.
    fn undo(&mut self, scene: &mut SceneDocument) -> bool;

    /// Returns `true` if this command can be merged with another command.
    ///
    /// Merging is useful for batching rapid changes (e.g., dragging transforms).
    fn can_merge(&self, _other: &dyn Command) -> bool {
        false
    }

    /// Merges another command into this one.
    ///
    /// This is called when `can_merge` returns `true`.
    fn merge(&mut self, _other: Box<dyn Command>) {
        // Default implementation does nothing
    }

    /// Returns the entity ID this command affects, if any.
    ///
    /// Used for determining if commands can be merged.
    fn entity_id(&self) -> Option<Uuid> {
        None
    }

    /// Returns this command as an Any reference for downcasting.
    fn as_any(&self) -> &dyn std::any::Any;
}
