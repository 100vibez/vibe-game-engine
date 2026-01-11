//! Panel registry for the editor.
//!
//! Defines all available panels and their properties.

use std::collections::HashMap;

use vibe_ui::widgets::dock_container::PanelId;

/// Minimum size constraints for a panel.
#[derive(Debug, Clone, Copy)]
pub struct PanelSize {
    /// Minimum width in pixels.
    pub min_width: f32,
    /// Minimum height in pixels.
    pub min_height: f32,
    /// Default width in pixels.
    pub default_width: f32,
    /// Default height in pixels.
    pub default_height: f32,
}

impl Default for PanelSize {
    fn default() -> Self {
        Self {
            min_width: 100.0,
            min_height: 100.0,
            default_width: 250.0,
            default_height: 300.0,
        }
    }
}

impl PanelSize {
    /// Creates a new panel size.
    #[must_use]
    pub fn new(min_width: f32, min_height: f32, default_width: f32, default_height: f32) -> Self {
        Self {
            min_width,
            min_height,
            default_width,
            default_height,
        }
    }
}

/// Definition of a panel type.
#[derive(Debug, Clone)]
pub struct PanelDef {
    /// Unique identifier for this panel type.
    pub id: PanelId,
    /// Display title shown in tab/header.
    pub title: String,
    /// Size constraints.
    pub size: PanelSize,
    /// Whether this panel can be closed.
    pub closable: bool,
    /// Whether this panel is visible in the Window menu.
    pub show_in_menu: bool,
}

impl PanelDef {
    /// Creates a new panel definition.
    #[must_use]
    pub fn new(id: impl Into<PanelId>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            size: PanelSize::default(),
            closable: true,
            show_in_menu: true,
        }
    }

    /// Sets the size constraints.
    #[must_use]
    pub fn with_size(mut self, size: PanelSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether the panel can be closed.
    #[must_use]
    pub fn with_closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Sets whether the panel appears in the Window menu.
    #[must_use]
    pub fn with_show_in_menu(mut self, show: bool) -> Self {
        self.show_in_menu = show;
        self
    }
}

/// Well-known panel IDs used by the editor.
pub mod panels {
    /// Scene hierarchy panel.
    pub const HIERARCHY: &str = "hierarchy";
    /// Asset browser panel.
    pub const ASSETS: &str = "assets";
    /// 3D viewport panel.
    pub const VIEWPORT: &str = "viewport";
    /// Inspector/property panel.
    pub const INSPECTOR: &str = "inspector";
    /// Console/log panel.
    pub const CONSOLE: &str = "console";
}

/// Registry of available panel types.
#[derive(Debug)]
pub struct PanelRegistry {
    /// Panel definitions by ID.
    panels: HashMap<PanelId, PanelDef>,
}

impl PanelRegistry {
    /// Creates a new empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            panels: HashMap::new(),
        }
    }

    /// Creates a registry with default editor panels.
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut registry = Self::new();

        // Scene Hierarchy panel
        registry.register(
            PanelDef::new(panels::HIERARCHY, "Hierarchy")
                .with_size(PanelSize::new(150.0, 100.0, 220.0, 300.0))
                .with_closable(false),
        );

        // Asset Browser panel
        registry.register(
            PanelDef::new(panels::ASSETS, "Assets")
                .with_size(PanelSize::new(150.0, 100.0, 220.0, 250.0))
                .with_closable(true),
        );

        // Viewport panel
        registry.register(
            PanelDef::new(panels::VIEWPORT, "Viewport")
                .with_size(PanelSize::new(200.0, 200.0, 800.0, 600.0))
                .with_closable(false)
                .with_show_in_menu(false),
        );

        // Inspector panel
        registry.register(
            PanelDef::new(panels::INSPECTOR, "Inspector")
                .with_size(PanelSize::new(200.0, 100.0, 280.0, 400.0))
                .with_closable(true),
        );

        // Console panel
        registry.register(
            PanelDef::new(panels::CONSOLE, "Console")
                .with_size(PanelSize::new(200.0, 80.0, 400.0, 150.0))
                .with_closable(true),
        );

        registry
    }

    /// Registers a panel definition.
    pub fn register(&mut self, def: PanelDef) {
        self.panels.insert(def.id.clone(), def);
    }

    /// Gets a panel definition by ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&PanelDef> {
        self.panels.get(id)
    }

    /// Returns all registered panel definitions.
    pub fn all(&self) -> impl Iterator<Item = &PanelDef> {
        self.panels.values()
    }

    /// Returns panel definitions that should appear in the Window menu.
    pub fn menu_panels(&self) -> impl Iterator<Item = &PanelDef> {
        self.panels.values().filter(|p| p.show_in_menu)
    }

    /// Returns the title for a panel ID.
    #[must_use]
    pub fn title<'a>(&'a self, id: &'a str) -> &'a str {
        self.panels.get(id).map_or(id, |p| p.title.as_str())
    }
}

impl Default for PanelRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_def_creation() {
        let def = PanelDef::new("test", "Test Panel");
        assert_eq!(def.id, "test");
        assert_eq!(def.title, "Test Panel");
        assert!(def.closable);
        assert!(def.show_in_menu);
    }

    #[test]
    fn panel_def_builder() {
        let def = PanelDef::new("test", "Test")
            .with_closable(false)
            .with_show_in_menu(false);
        assert!(!def.closable);
        assert!(!def.show_in_menu);
    }

    #[test]
    fn registry_with_defaults() {
        let registry = PanelRegistry::with_defaults();
        assert!(registry.get(panels::HIERARCHY).is_some());
        assert!(registry.get(panels::VIEWPORT).is_some());
        assert!(registry.get(panels::INSPECTOR).is_some());
        assert!(registry.get(panels::CONSOLE).is_some());
        assert!(registry.get(panels::ASSETS).is_some());
    }

    #[test]
    fn registry_menu_panels() {
        let registry = PanelRegistry::with_defaults();
        let menu_ids: Vec<_> = registry.menu_panels().map(|p| p.id.as_str()).collect();
        assert!(menu_ids.contains(&panels::HIERARCHY));
        assert!(menu_ids.contains(&panels::CONSOLE));
        // Viewport should NOT be in menu
        assert!(!menu_ids.contains(&panels::VIEWPORT));
    }

    #[test]
    fn registry_title() {
        let registry = PanelRegistry::with_defaults();
        assert_eq!(registry.title(panels::HIERARCHY), "Hierarchy");
        assert_eq!(registry.title("unknown"), "unknown");
    }
}
