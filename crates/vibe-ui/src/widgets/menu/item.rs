//! Menu item types and actions.
//!
//! This module defines the core data structures for menu items:
//! - `MenuItemKind`: The type of menu item (action, separator, submenu)
//! - `MenuItem`: Individual menu entries
//! - `MenuEvent`: Events emitted when menu items are activated

/// The kind/type of a menu item.
#[derive(Debug, Clone)]
pub enum MenuItemKind {
    /// A clickable action item.
    Action {
        /// Display label for the item.
        label: String,
        /// Optional keyboard shortcut display (e.g., "Ctrl+S").
        shortcut: Option<String>,
    },
    /// A visual separator between groups of items.
    Separator,
    /// A submenu that opens another menu.
    Submenu {
        /// Display label for the submenu.
        label: String,
        /// Nested menu items.
        items: Vec<MenuItem>,
    },
}

/// A single item in a menu.
#[derive(Debug, Clone)]
pub struct MenuItem {
    /// Unique identifier for this menu item.
    pub id: String,
    /// The kind of menu item (action, separator, submenu).
    pub kind: MenuItemKind,
    /// Whether this item can be interacted with.
    pub enabled: bool,
    /// Whether this item is checked (for toggle items).
    pub checked: bool,
}

impl MenuItem {
    /// Creates a new action menu item.
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: MenuItemKind::Action {
                label: label.into(),
                shortcut: None,
            },
            enabled: true,
            checked: false,
        }
    }

    /// Creates a new action menu item with a keyboard shortcut.
    pub fn action_with_shortcut(
        id: impl Into<String>,
        label: impl Into<String>,
        shortcut: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            kind: MenuItemKind::Action {
                label: label.into(),
                shortcut: Some(shortcut.into()),
            },
            enabled: true,
            checked: false,
        }
    }

    /// Creates a separator menu item.
    #[must_use]
    pub fn separator() -> Self {
        Self {
            id: String::new(),
            kind: MenuItemKind::Separator,
            enabled: true,
            checked: false,
        }
    }

    /// Creates a submenu item.
    pub fn submenu(id: impl Into<String>, label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            id: id.into(),
            kind: MenuItemKind::Submenu {
                label: label.into(),
                items,
            },
            enabled: true,
            checked: false,
        }
    }

    /// Sets whether this item is enabled.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets whether this item is checked.
    #[must_use]
    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Returns the display label for this item.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        match &self.kind {
            MenuItemKind::Action { label, .. } => Some(label),
            MenuItemKind::Submenu { label, .. } => Some(label),
            MenuItemKind::Separator => None,
        }
    }

    /// Returns the shortcut string if this is an action item.
    #[must_use]
    pub fn shortcut(&self) -> Option<&str> {
        match &self.kind {
            MenuItemKind::Action { shortcut, .. } => shortcut.as_deref(),
            _ => None,
        }
    }

    /// Returns `true` if this is a separator.
    #[must_use]
    pub fn is_separator(&self) -> bool {
        matches!(self.kind, MenuItemKind::Separator)
    }

    /// Returns `true` if this is a submenu.
    #[must_use]
    pub fn is_submenu(&self) -> bool {
        matches!(self.kind, MenuItemKind::Submenu { .. })
    }

    /// Returns the submenu items if this is a submenu.
    #[must_use]
    pub fn submenu_items(&self) -> Option<&[MenuItem]> {
        match &self.kind {
            MenuItemKind::Submenu { items, .. } => Some(items),
            _ => None,
        }
    }
}

/// Event emitted when a menu item is activated.
#[derive(Debug, Clone)]
pub struct MenuEvent {
    /// The ID of the activated menu item.
    pub item_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_item_creation() {
        let action = MenuItem::action("save", "Save");
        assert_eq!(action.id, "save");
        assert_eq!(action.label(), Some("Save"));
        assert!(action.enabled);
        assert!(!action.is_separator());
        assert!(!action.is_submenu());

        let action_shortcut = MenuItem::action_with_shortcut("save", "Save", "Ctrl+S");
        assert_eq!(action_shortcut.shortcut(), Some("Ctrl+S"));

        let separator = MenuItem::separator();
        assert!(separator.is_separator());
        assert!(separator.label().is_none());

        let submenu = MenuItem::submenu(
            "recent",
            "Recent Files",
            vec![MenuItem::action("file1", "File 1")],
        );
        assert!(submenu.is_submenu());
        assert_eq!(submenu.submenu_items().map(|i| i.len()), Some(1));
    }

    #[test]
    fn menu_item_builder() {
        let item = MenuItem::action("test", "Test")
            .with_enabled(false)
            .with_checked(true);

        assert!(!item.enabled);
        assert!(item.checked);
    }
}
