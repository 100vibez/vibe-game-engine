//! Layout state management for the editor.
//!
//! Handles loading, saving, and switching between layouts.

use vibe_ui::widgets::dock_container::DockLayout;

use super::default_layouts::{default_layout, LayoutPreset};
use super::panel_registry::PanelRegistry;

/// Manages the editor's dock layout state.
#[derive(Debug)]
pub struct LayoutManager {
    /// Current layout.
    current: DockLayout,
    /// Panel registry.
    registry: PanelRegistry,
    /// Current preset (if using a preset).
    current_preset: Option<LayoutPreset>,
    /// Whether the layout has been modified from the preset.
    modified: bool,
}

impl LayoutManager {
    /// Creates a new layout manager with the default layout.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: default_layout(),
            registry: PanelRegistry::with_defaults(),
            current_preset: Some(LayoutPreset::Standard),
            modified: false,
        }
    }

    /// Creates a layout manager with a specific preset.
    #[must_use]
    pub fn with_preset(preset: LayoutPreset) -> Self {
        Self {
            current: preset.create_layout(),
            registry: PanelRegistry::with_defaults(),
            current_preset: Some(preset),
            modified: false,
        }
    }

    /// Creates a layout manager with a custom layout.
    #[must_use]
    pub fn with_layout(layout: DockLayout) -> Self {
        Self {
            current: layout,
            registry: PanelRegistry::with_defaults(),
            current_preset: None,
            modified: false,
        }
    }

    /// Returns a reference to the current layout.
    #[must_use]
    pub fn current_layout(&self) -> &DockLayout {
        &self.current
    }

    /// Returns a mutable reference to the current layout.
    pub fn current_layout_mut(&mut self) -> &mut DockLayout {
        self.modified = true;
        &mut self.current
    }

    /// Returns the panel registry.
    #[must_use]
    pub fn registry(&self) -> &PanelRegistry {
        &self.registry
    }

    /// Returns whether the layout has been modified.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.modified
    }

    /// Returns the current preset, if any.
    #[must_use]
    pub fn current_preset(&self) -> Option<LayoutPreset> {
        if self.modified {
            None
        } else {
            self.current_preset
        }
    }

    /// Applies a layout preset.
    pub fn apply_preset(&mut self, preset: LayoutPreset) {
        self.current = preset.create_layout();
        self.current_preset = Some(preset);
        self.modified = false;
    }

    /// Resets to the default layout.
    pub fn reset_to_default(&mut self) {
        self.apply_preset(LayoutPreset::Standard);
    }

    /// Sets a custom layout.
    pub fn set_layout(&mut self, layout: DockLayout) {
        self.current = layout;
        self.current_preset = None;
        self.modified = false;
    }

    /// Marks the layout as modified.
    pub fn mark_modified(&mut self) {
        self.modified = true;
    }

    /// Clears the modified flag.
    pub fn clear_modified(&mut self) {
        self.modified = false;
    }

    /// Returns the title for a panel ID.
    #[must_use]
    pub fn panel_title<'a>(&'a self, id: &'a str) -> &'a str {
        self.registry.title(id)
    }

    /// Serializes the current layout to JSON.
    #[allow(dead_code)]
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.current)
    }

    /// Deserializes a layout from JSON.
    #[allow(dead_code)]
    pub fn from_json(json: &str) -> Result<DockLayout, serde_json::Error> {
        serde_json::from_str(json)
    }
}

impl Default for LayoutManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_manager_new() {
        let manager = LayoutManager::new();
        assert!(!manager.is_modified());
        assert_eq!(manager.current_preset(), Some(LayoutPreset::Standard));
    }

    #[test]
    fn layout_manager_with_preset() {
        let manager = LayoutManager::with_preset(LayoutPreset::WideViewport);
        assert_eq!(manager.current_preset(), Some(LayoutPreset::WideViewport));
    }

    #[test]
    fn layout_manager_modified() {
        let mut manager = LayoutManager::new();
        assert!(!manager.is_modified());

        let _ = manager.current_layout_mut();
        assert!(manager.is_modified());
        assert_eq!(manager.current_preset(), None);
    }

    #[test]
    fn layout_manager_apply_preset() {
        let mut manager = LayoutManager::new();
        manager.mark_modified();
        assert!(manager.is_modified());

        manager.apply_preset(LayoutPreset::Debug);
        assert!(!manager.is_modified());
        assert_eq!(manager.current_preset(), Some(LayoutPreset::Debug));
    }

    #[test]
    fn layout_manager_reset() {
        let mut manager = LayoutManager::with_preset(LayoutPreset::WideViewport);
        manager.mark_modified();

        manager.reset_to_default();
        assert!(!manager.is_modified());
        assert_eq!(manager.current_preset(), Some(LayoutPreset::Standard));
    }

    #[test]
    fn layout_manager_panel_title() {
        let manager = LayoutManager::new();
        assert_eq!(manager.panel_title("hierarchy"), "Hierarchy");
        assert_eq!(manager.panel_title("unknown"), "unknown");
    }
}
