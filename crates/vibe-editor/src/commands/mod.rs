//! Command pattern implementation for undo/redo support.
//!
//! This module provides a command-based approach to scene modifications,
//! allowing all changes to be reversible. Each action is encapsulated
//! in a command that knows how to execute itself and undo itself.
//!
//! # Module Structure
//!
//! - `trait_def` - The `Command` trait definition
//! - `entity` - Entity lifecycle commands (create, delete, rename)
//! - `transform` - Transform modification command
//! - `transform_drag` - The command of one gizmo drag
//! - `component` - Component add/remove commands
//! - `hierarchy` - Hierarchy commands (reparent, paste)
//! - `values` - Command that sets the Enabled flag, transform and components of an entity
//! - `asset` - Asset-related commands
//! - `history` - Command history for undo/redo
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

mod asset;
mod component;
mod entity;
mod hierarchy;
mod history;
mod trait_def;
mod transform;
mod transform_drag;
mod values;

// Re-export the Command trait
pub use trait_def::Command;

// Re-export command history
pub use history::CommandHistory;

// Re-export entity commands
pub use entity::{CreateEntityCommand, DeleteEntityCommand, RenameEntityCommand};

// Re-export transform command
pub use transform::TransformChangeCommand;
pub use transform_drag::TransformDragCommand;

// Re-export hierarchy commands
pub use hierarchy::{PasteEntitiesCommand, ReparentEntityCommand};

// Re-export component commands
#[allow(unused_imports)] // Public API for component manipulation commands
pub use component::{AddComponentCommand, RemoveComponentCommand};

// Re-export the command of the Inspector
pub use values::{EntityValues, SetEntityValuesCommand};

// Re-export asset commands
pub use asset::{AddAssetToSceneCommand, DroppedAssetKind};
