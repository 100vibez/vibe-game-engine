//! Command pattern implementation for undo/redo support.
//!
//! This module provides a command-based approach to scene modifications,
//! allowing all changes to be reversible. Each action is encapsulated
//! in a command that knows how to execute itself and undo itself.
//!
//! # Example
//!
//! ```ignore
//! use vibe_editor::commands::{Command, CommandHistory, CreateEntityCommand};
//!
//! let mut history = CommandHistory::new(100);
//! let cmd = Box::new(CreateEntityCommand::new("New Entity".to_string()));
//! history.execute(cmd, &mut scene);
//!
//! // Undo the creation
//! history.undo(&mut scene);
//!
//! // Redo the creation
//! history.redo(&mut scene);
//! ```

mod history;
mod types;

pub use history::CommandHistory;
pub use types::{
    AddAssetToSceneCommand, AddComponentCommand, Command, CreateEntityCommand,
    DeleteEntityCommand, DroppedAssetKind, PasteEntitiesCommand, RemoveComponentCommand,
    RenameEntityCommand, ReparentEntityCommand, TransformChangeCommand,
};
