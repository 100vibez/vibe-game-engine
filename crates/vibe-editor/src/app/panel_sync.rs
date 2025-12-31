//! Panel state synchronization.
//!
//! This module handles synchronizing state between the editor and UI panels:
//! - Hierarchy tree ↔ scene entities
//! - Inspector ↔ selected entity properties
//! - Status bar ↔ editor state

use uuid::Uuid;
use vibe_ui::widgets::{PropertyEvent, PropertyValue, TreeEvent};

/// Extension trait for panel synchronization operations.
pub(crate) trait PanelSyncExt {
    /// Synchronizes the hierarchy tree with the current scene.
    fn sync_hierarchy_tree(&mut self);

    /// Synchronizes the inspector panel with the selected entity.
    fn sync_inspector_panel(&mut self);

    /// Handles tree selection events.
    fn handle_tree_events(&mut self);

    /// Handles property grid events.
    fn handle_property_events(&mut self);

    /// Handles tool button events from the toolbar.
    fn handle_tool_button_events(&mut self);

    /// Handles console panel events.
    fn handle_console_events(&mut self);

    /// Handles play mode button events.
    fn handle_play_mode_buttons(&mut self);

    /// Updates the status bar with current information.
    fn update_status_bar(&mut self);

    /// Updates play mode UI elements.
    fn update_play_mode_ui(&mut self);
}

// Note: The actual implementation remains in app.rs for now.
// This trait definition allows for future extraction of the implementation.
