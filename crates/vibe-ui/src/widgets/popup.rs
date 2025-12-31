//! Popup widget - a floating overlay that appears above other content.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Anchor position for popup placement.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PopupAnchor {
    /// Anchor below and to the right of the position.
    #[default]
    BottomRight,
    /// Anchor below and to the left of the position.
    BottomLeft,
    /// Anchor above and to the right of the position.
    TopRight,
    /// Anchor above and to the left of the position.
    TopLeft,
    /// Center the popup on the position.
    Center,
}

/// A floating overlay widget that appears above other content.
///
/// Popups are used as the base for context menus, dropdowns, tooltips,
/// and other floating UI elements.
pub struct Popup {
    base: WidgetBase,
    /// Handle to the content widget displayed inside the popup.
    content: Option<WidgetHandle>,
    /// Screen position where the popup is anchored.
    anchor_position: Vec2,
    /// How to position the popup relative to the anchor.
    anchor_mode: PopupAnchor,
    /// Whether the popup is currently visible.
    is_visible: bool,
    /// Whether clicking outside the popup should close it.
    auto_close_on_click_outside: bool,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom border color.
    pub border_color: Option<Color>,
    /// Content size (for measurement).
    content_size: Size,
    /// Set to true when popup should be closed (cleared after read).
    close_requested: bool,
    /// Padding around content.
    pub padding: f32,
    /// Shadow offset for visual depth.
    pub shadow_offset: Vec2,
}

impl Popup {
    /// Creates a new popup widget.
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Popup"),
            content: None,
            anchor_position: Vec2::ZERO,
            anchor_mode: PopupAnchor::default(),
            is_visible: false,
            auto_close_on_click_outside: true,
            background: None,
            border_color: None,
            content_size: Size::new(100.0, 50.0),
            close_requested: false,
            padding: 4.0,
            shadow_offset: Vec2::new(2.0, 2.0),
        }
    }

    /// Sets the layout style.
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the anchor position.
    pub fn with_anchor_position(mut self, position: Vec2) -> Self {
        self.anchor_position = position;
        self
    }

    /// Sets the anchor mode.
    pub fn with_anchor_mode(mut self, mode: PopupAnchor) -> Self {
        self.anchor_mode = mode;
        self
    }

    /// Sets whether to auto-close when clicking outside.
    pub fn with_auto_close(mut self, auto_close: bool) -> Self {
        self.auto_close_on_click_outside = auto_close;
        self
    }

    /// Sets a custom background color.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets a custom border color.
    pub fn with_border_color(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Sets the content widget handle.
    pub fn with_content(mut self, content: WidgetHandle) -> Self {
        self.content = Some(content);
        self
    }

    /// Sets the content size.
    pub fn with_content_size(mut self, size: Size) -> Self {
        self.content_size = size;
        self
    }

    /// Sets the padding around content.
    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Returns `true` if the popup is visible.
    pub fn is_visible(&self) -> bool {
        self.is_visible
    }

    /// Shows the popup at the current anchor position.
    pub fn show(&mut self) {
        self.is_visible = true;
        self.close_requested = false;
        log::debug!("Popup shown at {:?}", self.anchor_position);
    }

    /// Shows the popup at a specific position.
    pub fn show_at(&mut self, position: Vec2) {
        self.anchor_position = position;
        self.show();
    }

    /// Hides the popup.
    pub fn hide(&mut self) {
        self.is_visible = false;
        log::debug!("Popup hidden");
    }

    /// Toggles the popup visibility.
    pub fn toggle(&mut self) {
        if self.is_visible {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Returns `true` if close was requested since last check.
    ///
    /// This clears the close request state.
    pub fn was_close_requested(&mut self) -> bool {
        let requested = self.close_requested;
        self.close_requested = false;
        requested
    }

    /// Returns the content widget handle.
    pub fn content(&self) -> Option<WidgetHandle> {
        self.content
    }

    /// Sets the content widget handle.
    pub fn set_content(&mut self, content: Option<WidgetHandle>) {
        self.content = content;
    }

    /// Returns the anchor position.
    pub fn anchor_position(&self) -> Vec2 {
        self.anchor_position
    }

    /// Sets the anchor position.
    pub fn set_anchor_position(&mut self, position: Vec2) {
        self.anchor_position = position;
    }

    /// Calculates the popup rectangle based on anchor position and mode.
    pub fn calculate_rect(&self, size: Size) -> Rect {
        let pos = self.anchor_position;
        let w = size.width;
        let h = size.height;

        let (x, y) = match self.anchor_mode {
            PopupAnchor::BottomRight => (pos.x, pos.y),
            PopupAnchor::BottomLeft => (pos.x - w, pos.y),
            PopupAnchor::TopRight => (pos.x, pos.y - h),
            PopupAnchor::TopLeft => (pos.x - w, pos.y - h),
            PopupAnchor::Center => (pos.x - w * 0.5, pos.y - h * 0.5),
        };

        Rect::new(x, y, w, h)
    }
}

impl Default for Popup {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Popup {
    impl_widget_base!(Popup);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        if !self.is_visible {
            return Size::zero();
        }

        // Add padding to content size
        let padding2 = self.padding * 2.0;
        Size::new(
            self.content_size.width + padding2,
            self.content_size.height + padding2,
        )
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.is_visible {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                // Check if click is outside the popup
                if !self.base.rect.contains(*position) {
                    if self.auto_close_on_click_outside {
                        self.close_requested = true;
                        self.hide();
                        log::debug!("Popup closed due to outside click");
                        return EventResponse::Handled;
                    }
                }
                // Click inside popup - handled but continue to children
                EventResponse::Handled
            }

            UiEvent::KeyDown {
                key: crate::event::KeyCode::Escape,
                ..
            } => {
                // Escape key closes popup
                self.close_requested = true;
                self.hide();
                log::debug!("Popup closed due to Escape key");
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

        // Draw shadow
        if self.shadow_offset != Vec2::ZERO {
            let shadow_rect = Rect::new(
                rect.x + self.shadow_offset.x,
                rect.y + self.shadow_offset.y,
                rect.width,
                rect.height,
            );
            ctx.rounded_rect(
                shadow_rect,
                Color::BLACK.with_alpha(0.3),
                theme.border_radius,
            );
        }

        // Draw background
        let bg_color = self.background.unwrap_or(theme.background_secondary);
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Draw border
        let border_color = self.border_color.unwrap_or(theme.border);
        let border_rect = Rect::new(rect.x, rect.y, rect.width, theme.border_width);
        ctx.rect(border_rect, border_color);
        let border_rect = Rect::new(
            rect.x,
            rect.y + rect.height - theme.border_width,
            rect.width,
            theme.border_width,
        );
        ctx.rect(border_rect, border_color);
        let border_rect = Rect::new(rect.x, rect.y, theme.border_width, rect.height);
        ctx.rect(border_rect, border_color);
        let border_rect = Rect::new(
            rect.x + rect.width - theme.border_width,
            rect.y,
            theme.border_width,
            rect.height,
        );
        ctx.rect(border_rect, border_color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_creation() {
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(100.0, 200.0))
            .with_anchor_mode(PopupAnchor::BottomRight)
            .with_auto_close(true);

        assert!(!popup.is_visible());
        assert_eq!(popup.anchor_position(), Vec2::new(100.0, 200.0));
    }

    #[test]
    fn popup_show_hide() {
        let mut popup = Popup::new();

        assert!(!popup.is_visible());

        popup.show();
        assert!(popup.is_visible());

        popup.hide();
        assert!(!popup.is_visible());
    }

    #[test]
    fn popup_show_at() {
        let mut popup = Popup::new();
        popup.show_at(Vec2::new(50.0, 75.0));

        assert!(popup.is_visible());
        assert_eq!(popup.anchor_position(), Vec2::new(50.0, 75.0));
    }

    #[test]
    fn popup_toggle() {
        let mut popup = Popup::new();

        popup.toggle();
        assert!(popup.is_visible());

        popup.toggle();
        assert!(!popup.is_visible());
    }

    #[test]
    fn popup_calculate_rect() {
        let size = Size::new(100.0, 50.0);

        // BottomRight
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(200.0, 300.0))
            .with_anchor_mode(PopupAnchor::BottomRight);
        let rect = popup.calculate_rect(size);
        assert_eq!(rect.x, 200.0);
        assert_eq!(rect.y, 300.0);

        // BottomLeft
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(200.0, 300.0))
            .with_anchor_mode(PopupAnchor::BottomLeft);
        let rect = popup.calculate_rect(size);
        assert_eq!(rect.x, 100.0);
        assert_eq!(rect.y, 300.0);

        // TopRight
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(200.0, 300.0))
            .with_anchor_mode(PopupAnchor::TopRight);
        let rect = popup.calculate_rect(size);
        assert_eq!(rect.x, 200.0);
        assert_eq!(rect.y, 250.0);

        // TopLeft
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(200.0, 300.0))
            .with_anchor_mode(PopupAnchor::TopLeft);
        let rect = popup.calculate_rect(size);
        assert_eq!(rect.x, 100.0);
        assert_eq!(rect.y, 250.0);

        // Center
        let popup = Popup::new()
            .with_anchor_position(Vec2::new(200.0, 300.0))
            .with_anchor_mode(PopupAnchor::Center);
        let rect = popup.calculate_rect(size);
        assert_eq!(rect.x, 150.0);
        assert_eq!(rect.y, 275.0);
    }

    #[test]
    fn popup_close_requested() {
        let mut popup = Popup::new();
        popup.show();

        // Initially not requested
        assert!(!popup.was_close_requested());

        // Simulate close request
        popup.close_requested = true;
        assert!(popup.was_close_requested());

        // Should be cleared after read
        assert!(!popup.was_close_requested());
    }
}
