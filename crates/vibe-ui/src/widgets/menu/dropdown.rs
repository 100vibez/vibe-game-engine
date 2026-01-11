//! Dropdown menu widget.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

use super::controller::{self, MenuEvent, MenuState};
use super::item::MenuItem;
use super::layout::{self, MenuMetrics};
use super::render::{self, MenuColors};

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
    /// Menu state (hover, visibility, etc.).
    state: MenuState,
    /// Pending menu events.
    pending_events: Vec<MenuEvent>,
    /// Menu metrics.
    metrics: MenuMetrics,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom hover background color.
    pub hover_color: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom disabled text color.
    pub disabled_color: Option<Color>,
}

impl Menu {
    /// Creates a new empty menu.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Menu").with_focusable(true),
            items: Vec::new(),
            state: MenuState::new(),
            pending_events: Vec::new(),
            metrics: MenuMetrics::default(),
            background: None,
            hover_color: None,
            text_color: None,
            disabled_color: None,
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
        self.metrics.row_height = height;
        self
    }

    /// Sets the minimum width.
    #[must_use]
    pub fn with_min_width(mut self, width: f32) -> Self {
        self.metrics.min_width = width;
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

    // Public getters for metrics (for backward compatibility)
    /// Height of each menu item row.
    #[must_use]
    pub fn row_height(&self) -> f32 {
        self.metrics.row_height
    }

    /// Height of separator items.
    #[must_use]
    pub fn separator_height(&self) -> f32 {
        self.metrics.separator_height
    }

    /// Horizontal padding.
    #[must_use]
    pub fn padding_h(&self) -> f32 {
        self.metrics.padding_h
    }

    /// Minimum width of the menu.
    #[must_use]
    pub fn min_width(&self) -> f32 {
        self.metrics.min_width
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
        self.state.is_visible
    }

    /// Shows the menu.
    pub fn show(&mut self) {
        self.state.show();
    }

    /// Hides the menu.
    pub fn hide(&mut self) {
        self.state.hide();
    }

    /// Returns the currently hovered item index.
    #[must_use]
    pub fn hovered_index(&self) -> Option<usize> {
        self.state.hovered_index
    }

    /// Returns the open submenu index.
    #[must_use]
    pub fn open_submenu(&self) -> Option<usize> {
        self.state.open_submenu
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

    /// Returns the calculated dropdown rect at a given position.
    #[must_use]
    pub fn dropdown_rect_at(&self, dropdown_pos: Vec2, font_size: f32) -> Rect {
        layout::calculate_menu_rect(&self.items, dropdown_pos, font_size, &self.metrics)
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
        let font_size = theme.font_size;
        let dropdown_rect =
            layout::calculate_menu_rect(&self.items, dropdown_pos, font_size, &self.metrics);

        // Calculate submenu rect if open
        let submenu_rect = self.calculate_submenu_rect_if_open(dropdown_rect, font_size);

        controller::handle_event_at(
            event,
            &self.items,
            &self.metrics,
            dropdown_rect,
            &mut self.state,
            submenu_rect,
            &mut self.pending_events,
        )
    }

    /// Draws the menu at a specific position (used by `MenuBar`).
    pub fn draw_at(&self, ctx: &mut DrawContext, position: Vec2) {
        if !self.state.is_visible {
            return;
        }

        let theme = ctx.theme;
        let font_size = theme.font_size;
        let rect = layout::calculate_menu_rect(&self.items, position, font_size, &self.metrics);

        let colors = MenuColors::from_theme(
            theme,
            self.background,
            self.text_color,
            self.disabled_color,
            self.hover_color,
        );

        // Draw shadow
        render::draw_menu_shadow(ctx, rect, theme.border_radius);

        // Draw background
        render::draw_menu_background(ctx, rect, &colors);

        // Draw items
        render::draw_menu_items(
            ctx,
            rect,
            &self.items,
            &self.metrics,
            &colors,
            self.state.hovered_index,
            true,
        );

        // Draw open submenu if any
        if let Some(submenu_idx) = self.state.open_submenu {
            if let Some(item) = self.items.get(submenu_idx) {
                if let Some(submenu_items) = item.submenu_items() {
                    let submenu_y_offset =
                        layout::item_y_offset(&self.items, submenu_idx, &self.metrics);
                    let submenu_pos =
                        Vec2::new(rect.x + rect.width - 2.0, rect.y + submenu_y_offset);
                    self.draw_submenu(ctx, submenu_items, submenu_pos, &colors);
                }
            }
        }
    }

    /// Helper to calculate submenu rect if one is open.
    fn calculate_submenu_rect_if_open(&self, main_rect: Rect, font_size: f32) -> Option<Rect> {
        let submenu_idx = self.state.open_submenu?;
        let item = self.items.get(submenu_idx)?;
        let submenu_items = item.submenu_items()?;

        let submenu_y_offset = layout::item_y_offset(&self.items, submenu_idx, &self.metrics);
        let submenu_pos = Vec2::new(
            main_rect.x + main_rect.width - 2.0,
            main_rect.y + submenu_y_offset,
        );

        Some(layout::calculate_menu_rect(
            submenu_items,
            submenu_pos,
            font_size,
            &self.metrics,
        ))
    }

    /// Draws a submenu at a specific position.
    fn draw_submenu(
        &self,
        ctx: &mut DrawContext,
        items: &[MenuItem],
        position: Vec2,
        colors: &MenuColors,
    ) {
        let theme = ctx.theme;
        let font_size = theme.font_size;
        let rect = layout::calculate_menu_rect(items, position, font_size, &self.metrics);

        // Draw shadow (simpler for submenus)
        let shadow_color = Color::new(0.0, 0.0, 0.0, 0.4);
        let shadow_rect = Rect::new(rect.x + 3.0, rect.y + 3.0, rect.width, rect.height);
        ctx.rounded_rect(shadow_rect, shadow_color, theme.border_radius);

        // Draw background
        ctx.rounded_rect(rect, colors.background, theme.border_radius);

        // Draw border
        ctx.rounded_rect_outline(rect, colors.border, theme.border_width, theme.border_radius);

        // Draw items (no checkmarks in submenus typically)
        render::draw_menu_items(
            ctx,
            rect,
            items,
            &self.metrics,
            colors,
            self.state.submenu_hovered_index,
            false,
        );
    }

    /// Activates the item at the given index.
    #[allow(dead_code)] // Reserved for keyboard navigation support
    fn activate_item(&mut self, index: usize) {
        if let Some(event) = controller::activate_item(&self.items, index, &mut self.state) {
            self.pending_events.push(event);
        }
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
        if !self.state.is_visible {
            return Size::zero();
        }

        let font_size = ctx.theme.font_size;
        let width = layout::calculate_menu_width(&self.items, font_size, &self.metrics);
        let height = layout::calculate_menu_height(&self.items, &self.metrics);

        Size::new(width, height)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.state.is_visible || !self.base.enabled {
            return EventResponse::Ignored;
        }

        let rect = self.base.rect;
        let font_size = 14.0; // Default font size, will be overridden in actual usage

        // Calculate submenu rect if open
        let submenu_rect = self.calculate_submenu_rect_if_open(rect, font_size);

        match event {
            UiEvent::MouseMove { position } => controller::handle_mouse_move(
                *position,
                rect,
                &self.items,
                &self.metrics,
                &mut self.state,
                submenu_rect,
            ),

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let (response, opt_event) = controller::handle_click(
                    *position,
                    rect,
                    &self.items,
                    &self.metrics,
                    &mut self.state,
                    submenu_rect,
                );
                if let Some(event) = opt_event {
                    self.pending_events.push(event);
                }
                response
            }

            UiEvent::KeyDown { key, .. } => controller::handle_key_down(
                *key,
                &self.items,
                &mut self.state,
                &mut self.pending_events,
            ),

            UiEvent::FocusLost => {
                self.state.hovered_index = None;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        if !self.state.is_visible {
            return;
        }

        let rect = self.base.rect;
        let theme = ctx.theme;

        let colors = MenuColors::from_theme(
            theme,
            self.background,
            self.text_color,
            self.disabled_color,
            self.hover_color,
        );

        // Draw shadow
        render::draw_menu_shadow(ctx, rect, theme.border_radius);

        // Draw background
        render::draw_menu_background(ctx, rect, &colors);

        // Draw items
        render::draw_menu_items(
            ctx,
            rect,
            &self.items,
            &self.metrics,
            &colors,
            self.state.hovered_index,
            true,
        );

        // Draw open submenu if any
        if let Some(submenu_idx) = self.state.open_submenu {
            if let Some(submenu_items) = self.items.get(submenu_idx).and_then(|i| i.submenu_items())
            {
                let submenu_y = layout::item_y_offset(&self.items, submenu_idx, &self.metrics);
                let submenu_pos = Vec2::new(rect.x + rect.width - 4.0, rect.y + submenu_y);
                self.draw_submenu(ctx, submenu_items, submenu_pos, &colors);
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
