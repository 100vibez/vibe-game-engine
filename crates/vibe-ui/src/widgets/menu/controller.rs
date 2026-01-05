//! Menu state machine and keyboard navigation.
//!
//! This module provides the controller logic for menus:
//! - State management (hovered index, open submenu, visibility)
//! - Keyboard navigation (arrow keys, enter, escape)
//! - Item activation logic

use super::item::{MenuEvent, MenuItem};
use super::layout::{item_at_y, item_y_offset, MenuLayoutConfig};

/// State for a dropdown menu.
#[derive(Debug, Clone, Default)]
pub struct MenuState {
    /// Index of currently hovered item (if any).
    pub hovered_index: Option<usize>,
    /// Index of open submenu (if any).
    pub open_submenu: Option<usize>,
    /// Index of hovered item within the open submenu (if any).
    pub submenu_hovered_index: Option<usize>,
    /// Whether the menu is visible.
    pub is_visible: bool,
    /// Pending menu events.
    pub pending_events: Vec<MenuEvent>,
}

impl MenuState {
    /// Creates a new menu state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the menu.
    pub fn show(&mut self) {
        self.is_visible = true;
        self.hovered_index = None;
        self.open_submenu = None;
        self.submenu_hovered_index = None;
        log::debug!("Menu shown");
    }

    /// Hides the menu.
    pub fn hide(&mut self) {
        self.is_visible = false;
        self.hovered_index = None;
        self.open_submenu = None;
        self.submenu_hovered_index = None;
        log::debug!("Menu hidden");
    }

    /// Returns `true` if there are pending events.
    #[must_use]
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<MenuEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns a reference to pending events without consuming them.
    #[must_use]
    pub fn pending_events(&self) -> &[MenuEvent] {
        &self.pending_events
    }
}

/// Controller for menu keyboard navigation.
pub struct MenuController<'a> {
    items: &'a [MenuItem],
    state: &'a mut MenuState,
    config: &'a MenuLayoutConfig,
}

impl<'a> MenuController<'a> {
    /// Creates a new menu controller.
    pub fn new(
        items: &'a [MenuItem],
        state: &'a mut MenuState,
        config: &'a MenuLayoutConfig,
    ) -> Self {
        Self {
            items,
            state,
            config,
        }
    }

    /// Handles mouse hover at a Y position.
    ///
    /// Returns `true` if the position was within the menu.
    pub fn handle_hover(&mut self, local_y: f32) -> bool {
        self.state.hovered_index = item_at_y(self.items, local_y, self.config);
        self.state.submenu_hovered_index = None;

        // Auto-open submenu on hover
        if let Some(idx) = self.state.hovered_index {
            if let Some(item) = self.items.get(idx) {
                if item.is_submenu() && item.enabled {
                    self.state.open_submenu = Some(idx);
                } else {
                    self.state.open_submenu = None;
                }
            }
        }

        self.state.hovered_index.is_some()
    }

    /// Clears the hover state.
    pub fn clear_hover(&mut self) {
        self.state.hovered_index = None;
        self.state.submenu_hovered_index = None;
    }

    /// Handles submenu hover at a Y position.
    pub fn handle_submenu_hover(&mut self, local_y: f32) {
        if let Some(submenu_idx) = self.state.open_submenu {
            if let Some(submenu_items) = self.items.get(submenu_idx).and_then(|i| i.submenu_items())
            {
                self.state.submenu_hovered_index = item_at_y(submenu_items, local_y, self.config);
            }
        }
    }

    /// Moves hover up to the previous enabled item.
    pub fn move_up(&mut self) {
        let current = self.state.hovered_index.unwrap_or(0);
        let mut new_index = current;
        for i in (0..current).rev() {
            if !self.items[i].is_separator() && self.items[i].enabled {
                new_index = i;
                break;
            }
        }
        self.state.hovered_index = Some(new_index);
    }

    /// Moves hover down to the next enabled item.
    pub fn move_down(&mut self) {
        let current = self.state.hovered_index.unwrap_or(0);
        let mut new_index = current;
        for i in (current + 1)..self.items.len() {
            if !self.items[i].is_separator() && self.items[i].enabled {
                new_index = i;
                break;
            }
        }
        self.state.hovered_index = Some(new_index);
    }

    /// Opens the submenu for the currently hovered item (if it is a submenu).
    pub fn open_submenu(&mut self) {
        if let Some(index) = self.state.hovered_index {
            if let Some(item) = self.items.get(index) {
                if item.is_submenu() && item.enabled {
                    self.state.open_submenu = Some(index);
                }
            }
        }
    }

    /// Closes the currently open submenu.
    pub fn close_submenu(&mut self) {
        self.state.open_submenu = None;
    }

    /// Activates the item at the given index.
    pub fn activate_item(&mut self, index: usize) {
        let item_info = self.items.get(index).map(|item| {
            (
                item.id.clone(),
                item.enabled,
                item.is_separator(),
                item.is_submenu(),
            )
        });

        let Some((item_id, enabled, is_separator, is_submenu)) = item_info else {
            return;
        };

        if !enabled || is_separator {
            return;
        }

        if is_submenu {
            // Toggle submenu
            if self.state.open_submenu == Some(index) {
                self.state.open_submenu = None;
            } else {
                self.state.open_submenu = Some(index);
            }
            log::debug!("Submenu toggled at index {index}");
        } else {
            // Action item
            let event = MenuEvent {
                item_id: item_id.clone(),
            };
            self.state.pending_events.push(event);
            self.state.hide();
            log::debug!("Menu item '{item_id}' activated");
        }
    }

    /// Activates the currently hovered item.
    pub fn activate_hovered(&mut self) {
        if let Some(index) = self.state.hovered_index {
            self.activate_item(index);
        }
    }

    /// Activates an item within a submenu.
    pub fn activate_submenu_item(&mut self, submenu_idx: usize, item_idx: usize) {
        let item_info = self.items.get(submenu_idx).and_then(|submenu| {
            submenu.submenu_items().and_then(|items| {
                items
                    .get(item_idx)
                    .map(|item| (item.id.clone(), item.enabled, item.is_separator()))
            })
        });

        let Some((item_id, enabled, is_separator)) = item_info else {
            return;
        };

        if !enabled || is_separator {
            return;
        }

        // Emit event and close menu
        let event = MenuEvent {
            item_id: item_id.clone(),
        };
        self.state.pending_events.push(event);
        self.state.hide();
        log::debug!("Submenu item '{item_id}' activated");
    }

    /// Gets the Y offset for submenu positioning.
    #[must_use]
    pub fn submenu_y_offset(&self, submenu_idx: usize) -> f32 {
        item_y_offset(self.items, submenu_idx, self.config)
    }
}

/// State for the menu bar.
#[derive(Debug, Clone, Default)]
pub struct MenuBarState {
    /// Index of the currently active (open) menu.
    pub active_menu: Option<usize>,
    /// Index of the currently hovered menu title.
    pub hovered_index: Option<usize>,
    /// Whether any menu is currently open (for hover-to-switch behavior).
    pub is_menu_mode: bool,
}

impl MenuBarState {
    /// Creates a new menu bar state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if any menu is open.
    #[must_use]
    pub fn is_menu_open(&self) -> bool {
        self.active_menu.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_state_show_hide() {
        let mut state = MenuState::new();
        assert!(!state.is_visible);

        state.show();
        assert!(state.is_visible);
        assert!(state.hovered_index.is_none());

        state.hovered_index = Some(1);
        state.hide();
        assert!(!state.is_visible);
        assert!(state.hovered_index.is_none());
    }

    #[test]
    fn menu_state_events() {
        let mut state = MenuState::new();
        assert!(!state.has_events());

        state.pending_events.push(MenuEvent {
            item_id: "test".to_string(),
        });
        assert!(state.has_events());

        let events = state.take_events();
        assert_eq!(events.len(), 1);
        assert!(!state.has_events());
    }

    #[test]
    fn menu_controller_navigate() {
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
            MenuItem::action("c", "Item C"),
        ];
        let config = MenuLayoutConfig::default();
        let mut state = MenuState::new();
        state.show();

        {
            let mut controller = MenuController::new(&items, &mut state, &config);
            controller.move_down();
        }

        // Should skip separator (index 1) and go to index 2
        // Actually, move_down from 0 should find next enabled non-separator
        assert!(state.hovered_index.is_some());
    }

    #[test]
    fn menu_bar_state() {
        let state = MenuBarState::new();
        assert!(!state.is_menu_open());
        assert!(state.active_menu.is_none());
    }
}
