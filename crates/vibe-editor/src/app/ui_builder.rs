//! UI construction and layout.
//!
//! This module handles building the editor's UI structure:
//! - Main layout (toolbar, panels, viewport)
//! - Widget creation and configuration
//! - Theme application

/// Extension trait for UI building operations.
pub(crate) trait UiBuilderExt {
    /// Builds the complete editor UI.
    fn build_ui(&mut self);
}

// Note: The actual implementation remains in app.rs for now.
// This trait definition allows for future extraction of the implementation.
