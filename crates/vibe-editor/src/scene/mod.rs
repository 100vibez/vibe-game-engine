//! Scene management module for the editor.
//!
//! This module provides multi-document support for the editor, allowing
//! multiple scenes to be open simultaneously with independent state.
//!
//! # Key Types
//!
//! - [`OpenScene`] - A single open scene with its state (document, selection, history)
//! - [`SceneManager`] - Manages multiple open scenes and tracks the active one
//! - [`TabInfo`] - Information about scene tabs for UI rendering
//!
//! # Example
//!
//! ```ignore
//! use vibe_editor::scene::SceneManager;
//!
//! let mut manager = SceneManager::new();
//!
//! // Create a new untitled scene
//! manager.new_scene();
//!
//! // Open an existing scene
//! manager.open_scene(Path::new("Content/Scenes/Main.vscene"))?;
//!
//! // Switch between scenes
//! manager.set_active(0);
//!
//! // Get tab info for UI
//! let tabs = manager.tab_info();
//! ```

mod file_name;
mod manager;
mod open_scene;
pub mod starter;
mod view_flags;

pub use file_name::{is_scene_file, scene_file_path, SCENE_FILE_ENDING};
pub use manager::{SceneManager, TabInfo};
pub use open_scene::OpenScene;
pub(crate) use open_scene::{display_name, text_of};
pub use view_flags::ViewFlags;
