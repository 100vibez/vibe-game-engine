//! Dropdown/popup menu widget.
//!
//! This module provides the `Menu` widget for displaying vertical dropdown
//! and context menus with support for action items, separators, and submenus.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

use super::item::{MenuEvent, MenuItem};
use super::layout::{
    calculate_menu_height, calculate_menu_rect, calculate_menu_width, item_at_y, item_y_offset,
    MenuLayoutConfig,
};
use super::render::{draw_menu, draw_submenu, MenuStyle};

/// A vertical dropdown or context menu widget.
///
/// Displays a list of menu items with support for:
/// - Action items (clickable)
/// - Separators (visual dividers)
/// - Submenus (nested menus)
/// - Keyboard shortcuts (right-aligned text)
/// - Hover highlighting
pub struct Menu {
    base: WidgetBase,
    /// Menu items to display.
    items: Vec<MenuItem>,
    /// Index of currently hovered item (if any).
    hovered_index: Option<usize>,
    /// Index of open submenu (if any).
    open_submenu: Option<usize>,
    /// Index of hovered item within the open submenu (if any).
    submenu_hovered_index: Option<usize>,
    /// Whether the menu is visible.
    is_visible: bool,
    /// Pending menu events.
    pending_events: Vec<MenuEvent>,
    /// Height of each menu item row.
    pub row_height: f32,
    /// Height of separator items.
    pub separator_height: f32,
    /// Horizontal padding.
    pub padding_h: f32,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom hover background color.
    pub hover_color: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom disabled text color.
    pub disabled_color: Option<Color>,
    /// Minimum width of the menu.
    pub min_width: f32,
}

impl Menu {
    /// Creates a new empty menu.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Menu").with_focusable(true),
            items: Vec::new(),
            hovered_index: None,
            open_submenu: None,
            submenu_hovered_index: None,
            is_visible: false,
            pending_events: Vec::new(),
            row_height: 24.0,
            separator_height: 8.0,
            padding_h: 12.0,
            background: None,
            hover_color: None,
            text_color: None,
            disabled_color: None,
            min_width: 150.0,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the menu items.
    #[must_use]
    pub fn with_items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }

    /// Adds a menu item.
    #[must_use]
    pub fn with_item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Sets the row height.
    #[must_use]
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Sets the minimum width.
    #[must_use]
    pub fn with_min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the hover color.
    #[must_use]
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Sets the text color.
    #[must_use]
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Returns the menu items.
    #[must_use]
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// Returns mutable access to menu items.
    pub fn items_mut(&mut self) -> &mut Vec<MenuItem> {
        &mut self.items
    }

    /// Sets the menu items.
    pub fn set_items(&mut self, items: Vec<MenuItem>) {
        self.items = items;
    }

    /// Adds a menu item.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// Returns `true` if the menu is visible.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.is_visible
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

    /// Returns the currently hovered item index.
    #[must_use]
    pub fn hovered_index(&self) -> Option<usize> {
        self.hovered_index
    }

    /// Returns the open submenu index.
    #[must_use]
    pub fn open_submenu(&self) -> Option<usize> {
        self.open_submenu
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<MenuEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns `true` if there are pending events.
    #[must_use]
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Returns a reference to pending events without consuming them.
    #[must_use]
    pub fn pending_events(&self) -> &[MenuEvent] {
        &self.pending_events
    }

    /// Gets the layout config for this menu.
    fn layout_config(&self) -> MenuLayoutConfig {
        MenuLayoutConfig {
            row_height: self.row_height,
            separator_height: self.separator_height,
            padding_h: self.padding_h,
            min_width: self.min_width,
        }
    }

    /// Calculates the total height of the menu.
    fn calculate_height(&self) -> f32 {
        calculate_menu_height(&self.items, &self.layout_config())
    }

    /// Finds the item index at a given Y position (relative to menu top).
    fn item_at_y(&self, y: f32) -> Option<usize> {
        item_at_y(&self.items, y, &self.layout_config())
    }

    /// Gets the Y offset for a given item index.
    fn item_y_offset(&self, index: usize) -> f32 {
        item_y_offset(&self.items, index, &self.layout_config())
    }

    /// Activates the item at the given index.
    fn activate_item(&mut self, index: usize) {
        // Extract needed info from item first to avoid borrow conflicts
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
            if self.open_submenu == Some(index) {
                self.open_submenu = None;
            } else {
                self.open_submenu = Some(index);
            }
            log::debug!("Submenu toggled at index {index}");
        } else {
            // Action item
            let event = MenuEvent {
                item_id: item_id.clone(),
            };
            self.pending_events.push(event);
            self.hide();
            log::debug!("Menu item '{item_id}' activated");
        }
    }

    /// Handles an event for the menu at a specific position (used by `MenuBar`).
    ///
    /// Returns true if the event was handled, false otherwise.
    pub fn handle_event_at(
        &mut self,
        event: &UiEvent,
        dropdown_pos: Vec2,
        theme: &crate::theme::Theme,
    ) -> bool {
        if !self.is_visible {
            return false;
        }

        let font_size = theme.font_size;
        let config = self.layout_config();
        let rect = calculate_menu_rect(&self.items, dropdown_pos, font_size, &config);

        // Calculate submenu rect if open
        let submenu_rect = if let Some(submenu_idx) = self.open_submenu {
            self.items.get(submenu_idx).and_then(|item| {
                item.submenu_items().map(|submenu_items| {
                    let submenu_y_offset = self.item_y_offset(submenu_idx);
                    let submenu_pos =
                        Vec2::new(rect.x + rect.width - 2.0, rect.y + submenu_y_offset);
                    calculate_menu_rect(submenu_items, submenu_pos, font_size, &config)
                })
            })
        } else {
            None
        };

        match event {
            UiEvent::MouseMove { position } => {
                // First check if mouse is in the submenu
                if let (Some(submenu_idx), Some(sub_rect)) = (self.open_submenu, submenu_rect) {
                    if sub_rect.contains(*position) {
                        // Mouse is in submenu - update submenu hover
                        let local_y = position.y - sub_rect.y;
                        self.submenu_hovered_index = self.submenu_item_at_y(submenu_idx, local_y);
                        return true;
                    }
                }

                // Then check main menu
                if rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    self.hovered_index = self.item_at_y(local_y);
                    self.submenu_hovered_index = None;

                    // Auto-open submenu on hover
                    if let Some(idx) = self.hovered_index {
                        if let Some(item) = self.items.get(idx) {
                            if item.is_submenu() && item.enabled {
                                self.open_submenu = Some(idx);
                            } else {
                                // Close any open submenu if hovering non-submenu item
                                self.open_submenu = None;
                            }
                        }
                    }
                    true
                } else {
                    self.hovered_index = None;
                    self.submenu_hovered_index = None;
                    false
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                // First check if click is in submenu
                if let (Some(submenu_idx), Some(sub_rect)) = (self.open_submenu, submenu_rect) {
                    if sub_rect.contains(*position) {
                        let local_y = position.y - sub_rect.y;
                        if let Some(item_idx) = self.submenu_item_at_y(submenu_idx, local_y) {
                            self.activate_submenu_item(submenu_idx, item_idx);
                        }
                        return true;
                    }
                }

                // Then check main menu
                if rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    if let Some(index) = self.item_at_y(local_y) {
                        self.activate_item(index);
                    }
                    true
                } else {
                    false
                }
            }

            _ => false,
        }
    }

    /// Finds the item index at a Y position within a submenu.
    fn submenu_item_at_y(&self, submenu_idx: usize, y: f32) -> Option<usize> {
        let submenu_items = self.items.get(submenu_idx)?.submenu_items()?;
        item_at_y(submenu_items, y, &self.layout_config())
    }

    /// Activates an item within a submenu.
    fn activate_submenu_item(&mut self, submenu_idx: usize, item_idx: usize) {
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
        self.pending_events.push(event);
        self.hide();
        log::debug!("Submenu item '{item_id}' activated");
    }

    /// Returns the calculated dropdown rect at a given position.
    #[must_use]
    pub fn dropdown_rect_at(&self, dropdown_pos: Vec2, font_size: f32) -> Rect {
        let width = calculate_menu_width(&self.items, font_size, &self.layout_config());
        let height = self.calculate_height();
        Rect::new(dropdown_pos.x, dropdown_pos.y, width, height)
    }

    /// Draws the menu at a specific position (used by `MenuBar`).
    pub fn draw_at(&self, ctx: &mut DrawContext, position: Vec2) {
        if !self.is_visible {
            return;
        }

        let config = self.layout_config();
        let style = self.menu_style();

        // Draw main menu using shared rendering utilities
        draw_menu(
            ctx,
            &self.items,
            position,
            self.hovered_index,
            &style,
            &config,
        );

        // Draw open submenu if any
        if let Some(submenu_idx) = self.open_submenu {
            if let Some(item) = self.items.get(submenu_idx) {
                if let Some(submenu_items) = item.submenu_items() {
                    let theme = ctx.theme;
                    let font_size = theme.font_size;
                    let width = calculate_menu_width(&self.items, font_size, &config);
                    let submenu_y_offset = self.item_y_offset(submenu_idx);
                    let submenu_pos =
                        Vec2::new(position.x + width - 2.0, position.y + submenu_y_offset);

                    draw_submenu(
                        ctx,
                        submenu_items,
                        submenu_pos,
                        self.submenu_hovered_index,
                        &style,
                        &config,
                    );
                }
            }
        }
    }

    /// Returns the menu style for rendering.
    fn menu_style(&self) -> MenuStyle {
        MenuStyle {
            background: self.background,
            hover_color: self.hover_color,
            text_color: self.text_color,
            disabled_color: self.disabled_color,
            row_height: self.row_height,
            separator_height: self.separator_height,
            padding_h: self.padding_h,
        }
    }

    /// Calculates the Y position of an item within the menu.
    fn item_y_position(&self, index: usize) -> f32 {
        item_y_offset(&self.items, index, &self.layout_config())
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Menu {
    impl_widget_base!(Menu);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        if !self.is_visible {
            return Size::zero();
        }

        let font_size = ctx.theme.font_size;
        let width = calculate_menu_width(&self.items, font_size, &self.layout_config());
        let height = self.calculate_height();

        Size::new(width, height)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.is_visible || !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                let rect = self.base.rect;
                let config = self.layout_config();

                // Check if hovering over open submenu
                if let Some(submenu_idx) = self.open_submenu {
                    if let Some(submenu_items) =
                        self.items.get(submenu_idx).and_then(|i| i.submenu_items())
                    {
                        let submenu_y = self.item_y_position(submenu_idx);
                        let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                        let submenu_rect =
                            calculate_menu_rect(submenu_items, submenu_pos, 14.0, &config);

                        if submenu_rect.contains(*position) {
                            // Hovering over submenu - update submenu hover index
                            let local_y = position.y - submenu_rect.y;
                            self.submenu_hovered_index = item_at_y(submenu_items, local_y, &config);
                            return EventResponse::Handled;
                        }
                    }
                }

                // Check if hovering over main menu
                if rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    let new_hovered = self.item_at_y(local_y);

                    // If hovering over a different item, update and potentially close/open submenu
                    if new_hovered != self.hovered_index {
                        self.hovered_index = new_hovered;
                        self.submenu_hovered_index = None;

                        // Auto-open submenu on hover
                        if let Some(idx) = self.hovered_index {
                            if let Some(item) = self.items.get(idx) {
                                if item.is_submenu() && item.enabled {
                                    self.open_submenu = Some(idx);
                                } else {
                                    self.open_submenu = None;
                                }
                            }
                        } else {
                            self.open_submenu = None;
                        }
                    }
                    EventResponse::Handled
                } else {
                    // Not over menu - but keep submenu open if we're in the gap
                    self.hovered_index = None;
                    self.submenu_hovered_index = None;
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let rect = self.base.rect;
                let config = self.layout_config();

                // Check if clicking on submenu
                if let Some(submenu_idx) = self.open_submenu {
                    if let Some(submenu_items) =
                        self.items.get(submenu_idx).and_then(|i| i.submenu_items())
                    {
                        let submenu_y = self.item_y_position(submenu_idx);
                        let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                        let submenu_rect =
                            calculate_menu_rect(submenu_items, submenu_pos, 14.0, &config);

                        if submenu_rect.contains(*position) {
                            // Clicking on submenu item
                            let local_y = position.y - submenu_rect.y;
                            if let Some(item_idx) = item_at_y(submenu_items, local_y, &config) {
                                self.activate_submenu_item(submenu_idx, item_idx);
                            }
                            return EventResponse::Handled;
                        }
                    }
                }

                // Check if clicking on main menu
                if !rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                let local_y = position.y - rect.y;
                if let Some(index) = self.item_at_y(local_y) {
                    self.activate_item(index);
                }
                EventResponse::Handled
            }

            UiEvent::KeyDown { key, .. } => match key {
                KeyCode::Escape => {
                    self.hide();
                    EventResponse::Handled
                }
                KeyCode::Up => {
                    // Move hover up
                    let current = self.hovered_index.unwrap_or(0);
                    let mut new_index = current;
                    for i in (0..current).rev() {
                        if !self.items[i].is_separator() && self.items[i].enabled {
                            new_index = i;
                            break;
                        }
                    }
                    self.hovered_index = Some(new_index);
                    EventResponse::Handled
                }
                KeyCode::Down => {
                    // Move hover down
                    let current = self.hovered_index.unwrap_or(0);
                    let mut new_index = current;
                    for i in (current + 1)..self.items.len() {
                        if !self.items[i].is_separator() && self.items[i].enabled {
                            new_index = i;
                            break;
                        }
                    }
                    self.hovered_index = Some(new_index);
                    EventResponse::Handled
                }
                KeyCode::Enter | KeyCode::Space => {
                    if let Some(index) = self.hovered_index {
                        self.activate_item(index);
                    }
                    EventResponse::Handled
                }
                KeyCode::Right => {
                    // Open submenu
                    if let Some(index) = self.hovered_index {
                        if let Some(item) = self.items.get(index) {
                            if item.is_submenu() && item.enabled {
                                self.open_submenu = Some(index);
                            }
                        }
                    }
                    EventResponse::Handled
                }
                KeyCode::Left => {
                    // Close submenu
                    self.open_submenu = None;
                    EventResponse::Handled
                }
                _ => EventResponse::Ignored,
            },

            UiEvent::FocusLost => {
                self.hovered_index = None;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        if !self.is_visible {
            return;
        }

        let rect = self.base.rect;
        let config = self.layout_config();
        let style = self.menu_style();

        // Use shared rendering utilities
        super::render::draw_menu_shadow(ctx, rect);
        super::render::draw_menu_background(ctx, rect, &style);
        super::render::draw_menu_items(ctx, &self.items, rect, self.hovered_index, &style);

        // Draw open submenu if any
        if let Some(submenu_idx) = self.open_submenu {
            if let Some(submenu_items) = self.items.get(submenu_idx).and_then(|i| i.submenu_items())
            {
                let submenu_y = self.item_y_position(submenu_idx);
                let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                draw_submenu(
                    ctx,
                    submenu_items,
                    submenu_pos,
                    self.submenu_hovered_index,
                    &style,
                    &config,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_creation() {
        let menu = Menu::new()
            .with_item(MenuItem::action("new", "New"))
            .with_item(MenuItem::separator())
            .with_item(MenuItem::action_with_shortcut("save", "Save", "Ctrl+S"));

        assert_eq!(menu.items().len(), 3);
        assert!(!menu.is_visible());
    }

    #[test]
    fn menu_show_hide() {
        let mut menu = Menu::new();

        assert!(!menu.is_visible());

        menu.show();
        assert!(menu.is_visible());

        menu.hide();
        assert!(!menu.is_visible());
    }

    #[test]
    fn menu_item_at_y() {
        let menu = Menu::new()
            .with_item(MenuItem::action("a", "Item A"))
            .with_item(MenuItem::separator())
            .with_item(MenuItem::action("b", "Item B"));

        // First item (row_height = 24)
        assert_eq!(menu.item_at_y(10.0), Some(0));

        // Separator (separator_height = 8)
        assert_eq!(menu.item_at_y(26.0), Some(1));

        // Third item
        assert_eq!(menu.item_at_y(36.0), Some(2));

        // Out of bounds
        assert_eq!(menu.item_at_y(100.0), None);
    }

    #[test]
    fn menu_calculate_height() {
        let menu = Menu::new()
            .with_item(MenuItem::action("a", "Item A"))
            .with_item(MenuItem::separator())
            .with_item(MenuItem::action("b", "Item B"))
            .with_item(MenuItem::action("c", "Item C"));

        // 3 items * 24 + 1 separator * 8 = 80
        assert_eq!(menu.calculate_height(), 80.0);
    }

    #[test]
    fn menu_events() {
        let mut menu = Menu::new().with_item(MenuItem::action("test", "Test"));

        // No events initially
        assert!(!menu.has_events());
        assert!(menu.take_events().is_empty());

        // Simulate activation
        menu.show();
        menu.activate_item(0);

        assert!(menu.has_events());
        let events = menu.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].item_id, "test");

        // Events cleared after take
        assert!(!menu.has_events());
    }

    #[test]
    fn menu_disabled_item() {
        let mut menu = Menu::new()
            .with_item(MenuItem::action("enabled", "Enabled"))
            .with_item(MenuItem::action("disabled", "Disabled").with_enabled(false));

        menu.show();

        // Activating disabled item should do nothing
        menu.activate_item(1);
        assert!(!menu.has_events());

        // Activating enabled item should work
        menu.activate_item(0);
        assert!(menu.has_events());
    }

    #[test]
    fn menu_separator_not_activatable() {
        let mut menu = Menu::new()
            .with_item(MenuItem::action("a", "A"))
            .with_item(MenuItem::separator())
            .with_item(MenuItem::action("b", "B"));

        menu.show();

        // Activating separator should do nothing
        menu.activate_item(1);
        assert!(!menu.has_events());
    }
}
