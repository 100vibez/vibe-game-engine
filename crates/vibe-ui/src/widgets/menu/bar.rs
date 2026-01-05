//! Menu bar widget.
//!
//! A horizontal menu bar that displays menu titles and opens dropdown menus.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

use super::dropdown::Menu;
use super::item::MenuEvent;
use super::layout::{title_at_x, MenuBarLayoutConfig};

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

    /// Gets the layout config for this menu bar.
    fn layout_config(&self) -> MenuBarLayoutConfig {
        MenuBarLayoutConfig {
            bar_height: self.bar_height,
            title_padding: self.title_padding,
            title_spacing: self.title_spacing,
        }
    }

    /// Finds which menu title is at a given X position.
    fn title_at_x(&self, x: f32, font_size: f32) -> Option<usize> {
        let titles: Vec<String> = self.menus.iter().map(|(t, _)| t.clone()).collect();
        title_at_x(&titles, x, font_size, &self.layout_config())
    }

    /// Calculates the dropdown position for a given menu index.
    fn dropdown_position(&self, index: usize, font_size: f32) -> Vec2 {
        let char_width = font_size * 0.6;
        let rect = self.base.rect;
        let mut dropdown_x = self.title_spacing;
        for (i, (title, _)) in self.menus.iter().enumerate() {
            if i == index {
                break;
            }
            let title_width = title.len() as f32 * char_width + self.title_padding * 2.0;
            dropdown_x += title_width + self.title_spacing;
        }
        Vec2::new(rect.x + dropdown_x, rect.y + self.bar_height)
    }

    /// Draws the open menu dropdown as an overlay.
    ///
    /// This should be called after all other UI elements have been drawn
    /// to ensure the dropdown appears on top.
    pub fn draw_overlay(&self, ctx: &mut DrawContext) {
        if let Some(active_idx) = self.active_menu {
            if let Some((_, menu)) = self.menus.get(active_idx) {
                let font_size = ctx.theme.font_size;
                let dropdown_pos = self.dropdown_position(active_idx, font_size);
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
        let dropdown_pos = self
            .active_menu
            .map(|active_idx| self.dropdown_position(active_idx, font_size));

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
    use crate::widgets::menu::item::MenuItem;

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
}
