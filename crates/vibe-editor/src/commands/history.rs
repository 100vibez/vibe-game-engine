//! Command history for undo/redo functionality.
//!
//! This module provides `CommandHistory`, which maintains stacks of executed
//! commands for undo/redo operations with a configurable limit.

use super::Command;
use vibe_scene::SceneDocument;

/// Default maximum number of commands to keep in history.
pub const DEFAULT_HISTORY_LIMIT: usize = 100;

/// Manages undo/redo stacks for reversible commands.
///
/// The history maintains two stacks:
/// - `undo_stack`: Commands that have been executed and can be undone
/// - `redo_stack`: Commands that have been undone and can be redone
///
/// When a new command is executed, the redo stack is cleared since the
/// previous redo path is no longer valid.
///
/// The history has a configurable limit to prevent unbounded memory usage.
/// When the limit is reached, the oldest commands are discarded.
pub struct CommandHistory {
    /// Stack of commands that can be undone.
    undo_stack: Vec<Box<dyn Command>>,
    /// Stack of commands that can be redone.
    redo_stack: Vec<Box<dyn Command>>,
    /// Maximum number of commands to keep in the undo stack.
    limit: usize,
    /// Whether merging is enabled for rapid changes.
    merge_enabled: bool,
}

impl CommandHistory {
    /// Creates a new command history with the specified limit.
    ///
    /// # Arguments
    ///
    /// * `limit` - Maximum number of commands to keep in history
    pub fn new(limit: usize) -> Self {
        Self {
            undo_stack: Vec::with_capacity(limit.min(100)),
            redo_stack: Vec::with_capacity(limit.min(100)),
            limit,
            merge_enabled: true,
        }
    }

    /// Creates a new command history with the default limit.
    pub fn with_default_limit() -> Self {
        Self::new(DEFAULT_HISTORY_LIMIT)
    }

    /// Enables or disables command merging.
    ///
    /// When enabled, compatible commands (like rapid transform changes)
    /// will be merged into a single undoable action.
    pub fn set_merge_enabled(&mut self, enabled: bool) {
        self.merge_enabled = enabled;
    }

    /// Executes a command and adds it to the undo stack.
    ///
    /// The command is executed immediately. If successful, it's added to
    /// the undo stack and the redo stack is cleared.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to execute
    /// * `scene` - The scene to execute the command on
    ///
    /// # Returns
    ///
    /// `true` if the command was executed successfully.
    pub fn execute(&mut self, mut command: Box<dyn Command>, scene: &mut SceneDocument) -> bool {
        if !command.execute(scene) {
            return false;
        }

        // Check if we can merge with the last command
        if self.merge_enabled {
            let last = self.undo_stack.last_mut();
            if let Some(last) = last.filter(|last| last.can_merge(command.as_ref())) {
                last.merge(command);
                // Clear redo stack since we modified history
                self.redo_stack.clear();
                return true;
            }
        }

        // Add to undo stack
        self.undo_stack.push(command);

        // Enforce limit
        if self.undo_stack.len() > self.limit {
            self.undo_stack.remove(0);
        }

        // Clear redo stack
        self.redo_stack.clear();

        true
    }

    /// Undoes the last command.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene to undo the command on
    ///
    /// # Returns
    ///
    /// `true` if a command was undone, `false` if the undo stack was empty.
    pub fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(mut command) = self.undo_stack.pop() {
            if command.undo(scene) {
                log::info!("Undo: {}", command.description());
                self.redo_stack.push(command);
                true
            } else {
                // Failed to undo - put it back
                self.undo_stack.push(command);
                false
            }
        } else {
            log::debug!("Nothing to undo");
            false
        }
    }

    /// Redoes the last undone command.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene to redo the command on
    ///
    /// # Returns
    ///
    /// `true` if a command was redone, `false` if the redo stack was empty.
    pub fn redo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(mut command) = self.redo_stack.pop() {
            if command.execute(scene) {
                log::info!("Redo: {}", command.description());
                self.undo_stack.push(command);
                true
            } else {
                // Failed to redo - put it back
                self.redo_stack.push(command);
                false
            }
        } else {
            log::debug!("Nothing to redo");
            false
        }
    }

    /// Clears all command history.
    ///
    /// This should be called when opening a new scene or creating a new scene.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        log::debug!("Command history cleared");
    }

    /// Returns whether there are commands that can be undone.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Returns whether there are commands that can be redone.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Returns the number of commands in the undo stack.
    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    /// Returns the number of commands in the redo stack.
    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    /// Returns the description of the next command to undo, if any.
    pub fn undo_description(&self) -> Option<&str> {
        self.undo_stack.last().map(|cmd| cmd.description())
    }

    /// Returns the description of the next command to redo, if any.
    pub fn redo_description(&self) -> Option<&str> {
        self.redo_stack.last().map(|cmd| cmd.description())
    }

    /// Returns the configured history limit.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Puts the steps of `later`, a history of changes made after the last step of this one,
    /// on top of this history: Undo undoes them first. When `later` has steps, the steps
    /// that this history could redo are dropped, as after a new step, and `later`'s take
    /// their place.
    pub fn append(&mut self, later: CommandHistory) {
        if later.undo_stack.is_empty() && later.redo_stack.is_empty() {
            return;
        }
        self.undo_stack.extend(later.undo_stack);
        let over = self.undo_stack.len().saturating_sub(self.limit);
        self.undo_stack.drain(..over);
        self.redo_stack = later.redo_stack;
    }

    /// Begins a batch operation.
    ///
    /// During a batch, merging is temporarily enabled to combine
    /// rapid changes into a single undo action.
    pub fn begin_batch(&mut self) {
        self.merge_enabled = true;
    }

    /// Ends a batch operation.
    ///
    /// After calling this, subsequent commands will not be merged
    /// with the batch.
    pub fn end_batch(&mut self) {
        self.merge_enabled = false;
    }
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::with_default_limit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CreateEntityCommand;

    #[test]
    fn test_execute_adds_to_undo_stack() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        let cmd = Box::new(CreateEntityCommand::new("Entity1".to_string()));
        assert!(history.execute(cmd, &mut scene));

        assert_eq!(history.undo_count(), 1);
        assert!(history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn test_undo_moves_to_redo_stack() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        let cmd = Box::new(CreateEntityCommand::new("Entity1".to_string()));
        history.execute(cmd, &mut scene);

        assert!(history.undo(&mut scene));

        assert_eq!(history.undo_count(), 0);
        assert_eq!(history.redo_count(), 1);
        assert!(!history.can_undo());
        assert!(history.can_redo());
    }

    #[test]
    fn test_redo_moves_back_to_undo_stack() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        let cmd = Box::new(CreateEntityCommand::new("Entity1".to_string()));
        history.execute(cmd, &mut scene);
        history.undo(&mut scene);

        assert!(history.redo(&mut scene));

        assert_eq!(history.undo_count(), 1);
        assert_eq!(history.redo_count(), 0);
        assert!(history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn test_execute_clears_redo_stack() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        let cmd1 = Box::new(CreateEntityCommand::new("Entity1".to_string()));
        history.execute(cmd1, &mut scene);
        history.undo(&mut scene);

        assert!(history.can_redo());

        // Execute a new command
        let cmd2 = Box::new(CreateEntityCommand::new("Entity2".to_string()));
        history.execute(cmd2, &mut scene);

        // Redo stack should be cleared
        assert!(!history.can_redo());
    }

    #[test]
    fn test_history_limit() {
        let mut history = CommandHistory::new(3);
        let mut scene = SceneDocument::new("Test");

        for i in 0..5 {
            let cmd = Box::new(CreateEntityCommand::new(format!("Entity{i}")));
            history.execute(cmd, &mut scene);
        }

        // Should only keep the last 3 commands
        assert_eq!(history.undo_count(), 3);
    }

    #[test]
    fn test_clear() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        let cmd = Box::new(CreateEntityCommand::new("Entity1".to_string()));
        history.execute(cmd, &mut scene);
        history.undo(&mut scene);

        history.clear();

        assert!(!history.can_undo());
        assert!(!history.can_redo());
        assert_eq!(history.undo_count(), 0);
        assert_eq!(history.redo_count(), 0);
    }

    #[test]
    fn test_undo_description() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        assert!(history.undo_description().is_none());

        let cmd = Box::new(CreateEntityCommand::new("TestEntity".to_string()));
        history.execute(cmd, &mut scene);

        assert!(history.undo_description().is_some());
        assert!(history.undo_description().unwrap().contains("TestEntity"));
    }

    #[test]
    fn test_scene_state_after_undo_redo() {
        let mut history = CommandHistory::new(10);
        let mut scene = SceneDocument::new("Test");

        // Create an entity
        let cmd = Box::new(CreateEntityCommand::new("Player".to_string()));
        history.execute(cmd, &mut scene);

        assert_eq!(scene.entity_count(), 1);

        // Undo
        history.undo(&mut scene);
        assert_eq!(scene.entity_count(), 0);

        // Redo
        history.redo(&mut scene);
        assert_eq!(scene.entity_count(), 1);
    }
}
