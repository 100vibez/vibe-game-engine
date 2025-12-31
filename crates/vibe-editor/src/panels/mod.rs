//! Editor panel modules.
//!
//! This module contains the various panel widgets used in the Vibe Editor,
//! including the Asset Browser, Hierarchy, Inspector, Console, and others.

pub mod asset_browser;
pub mod console;
pub mod inspector;

// Re-exports for convenience
pub use asset_browser::{
    AssetBrowser, AssetBrowserEvent, AssetDragState, AssetEntry, AssetFilter, AssetType,
    FlatAssetEntry,
};
pub use console::{ConsolePanel, ConsolePanelEvent, LogLevel, LogMessage};
pub use inspector::{AddComponentPopup, ComponentType, InspectorEvent, InspectorState};
