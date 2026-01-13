//! Menu state controller and event handling.

use glam::Vec2;

use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::widget::Rect;

use super::item::MenuItem;
use super::layout::{self, MenuMetrics};

/// Event emitted when a menu item is activated.
#[derive(Debug, Clone)]
pub struct MenuEvent {
    /// The ID of the activated menu item.
    pub item_id: String,
}

/// State for tracking menu hover and selection.
#[derive(Debug, Default)]
pub struct MenuState {
    /// Index of currently hovered item (if any).
    pub hovered_index: Option<usize>,
    /// Index of open submenu (if any).
    pub open_submenu: Option<usize>,
    /// Index of hovered item within the open submenu (if any).
    pub submenu_hovered_index: Option<usize>,
    /// Whether the menu is visible.
    pub is_visible: bool,
}

impl MenuState {
    /// Creates a new menu state.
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
}

/// Activates the item at the given index.
/// Returns Some(MenuEvent) if an action item was activated, None otherwise.
pub fn activate_item(items: &[MenuItem], index: usize, state: &mut MenuState) -> Option<MenuEvent> {
    let item = items.get(index)?;

    if !item.enabled || item.is_separator() {
        return None;
    }

    if item.is_submenu() {
        // Toggle submenu
        if state.open_submenu == Some(index) {
            state.open_submenu = None;
        } else {
            state.open_submenu = Some(index);
        }
        log::debug!("Submenu toggled at index {index}");
        None
    } else {
        // Action item
        let event = MenuEvent {
            item_id: item.id.clone(),
        };
        state.hide();
        log::debug!("Menu item '{}' activated", item.id);
        Some(event)
    }
}

/// Activates an item within a submenu.
/// Returns Some(MenuEvent) if an action item was activated, None otherwise.
pub fn activate_submenu_item(
    items: &[MenuItem],
    submenu_idx: usize,
    item_idx: usize,
    state: &mut MenuState,
) -> Option<MenuEvent> {
    let submenu = items.get(submenu_idx)?;
    let submenu_items = submenu.submenu_items()?;
    let item = submenu_items.get(item_idx)?;

    if !item.enabled || item.is_separator() {
        return None;
    }

    // Emit event and close menu
    let event = MenuEvent {
        item_id: item.id.clone(),
    };
    state.hide();
    log::debug!("Submenu item '{}' activated", item.id);
    Some(event)
}

/// Handles mouse move event for a menu.
pub fn handle_mouse_move(
    position: Vec2,
    rect: Rect,
    items: &[MenuItem],
    metrics: &MenuMetrics,
    state: &mut MenuState,
    submenu_rect: Option<Rect>,
) -> EventResponse {
    // First check if mouse is in the submenu
    if let (Some(submenu_idx), Some(sub_rect)) = (state.open_submenu, submenu_rect) {
        if sub_rect.contains(position) {
            // Mouse is in submenu - update submenu hover
            let local_y = position.y - sub_rect.y;
            if let Some(submenu_items) = items.get(submenu_idx).and_then(|i| i.submenu_items()) {
                state.submenu_hovered_index = layout::item_at_y(submenu_items, local_y, metrics);
            }
            return EventResponse::Handled;
        }
    }

    // Then check main menu
    if rect.contains(position) {
        let local_y = position.y - rect.y;
        state.hovered_index = layout::item_at_y(items, local_y, metrics);
        state.submenu_hovered_index = None;

        // Auto-open submenu on hover
        if let Some(idx) = state.hovered_index {
            if let Some(item) = items.get(idx) {
                if item.is_submenu() && item.enabled {
                    state.open_submenu = Some(idx);
                } else {
                    // Close any open submenu if hovering non-submenu item
                    state.open_submenu = None;
                }
            }
        }
        EventResponse::Handled
    } else {
        state.hovered_index = None;
        state.submenu_hovered_index = None;
        EventResponse::Ignored
    }
}

/// Handles keyboard navigation for a menu.
pub fn handle_key_down(
    key: KeyCode,
    items: &[MenuItem],
    state: &mut MenuState,
    pending_events: &mut Vec<MenuEvent>,
) -> EventResponse {
    match key {
        KeyCode::Escape => {
            state.hide();
            EventResponse::Handled
        }
        KeyCode::Up => {
            let current = state.hovered_index.unwrap_or(0);
            let mut new_index = current;
            for i in (0..current).rev() {
                if !items[i].is_separator() && items[i].enabled {
                    new_index = i;
                    break;
                }
            }
            state.hovered_index = Some(new_index);
            EventResponse::Handled
        }
        KeyCode::Down => {
            let current = state.hovered_index.unwrap_or(0);
            let mut new_index = current;
            for i in (current + 1)..items.len() {
                if !items[i].is_separator() && items[i].enabled {
                    new_index = i;
                    break;
                }
            }
            state.hovered_index = Some(new_index);
            EventResponse::Handled
        }
        KeyCode::Enter | KeyCode::Space => {
            if let Some(index) = state.hovered_index {
                if let Some(event) = activate_item(items, index, state) {
                    pending_events.push(event);
                }
            }
            EventResponse::Handled
        }
        KeyCode::Right => {
            // Open submenu
            if let Some(index) = state.hovered_index {
                if let Some(item) = items.get(index) {
                    if item.is_submenu() && item.enabled {
                        state.open_submenu = Some(index);
                    }
                }
            }
            EventResponse::Handled
        }
        KeyCode::Left => {
            // Close submenu
            state.open_submenu = None;
            EventResponse::Handled
        }
        _ => EventResponse::Ignored,
    }
}

/// Handles a click at the given position.
/// Returns a tuple of (`was_handled`, `optional_event`).
pub fn handle_click(
    position: Vec2,
    rect: Rect,
    items: &[MenuItem],
    metrics: &MenuMetrics,
    state: &mut MenuState,
    submenu_rect: Option<Rect>,
) -> (EventResponse, Option<MenuEvent>) {
    // First check if click is in submenu
    if let (Some(submenu_idx), Some(sub_rect)) = (state.open_submenu, submenu_rect) {
        if sub_rect.contains(position) {
            let local_y = position.y - sub_rect.y;
            if let Some(submenu_items) = items.get(submenu_idx).and_then(|i| i.submenu_items()) {
                if let Some(item_idx) = layout::item_at_y(submenu_items, local_y, metrics) {
                    let event = activate_submenu_item(items, submenu_idx, item_idx, state);
                    return (EventResponse::Handled, event);
                }
            }
            return (EventResponse::Handled, None);
        }
    }

    // Then check main menu
    if rect.contains(position) {
        let local_y = position.y - rect.y;
        if let Some(index) = layout::item_at_y(items, local_y, metrics) {
            let event = activate_item(items, index, state);
            return (EventResponse::Handled, event);
        }
        (EventResponse::Handled, None)
    } else {
        (EventResponse::Ignored, None)
    }
}

/// Handles an event for the menu at a specific position (used by `MenuBar`).
/// Returns true if the event was handled, false otherwise.
pub fn handle_event_at(
    event: &UiEvent,
    items: &[MenuItem],
    metrics: &MenuMetrics,
    dropdown_rect: Rect,
    state: &mut MenuState,
    submenu_rect: Option<Rect>,
    pending_events: &mut Vec<MenuEvent>,
) -> bool {
    if !state.is_visible {
        return false;
    }

    match event {
        UiEvent::MouseMove { position } => {
            handle_mouse_move(
                *position,
                dropdown_rect,
                items,
                metrics,
                state,
                submenu_rect,
            ) != EventResponse::Ignored
        }

        UiEvent::MouseButton {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            position,
            modifiers: _,
        } => {
            let (response, opt_event) = handle_click(
                *position,
                dropdown_rect,
                items,
                metrics,
                state,
                submenu_rect,
            );
            if let Some(event) = opt_event {
                pending_events.push(event);
            }
            response != EventResponse::Ignored
        }

        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_menu_show_hide() {
        let mut state = MenuState::new();

        assert!(!state.is_visible);

        state.show();
        assert!(state.is_visible);

        state.hide();
        assert!(!state.is_visible);
    }

    #[test]
    fn test_activate_item() {
        let items = vec![
            MenuItem::action("enabled", "Enabled"),
            MenuItem::action("disabled", "Disabled").with_enabled(false),
            MenuItem::separator(),
        ];
        let mut state = MenuState::new();
        state.show();

        // Activating enabled item should work
        let event = activate_item(&items, 0, &mut state);
        assert!(event.is_some());
        assert_eq!(event.unwrap().item_id, "enabled");

        // Reset state
        state.show();

        // Activating disabled item should return None
        let event = activate_item(&items, 1, &mut state);
        assert!(event.is_none());

        // Activating separator should return None
        let event = activate_item(&items, 2, &mut state);
        assert!(event.is_none());
    }
}
