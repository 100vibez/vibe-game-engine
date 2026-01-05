//! Asset Browser panel for the Vibe Editor.
//!
//! Displays project assets in a file/folder tree with search and filtering capabilities.
//! Supports common asset types: .gltf, .glb, .png, .jpg, .vibe (scenes).
//!
//! # Module Structure
//!
//! - `types` - Core types (`AssetType`, `AssetFilter`, `AssetEntry`, events)
//! - `model` - Filesystem scanning, filtering, search logic
//! - `interaction` - Scroll state, hit testing, hover/search state
//! - `tree_view` - Directory tree rendering
//! - `grid_view` - Flat list rendering, header drawing
//! - `events` - Event handling (mouse, keyboard, drag-and-drop)
//! - `browser` - Main `AssetBrowser` widget (composes above modules)

mod browser;
mod events;
mod grid_view;
mod interaction;
mod model;
mod tree_view;
mod types;

#[cfg(test)]
mod tests;

// Re-export all public types
pub use browser::AssetBrowser;
pub use types::{AssetBrowserEvent, AssetType};
