//! Menu widgets - menubars, dropdown menus, and context menus.
//!
//! This module provides three main types:
//! - `MenuItem`: Individual menu entries (actions, separators, submenus)
//! - `Menu`: A vertical list of menu items (dropdown/context menu)
//! - `MenuBar`: A horizontal bar of menu titles

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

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

    /// Calculates the total height of the menu.
    fn calculate_height(&self) -> f32 {
        self.items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    self.separator_height
                } else {
                    self.row_height
                }
            })
            .sum()
    }

    /// Finds the item index at a given Y position (relative to menu top).
    fn item_at_y(&self, y: f32) -> Option<usize> {
        let mut current_y = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            let height = if item.is_separator() {
                self.separator_height
            } else {
                self.row_height
            };

            if y >= current_y && y < current_y + height {
                return Some(i);
            }
            current_y += height;
        }
        None
    }

    /// Gets the Y offset for a given item index.
    fn item_y_offset(&self, index: usize) -> f32 {
        let mut y = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            if i == index {
                break;
            }
            y += if item.is_separator() {
                self.separator_height
            } else {
                self.row_height
            };
        }
        y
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

        // Calculate menu size (same as draw_at)
        let font_size = theme.font_size;
        let char_width = font_size * 0.6;

        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in &self.items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };
        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);
        let height = self.calculate_height();

        let rect = Rect::new(dropdown_pos.x, dropdown_pos.y, width, height);

        // Calculate submenu rect if open
        let submenu_rect = if let Some(submenu_idx) = self.open_submenu {
            self.items.get(submenu_idx).and_then(|item| {
                item.submenu_items().map(|submenu_items| {
                    let submenu_y_offset = self.item_y_offset(submenu_idx);
                    let submenu_pos =
                        Vec2::new(rect.x + rect.width - 2.0, rect.y + submenu_y_offset);
                    self.calculate_submenu_rect(submenu_items, submenu_pos, font_size)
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

    /// Calculates the rect for a submenu.
    fn calculate_submenu_rect(&self, items: &[MenuItem], position: Vec2, font_size: f32) -> Rect {
        let char_width = font_size * 0.6;

        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };
        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);

        let height: f32 = items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    self.separator_height
                } else {
                    self.row_height
                }
            })
            .sum();

        Rect::new(position.x, position.y, width, height)
    }

    /// Finds the item index at a Y position within a submenu.
    fn submenu_item_at_y(&self, submenu_idx: usize, y: f32) -> Option<usize> {
        let submenu_items = self.items.get(submenu_idx)?.submenu_items()?;
        self.submenu_item_at_y_items(submenu_items, y)
    }

    /// Finds the item index at a Y position within a submenu items list.
    fn submenu_item_at_y_items(&self, items: &[MenuItem], y: f32) -> Option<usize> {
        let mut current_y = 0.0;
        for (i, item) in items.iter().enumerate() {
            let height = if item.is_separator() {
                self.separator_height
            } else {
                self.row_height
            };

            if y >= current_y && y < current_y + height {
                return Some(i);
            }
            current_y += height;
        }
        None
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
        let char_width = font_size * 0.6;

        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in &self.items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };
        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);
        let height = self.calculate_height();

        Rect::new(dropdown_pos.x, dropdown_pos.y, width, height)
    }

    /// Draws the menu at a specific position (used by `MenuBar`).
    pub fn draw_at(&self, ctx: &mut DrawContext, position: Vec2) {
        if !self.is_visible {
            return;
        }

        let theme = ctx.theme;
        let font_size = theme.font_size;
        let char_width = font_size * 0.6;

        // Calculate menu size
        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in &self.items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };
        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);
        let height = self.calculate_height();

        let rect = Rect::new(position.x, position.y, width, height);

        // Draw shadow layers for depth
        let shadow_color_outer = Color::new(0.0, 0.0, 0.0, 0.3);
        let shadow_offset_outer = 4.0;
        let shadow_rect_outer = Rect::new(
            rect.x + shadow_offset_outer,
            rect.y + shadow_offset_outer,
            rect.width,
            rect.height,
        );
        ctx.rounded_rect(
            shadow_rect_outer,
            shadow_color_outer,
            theme.border_radius + 2.0,
        );

        let shadow_color_inner = Color::new(0.0, 0.0, 0.0, 0.4);
        let shadow_offset_inner = 2.0;
        let shadow_rect_inner = Rect::new(
            rect.x + shadow_offset_inner,
            rect.y + shadow_offset_inner,
            rect.width,
            rect.height,
        );
        ctx.rounded_rect(shadow_rect_inner, shadow_color_inner, theme.border_radius);

        // Menu background
        let bg_color = self
            .background
            .unwrap_or_else(|| Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary));
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Highlight line at top
        let highlight_rect = Rect::new(rect.x + 1.0, rect.y, rect.width - 2.0, 1.0);
        let highlight_color = Color::new(1.0, 1.0, 1.0, 0.05);
        ctx.rect(highlight_rect, highlight_color);

        // Border
        let border_color = Color::from_hex("#505050").unwrap_or(theme.border);
        ctx.rounded_rect_outline(rect, border_color, theme.border_width, theme.border_radius);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let disabled_color = self.disabled_color.unwrap_or(theme.foreground_disabled);
        let hover_color = self
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active));

        let mut y_offset = 0.0;

        for (i, item) in self.items.iter().enumerate() {
            if item.is_separator() {
                let sep_y = rect.y + y_offset + self.separator_height * 0.5;
                let sep_rect = Rect::new(rect.x + 4.0, sep_y, rect.width - 8.0, theme.border_width);
                ctx.rect(sep_rect, theme.border);
                y_offset += self.separator_height;
                continue;
            }

            let hover_inset = 3.0;
            let item_rect = Rect::new(
                rect.x + hover_inset,
                rect.y + y_offset,
                rect.width - hover_inset * 2.0,
                self.row_height,
            );

            // Hover background
            if self.hovered_index == Some(i) && item.enabled {
                ctx.rounded_rect(item_rect, hover_color, theme.border_radius_small);
            }

            // Checkmark
            if item.checked {
                let check_x = rect.x + 4.0;
                let check_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                ctx.text(
                    "\u{2713}",
                    Vec2::new(check_x, check_y),
                    font_size,
                    text_color,
                );
            }

            // Label
            if let Some(label) = item.label() {
                let label_x = rect.x + self.padding_h + 16.0;
                let label_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
            }

            // Shortcut
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                let shortcut_x = rect.x + rect.width - self.padding_h - shortcut_width - 16.0;
                let shortcut_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    theme.foreground_secondary
                } else {
                    disabled_color
                };
                ctx.text(
                    shortcut,
                    Vec2::new(shortcut_x, shortcut_y),
                    font_size,
                    color,
                );
            }

            // Submenu arrow
            if item.is_submenu() {
                let arrow_x = rect.x + rect.width - self.padding_h - 8.0;
                let arrow_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(
                    "\u{25B6}",
                    Vec2::new(arrow_x, arrow_y),
                    font_size * 0.7,
                    color,
                );
            }

            y_offset += self.row_height;
        }

        // Draw open submenu if any
        if let Some(submenu_idx) = self.open_submenu {
            if let Some(item) = self.items.get(submenu_idx) {
                if let Some(submenu_items) = item.submenu_items() {
                    // Calculate submenu position (to the right of parent menu, aligned with item)
                    let submenu_y_offset = self.item_y_offset(submenu_idx);
                    let submenu_pos = Vec2::new(
                        rect.x + rect.width - 2.0, // Slight overlap for visual continuity
                        rect.y + submenu_y_offset,
                    );

                    // Draw the submenu
                    self.draw_submenu_at(ctx, submenu_items, submenu_pos);
                }
            }
        }
    }

    /// Draws a submenu at a specific position.
    fn draw_submenu_at(&self, ctx: &mut DrawContext, items: &[MenuItem], position: Vec2) {
        let theme = ctx.theme;
        let font_size = theme.font_size;
        let char_width = font_size * 0.6;

        // Calculate submenu size
        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };
        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);

        let height: f32 = items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    self.separator_height
                } else {
                    self.row_height
                }
            })
            .sum();

        let rect = Rect::new(position.x, position.y, width, height);

        // Draw shadow
        let shadow_color = Color::new(0.0, 0.0, 0.0, 0.4);
        let shadow_rect = Rect::new(rect.x + 3.0, rect.y + 3.0, rect.width, rect.height);
        ctx.rounded_rect(shadow_rect, shadow_color, theme.border_radius);

        // Background
        let bg_color = self
            .background
            .unwrap_or_else(|| Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary));
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Border
        let border_color = Color::from_hex("#505050").unwrap_or(theme.border);
        ctx.rounded_rect_outline(rect, border_color, theme.border_width, theme.border_radius);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let disabled_color = self.disabled_color.unwrap_or(theme.foreground_disabled);
        let hover_color = self
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active));

        let mut y_offset = 0.0;

        for (i, item) in items.iter().enumerate() {
            if item.is_separator() {
                let sep_y = rect.y + y_offset + self.separator_height * 0.5;
                let sep_rect = Rect::new(rect.x + 4.0, sep_y, rect.width - 8.0, theme.border_width);
                ctx.rect(sep_rect, theme.border);
                y_offset += self.separator_height;
                continue;
            }

            let hover_inset = 3.0;
            let item_rect = Rect::new(
                rect.x + hover_inset,
                rect.y + y_offset,
                rect.width - hover_inset * 2.0,
                self.row_height,
            );

            // Hover background (use submenu_hovered_index if we had one, for now skip hover)
            if self.submenu_hovered_index == Some(i) && item.enabled {
                ctx.rounded_rect(item_rect, hover_color, theme.border_radius_small);
            }

            // Label
            if let Some(label) = item.label() {
                let label_x = rect.x + self.padding_h + 16.0;
                let label_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
            }

            // Shortcut
            if let Some(shortcut) = item.shortcut() {
                let shortcut_w = shortcut.len() as f32 * char_width;
                let shortcut_x = rect.x + rect.width - self.padding_h - shortcut_w - 16.0;
                let shortcut_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    theme.foreground_secondary
                } else {
                    disabled_color
                };
                ctx.text(
                    shortcut,
                    Vec2::new(shortcut_x, shortcut_y),
                    font_size,
                    color,
                );
            }

            // Nested submenu arrow (if this item is also a submenu)
            if item.is_submenu() {
                let arrow_x = rect.x + rect.width - self.padding_h - 8.0;
                let arrow_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(
                    "\u{25B6}",
                    Vec2::new(arrow_x, arrow_y),
                    font_size * 0.7,
                    color,
                );
            }

            y_offset += self.row_height;
        }
    }

    /// Draws a submenu at the specified position (used by standalone Menu in `draw()`).
    fn draw_submenu_standalone(&self, ctx: &mut DrawContext, items: &[MenuItem], position: Vec2) {
        let theme = ctx.theme;
        let font_size = theme.font_size;

        // Calculate submenu rect
        let submenu_rect = self.calculate_submenu_rect(items, position, font_size);

        // Draw shadow
        let shadow_color = Color::new(0.0, 0.0, 0.0, 0.3);
        let shadow_rect = Rect::new(
            submenu_rect.x + 3.0,
            submenu_rect.y + 3.0,
            submenu_rect.width,
            submenu_rect.height,
        );
        ctx.rounded_rect(shadow_rect, shadow_color, theme.border_radius);

        // Draw background
        let bg_color = self
            .background
            .unwrap_or_else(|| Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary));
        ctx.rounded_rect(submenu_rect, bg_color, theme.border_radius);

        // Draw border
        let border_color = Color::from_hex("#505050").unwrap_or(theme.border);
        ctx.rounded_rect_outline(
            submenu_rect,
            border_color,
            theme.border_width,
            theme.border_radius,
        );

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let disabled_color = self.disabled_color.unwrap_or(theme.foreground_disabled);
        let hover_color = self
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active));

        let mut y_offset = 0.0;

        for (i, item) in items.iter().enumerate() {
            if item.is_separator() {
                let sep_y = submenu_rect.y + y_offset + self.separator_height * 0.5;
                let sep_rect = Rect::new(
                    submenu_rect.x + 4.0,
                    sep_y,
                    submenu_rect.width - 8.0,
                    theme.border_width,
                );
                ctx.rect(sep_rect, theme.border);
                y_offset += self.separator_height;
                continue;
            }

            let hover_inset = 3.0;
            let item_rect = Rect::new(
                submenu_rect.x + hover_inset,
                submenu_rect.y + y_offset,
                submenu_rect.width - hover_inset * 2.0,
                self.row_height,
            );

            // Draw hover background
            if self.submenu_hovered_index == Some(i) && item.enabled {
                ctx.rounded_rect(item_rect, hover_color, theme.border_radius_small);
            }

            // Draw label
            if let Some(label) = item.label() {
                let label_x = submenu_rect.x + self.padding_h + 8.0;
                let label_y = submenu_rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
            }

            y_offset += self.row_height;
        }
    }

    /// Calculates the Y position of an item within the menu.
    fn item_y_position(&self, index: usize) -> f32 {
        let mut y = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            if i == index {
                break;
            }
            y += if item.is_separator() {
                self.separator_height
            } else {
                self.row_height
            };
        }
        y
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
        let char_width = font_size * 0.6;

        // Calculate width based on longest item
        let mut max_label_width = 0.0f32;
        let mut max_shortcut_width = 0.0f32;

        for item in &self.items {
            if let Some(label) = item.label() {
                let label_width = label.len() as f32 * char_width;
                max_label_width = max_label_width.max(label_width);
            }
            if let Some(shortcut) = item.shortcut() {
                let shortcut_width = shortcut.len() as f32 * char_width;
                max_shortcut_width = max_shortcut_width.max(shortcut_width);
            }
        }

        // Add space for submenu arrow indicator
        let arrow_space = 20.0;
        let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };

        let width = (max_label_width
            + max_shortcut_width
            + shortcut_gap
            + arrow_space
            + self.padding_h * 2.0)
            .max(self.min_width);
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

                // Check if hovering over open submenu
                if let Some(submenu_idx) = self.open_submenu {
                    if let Some(submenu_items) =
                        self.items.get(submenu_idx).and_then(|i| i.submenu_items())
                    {
                        let submenu_y = self.item_y_position(submenu_idx);
                        let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                        let submenu_rect =
                            self.calculate_submenu_rect(submenu_items, submenu_pos, 14.0);

                        if submenu_rect.contains(*position) {
                            // Hovering over submenu - update submenu hover index
                            let local_y = position.y - submenu_rect.y;
                            self.submenu_hovered_index =
                                self.submenu_item_at_y_items(submenu_items, local_y);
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

                // Check if clicking on submenu
                if let Some(submenu_idx) = self.open_submenu {
                    if let Some(submenu_items) =
                        self.items.get(submenu_idx).and_then(|i| i.submenu_items())
                    {
                        let submenu_y = self.item_y_position(submenu_idx);
                        let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                        let submenu_rect =
                            self.calculate_submenu_rect(submenu_items, submenu_pos, 14.0);

                        if submenu_rect.contains(*position) {
                            // Clicking on submenu item
                            let local_y = position.y - submenu_rect.y;
                            if let Some(item_idx) =
                                self.submenu_item_at_y_items(submenu_items, local_y)
                            {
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
        let theme = ctx.theme;

        // Multi-layer shadow effect for depth and professional appearance
        // Outer shadow (softer, larger)
        let shadow_color_outer = Color::new(0.0, 0.0, 0.0, 0.25);
        let shadow_offset_outer = 4.0;
        let shadow_rect_outer = Rect::new(
            rect.x + shadow_offset_outer,
            rect.y + shadow_offset_outer,
            rect.width,
            rect.height,
        );
        ctx.rounded_rect(
            shadow_rect_outer,
            shadow_color_outer,
            theme.border_radius + 2.0,
        );

        // Inner shadow (sharper, closer)
        let shadow_color_inner = Color::new(0.0, 0.0, 0.0, 0.4);
        let shadow_offset_inner = 2.0;
        let shadow_rect_inner = Rect::new(
            rect.x + shadow_offset_inner,
            rect.y + shadow_offset_inner,
            rect.width,
            rect.height,
        );
        ctx.rounded_rect(shadow_rect_inner, shadow_color_inner, theme.border_radius);

        // Menu background - use a visible dark color that contrasts with viewport
        let bg_color = self
            .background
            .unwrap_or_else(|| Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary));
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Draw subtle highlight line at top edge for depth
        let highlight_rect = Rect::new(rect.x + 1.0, rect.y, rect.width - 2.0, 1.0);
        let highlight_color = Color::new(1.0, 1.0, 1.0, 0.05);
        ctx.rect(highlight_rect, highlight_color);

        // Draw border with rounded corners - slightly brighter for visibility
        let border_color = Color::from_hex("#505050").unwrap_or(theme.border);
        ctx.rounded_rect_outline(rect, border_color, theme.border_width, theme.border_radius);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let disabled_color = self.disabled_color.unwrap_or(theme.foreground_disabled);
        // Selection-style hover color (blue accent) for menu items
        let hover_color = self
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active));
        let font_size = theme.font_size;

        let mut y_offset = 0.0;

        for (i, item) in self.items.iter().enumerate() {
            if item.is_separator() {
                // Draw separator line
                let sep_y = rect.y + y_offset + self.separator_height * 0.5;
                let sep_rect = Rect::new(rect.x + 4.0, sep_y, rect.width - 8.0, theme.border_width);
                ctx.rect(sep_rect, theme.border);
                y_offset += self.separator_height;
                continue;
            }

            // Inset hover rect slightly from edges for visual polish
            let hover_inset = 3.0;
            let item_rect = Rect::new(
                rect.x + hover_inset,
                rect.y + y_offset,
                rect.width - hover_inset * 2.0,
                self.row_height,
            );

            // Draw hover background with rounded corners
            if self.hovered_index == Some(i) && item.enabled {
                ctx.rounded_rect(item_rect, hover_color, theme.border_radius_small);
            }

            // Draw checkmark if checked
            if item.checked {
                let check_x = rect.x + 4.0;
                let check_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                ctx.text(
                    "\u{2713}",
                    Vec2::new(check_x, check_y),
                    font_size,
                    text_color,
                );
            }

            // Draw label
            if let Some(label) = item.label() {
                let label_x = rect.x + self.padding_h + 16.0; // Space for checkmark
                let label_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
            }

            // Draw shortcut (right-aligned)
            if let Some(shortcut) = item.shortcut() {
                let char_width = font_size * 0.6;
                let shortcut_width = shortcut.len() as f32 * char_width;
                let shortcut_x = rect.x + rect.width - self.padding_h - shortcut_width - 16.0;
                let shortcut_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    theme.foreground_secondary
                } else {
                    disabled_color
                };
                ctx.text(
                    shortcut,
                    Vec2::new(shortcut_x, shortcut_y),
                    font_size,
                    color,
                );
            }

            // Draw submenu arrow
            if item.is_submenu() {
                let arrow_x = rect.x + rect.width - self.padding_h - 8.0;
                let arrow_y = rect.y + y_offset + (self.row_height - font_size) * 0.5;
                let color = if item.enabled {
                    text_color
                } else {
                    disabled_color
                };
                ctx.text(
                    "\u{25B6}",
                    Vec2::new(arrow_x, arrow_y),
                    font_size * 0.7,
                    color,
                );
            }

            y_offset += self.row_height;
        }

        // Draw open submenu if any
        if let Some(submenu_idx) = self.open_submenu {
            if let Some(submenu_items) = self.items.get(submenu_idx).and_then(|i| i.submenu_items())
            {
                // Calculate submenu position (to the right of parent menu)
                let submenu_y = self.item_y_position(submenu_idx);
                let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                self.draw_submenu_standalone(ctx, submenu_items, submenu_pos);
            }
        }
    }
}

/// A horizontal menu bar widget.
///
/// Displays menu titles horizontally. Clicking a title opens its dropdown menu.
/// When a menu is open, hovering over other titles switches to their menus.
///
/// ## Styling
///
/// The menu bar and dropdown menus are styled to match professional dark-themed
/// applications like `VSCode`, Blender, and Unreal Engine. Key styling features:
///
/// - Dark background matching the toolbar
/// - Visible hover states with lighter backgrounds
/// - Highlighted active/open menu
/// - Dropdown menus with rounded corners and subtle shadow
/// - Consistent text colors with the theme
/// - Proper spacing and padding for comfortable clicking
pub struct MenuBar {
    base: WidgetBase,
    /// Menu entries as (title, menu) pairs.
    menus: Vec<(String, Menu)>,
    /// Index of the currently active (open) menu.
    active_menu: Option<usize>,
    /// Index of the currently hovered menu title.
    hovered_index: Option<usize>,
    /// Whether any menu is currently open (for hover-to-switch behavior).
    is_menu_mode: bool,
    /// Pending menu events.
    pending_events: Vec<MenuEvent>,
    /// Height of the menu bar.
    pub bar_height: f32,
    /// Horizontal padding around menu titles.
    pub title_padding: f32,
    /// Spacing between menu titles.
    pub title_spacing: f32,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom hover background color.
    pub hover_color: Option<Color>,
    /// Custom active background color.
    pub active_color: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
}

impl MenuBar {
    /// Creates a new empty menu bar.
    ///
    /// Default styling is optimized for dark themes with:
    /// - 26px bar height for comfortable clicking
    /// - 12px horizontal padding around menu titles
    /// - 2px spacing between menu titles
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("MenuBar").with_focusable(true),
            menus: Vec::new(),
            active_menu: None,
            hovered_index: None,
            is_menu_mode: false,
            pending_events: Vec::new(),
            bar_height: 26.0,
            title_padding: 12.0,
            title_spacing: 2.0,
            background: None,
            hover_color: None,
            active_color: None,
            text_color: None,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Adds a menu to the menu bar.
    pub fn with_menu(mut self, title: impl Into<String>, menu: Menu) -> Self {
        self.menus.push((title.into(), menu));
        self
    }

    /// Sets the bar height.
    #[must_use]
    pub fn with_bar_height(mut self, height: f32) -> Self {
        self.bar_height = height;
        self
    }

    /// Sets the title padding.
    #[must_use]
    pub fn with_title_padding(mut self, padding: f32) -> Self {
        self.title_padding = padding;
        self
    }

    /// Sets the spacing between menu titles.
    #[must_use]
    pub fn with_title_spacing(mut self, spacing: f32) -> Self {
        self.title_spacing = spacing;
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

    /// Sets the active color.
    #[must_use]
    pub fn with_active_color(mut self, color: Color) -> Self {
        self.active_color = Some(color);
        self
    }

    /// Sets the text color.
    #[must_use]
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Returns the menus.
    #[must_use]
    pub fn menus(&self) -> &[(String, Menu)] {
        &self.menus
    }

    /// Returns mutable access to menus.
    pub fn menus_mut(&mut self) -> &mut Vec<(String, Menu)> {
        &mut self.menus
    }

    /// Adds a menu to the menu bar.
    pub fn add_menu(&mut self, title: impl Into<String>, menu: Menu) {
        self.menus.push((title.into(), menu));
    }

    /// Returns the active menu index.
    #[must_use]
    pub fn active_menu(&self) -> Option<usize> {
        self.active_menu
    }

    /// Opens a menu by index.
    pub fn open_menu(&mut self, index: usize) {
        if index < self.menus.len() {
            // Close previous menu
            if let Some(prev) = self.active_menu {
                self.menus[prev].1.hide();
            }

            self.active_menu = Some(index);
            self.menus[index].1.show();
            self.is_menu_mode = true;
            log::debug!("MenuBar: opened menu '{}'", self.menus[index].0);
        }
    }

    /// Closes the active menu.
    pub fn close_menu(&mut self) {
        if let Some(index) = self.active_menu {
            self.menus[index].1.hide();
        }
        self.active_menu = None;
        self.is_menu_mode = false;
        log::debug!("MenuBar: closed menu");
    }

    /// Toggles a menu by index.
    pub fn toggle_menu(&mut self, index: usize) {
        if self.active_menu == Some(index) {
            self.close_menu();
        } else {
            self.open_menu(index);
        }
    }

    /// Returns `true` if any menu is open.
    #[must_use]
    pub fn is_menu_open(&self) -> bool {
        self.active_menu.is_some()
    }

    /// Drains and returns pending events from all menus.
    pub fn take_events(&mut self) -> Vec<MenuEvent> {
        let mut events = std::mem::take(&mut self.pending_events);
        for (_, menu) in &mut self.menus {
            events.extend(menu.take_events());
        }
        events
    }

    /// Returns `true` if there are pending events.
    #[must_use]
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty() || self.menus.iter().any(|(_, m)| m.has_events())
    }

    /// Calculates the X position of a menu title.
    #[allow(dead_code)] // May be used for keyboard navigation
    fn title_x_position(&self, index: usize, font_size: f32) -> f32 {
        let char_width = font_size * 0.6;
        let mut x = self.title_spacing; // Start with left margin
        for (i, (title, _)) in self.menus.iter().enumerate() {
            if i == index {
                break;
            }
            x += title.len() as f32 * char_width + self.title_padding * 2.0 + self.title_spacing;
        }
        x
    }

    /// Calculates the width of a menu title.
    #[allow(dead_code)] // May be used for keyboard navigation
    fn title_width(&self, index: usize, font_size: f32) -> f32 {
        let char_width = font_size * 0.6;
        if let Some((title, _)) = self.menus.get(index) {
            title.len() as f32 * char_width + self.title_padding * 2.0
        } else {
            0.0
        }
    }

    /// Finds which menu title is at a given X position.
    fn title_at_x(&self, x: f32, font_size: f32) -> Option<usize> {
        let char_width = font_size * 0.6;
        let mut current_x = self.title_spacing; // Start with left margin
        for (i, (title, _)) in self.menus.iter().enumerate() {
            let width = title.len() as f32 * char_width + self.title_padding * 2.0;
            if x >= current_x && x < current_x + width {
                return Some(i);
            }
            current_x += width + self.title_spacing;
        }
        None
    }

    /// Draws the open menu dropdown as an overlay.
    ///
    /// This should be called after all other UI elements have been drawn
    /// to ensure the dropdown appears on top.
    pub fn draw_overlay(&self, ctx: &mut DrawContext) {
        if let Some(active_idx) = self.active_menu {
            if let Some((_, menu)) = self.menus.get(active_idx) {
                let rect = self.base.rect;
                let font_size = ctx.theme.font_size;
                let char_width = font_size * 0.6;

                // Calculate dropdown position (below the menu title)
                let mut dropdown_x = self.title_spacing;
                for (i, (title, _)) in self.menus.iter().enumerate() {
                    if i == active_idx {
                        break;
                    }
                    let title_width = title.len() as f32 * char_width + self.title_padding * 2.0;
                    dropdown_x += title_width + self.title_spacing;
                }

                // Position dropdown below menu bar
                let dropdown_pos = Vec2::new(rect.x + dropdown_x, rect.y + self.bar_height);

                // Draw the menu dropdown
                menu.draw_at(ctx, dropdown_pos);
            }
        }
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for MenuBar {
    impl_widget_base!(MenuBar);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        let font_size = ctx.theme.font_size;
        let char_width = font_size * 0.6;

        // Calculate total width including title spacing
        let titles_width: f32 = self
            .menus
            .iter()
            .map(|(title, _)| title.len() as f32 * char_width + self.title_padding * 2.0)
            .sum();

        // Add spacing: left margin + spacing between each title
        let total_spacing = self.title_spacing * (self.menus.len() + 1) as f32;

        Size::new(titles_width + total_spacing, self.bar_height)
    }

    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        let font_size = ctx.theme.font_size;
        let rect = self.base.rect;

        // Calculate dropdown position if a menu is open
        let dropdown_pos = if let Some(active_idx) = self.active_menu {
            let char_width = font_size * 0.6;
            let mut dropdown_x = self.title_spacing;
            for (i, (title, _)) in self.menus.iter().enumerate() {
                if i == active_idx {
                    break;
                }
                let title_width = title.len() as f32 * char_width + self.title_padding * 2.0;
                dropdown_x += title_width + self.title_spacing;
            }
            Some(Vec2::new(rect.x + dropdown_x, rect.y + self.bar_height))
        } else {
            None
        };

        // Get dropdown rect if menu is open
        let dropdown_rect = if let (Some(active_idx), Some(pos)) = (self.active_menu, dropdown_pos)
        {
            self.menus
                .get(active_idx)
                .map(|(_, menu)| menu.dropdown_rect_at(pos, font_size))
        } else {
            None
        };

        match event {
            UiEvent::MouseMove { position } => {
                // First, forward to open dropdown menu
                if let (Some(active_idx), Some(pos)) = (self.active_menu, dropdown_pos) {
                    if let Some((_, menu)) = self.menus.get_mut(active_idx) {
                        let theme = ctx.theme.clone();
                        if menu.handle_event_at(event, pos, &theme) {
                            return EventResponse::Handled;
                        }
                    }
                }

                // Then handle menu bar hover
                if rect.contains(*position) {
                    let local_x = position.x - rect.x;
                    self.hovered_index = self.title_at_x(local_x, font_size);

                    // If a menu is open and we hover over a different title, switch menus
                    if self.is_menu_mode {
                        if let Some(idx) = self.hovered_index {
                            if self.active_menu != Some(idx) {
                                self.open_menu(idx);
                            }
                        }
                    }
                    EventResponse::Handled
                } else {
                    self.hovered_index = None;
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                // First, check if click is in the dropdown menu
                if let (Some(active_idx), Some(pos)) = (self.active_menu, dropdown_pos) {
                    if let Some((_, menu)) = self.menus.get_mut(active_idx) {
                        let theme = ctx.theme.clone();
                        if menu.handle_event_at(event, pos, &theme) {
                            // Menu item was clicked - close menu after handling
                            self.close_menu();
                            return EventResponse::Handled;
                        }
                    }
                }

                // Check if click is in the menu bar
                if rect.contains(*position) {
                    let local_x = position.x - rect.x;
                    if let Some(index) = self.title_at_x(local_x, font_size) {
                        self.toggle_menu(index);
                        return EventResponse::Handled;
                    }
                }

                // Click outside both menu bar and dropdown - close menu
                if self.is_menu_mode {
                    // Check if click is in dropdown rect
                    let in_dropdown = dropdown_rect.is_some_and(|r| r.contains(*position));
                    if !in_dropdown {
                        self.close_menu();
                        return EventResponse::Handled;
                    }
                }
                EventResponse::Ignored
            }

            UiEvent::KeyDown { key, .. } => match key {
                KeyCode::Escape => {
                    if self.is_menu_mode {
                        self.close_menu();
                        EventResponse::Handled
                    } else {
                        EventResponse::Ignored
                    }
                }
                KeyCode::Left => {
                    if self.is_menu_mode {
                        let current = self.active_menu.unwrap_or(0);
                        let new_index = if current == 0 {
                            self.menus.len().saturating_sub(1)
                        } else {
                            current - 1
                        };
                        self.open_menu(new_index);
                        EventResponse::Handled
                    } else {
                        EventResponse::Ignored
                    }
                }
                KeyCode::Right => {
                    if self.is_menu_mode {
                        let current = self.active_menu.unwrap_or(0);
                        let new_index = (current + 1) % self.menus.len().max(1);
                        self.open_menu(new_index);
                        EventResponse::Handled
                    } else {
                        EventResponse::Ignored
                    }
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
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Menu bar background - darker to match toolbar style
        // Default to a dark toolbar-like color (#2d2d2d) if no custom background
        let bg_color = self
            .background
            .unwrap_or_else(|| Color::from_hex("#2d2d2d").unwrap_or(theme.background_secondary));
        ctx.rect(rect, bg_color);

        // Draw subtle bottom border for separation from content below
        let border_rect = Rect::new(
            rect.x,
            rect.y + rect.height - theme.border_width,
            rect.width,
            theme.border_width,
        );
        let border_color = Color::from_hex("#1a1a1a").unwrap_or(theme.border);
        ctx.rect(border_rect, border_color);

        // Text and highlight colors
        let text_color = self.text_color.unwrap_or(theme.foreground);
        // Hover color - visible lighter background for clear feedback
        let hover_color = self
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#3e3e42").unwrap_or(theme.background_hover));
        // Active color - distinct blue highlight for open menu (selection color)
        let active_color = self
            .active_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active));
        let font_size = theme.font_size;
        let char_width = font_size * 0.6;

        let mut x_offset = self.title_spacing; // Start with left margin

        for (i, (title, _)) in self.menus.iter().enumerate() {
            let title_width = title.len() as f32 * char_width + self.title_padding * 2.0;

            // Vertical padding for the highlight rect (2px inset from top/bottom)
            let vert_inset = 2.0;
            let title_rect = Rect::new(
                rect.x + x_offset,
                rect.y + vert_inset,
                title_width,
                self.bar_height - vert_inset * 2.0,
            );

            // Draw background based on state with subtle rounded corners
            if self.active_menu == Some(i) {
                // Active/open menu - highlighted with blue accent
                ctx.rounded_rect(title_rect, active_color, theme.border_radius_small);
            } else if self.hovered_index == Some(i) {
                // Hovered menu - subtle lighter highlight
                ctx.rounded_rect(title_rect, hover_color, theme.border_radius_small);
            }

            // Draw title text - vertically centered
            let text_x = rect.x + x_offset + self.title_padding;
            let text_y = rect.y + (self.bar_height - font_size) * 0.5;
            ctx.text(title, Vec2::new(text_x, text_y), font_size, text_color);

            x_offset += title_width + self.title_spacing;
        }

        // Note: Menu dropdowns are drawn separately via draw_overlay() to ensure
        // they appear on top of all other UI elements.
    }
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
    fn menubar_creation() {
        let file_menu = Menu::new()
            .with_item(MenuItem::action("new", "New"))
            .with_item(MenuItem::action("open", "Open"));

        let edit_menu = Menu::new()
            .with_item(MenuItem::action("cut", "Cut"))
            .with_item(MenuItem::action("copy", "Copy"));

        let menubar = MenuBar::new()
            .with_menu("File", file_menu)
            .with_menu("Edit", edit_menu);

        assert_eq!(menubar.menus().len(), 2);
        assert!(!menubar.is_menu_open());
    }

    #[test]
    fn menubar_open_close() {
        let file_menu = Menu::new().with_item(MenuItem::action("new", "New"));
        let edit_menu = Menu::new().with_item(MenuItem::action("cut", "Cut"));

        let mut menubar = MenuBar::new()
            .with_menu("File", file_menu)
            .with_menu("Edit", edit_menu);

        // Initially closed
        assert!(!menubar.is_menu_open());
        assert!(menubar.active_menu().is_none());

        // Open first menu
        menubar.open_menu(0);
        assert!(menubar.is_menu_open());
        assert_eq!(menubar.active_menu(), Some(0));

        // Switch to second menu
        menubar.open_menu(1);
        assert_eq!(menubar.active_menu(), Some(1));

        // Close
        menubar.close_menu();
        assert!(!menubar.is_menu_open());
    }

    #[test]
    fn menubar_toggle() {
        let file_menu = Menu::new().with_item(MenuItem::action("new", "New"));

        let mut menubar = MenuBar::new().with_menu("File", file_menu);

        menubar.toggle_menu(0);
        assert!(menubar.is_menu_open());

        menubar.toggle_menu(0);
        assert!(!menubar.is_menu_open());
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
