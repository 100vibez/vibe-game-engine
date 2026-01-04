//! Layout management for the editor.
//!
//! This module provides:
//! - Panel registry with definitions and factories
//! - Default layout presets
//! - Layout state management

mod default_layouts;
mod layout_manager;
pub mod panel_registry;

pub use default_layouts::{default_layout, wide_viewport_layout, LayoutPreset};
pub use layout_manager::LayoutManager;
pub use panel_registry::{PanelDef, PanelRegistry};
