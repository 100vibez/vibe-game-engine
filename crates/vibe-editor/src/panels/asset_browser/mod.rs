//! Asset Browser panel for the Vibe Editor.
//!
//! Displays project assets in a file/folder tree with search and filtering capabilities.
//! Supports common asset types: .gltf, .glb, .png, .jpg, .vibe (scenes).
//!
//! # Module Structure
//!
//! - `types` - Core types (AssetType, AssetFilter, AssetEntry, events)
//! - `browser` - AssetBrowser widget implementation

mod browser;
mod types;

// Re-export all public types
pub use browser::AssetBrowser;
pub use types::{
    AssetBrowserEvent, AssetDragState, AssetEntry, AssetFilter, AssetType, FlatAssetEntry,
};
