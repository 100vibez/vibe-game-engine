//! Dialog widget - modal floating window with title bar, content, and action buttons.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};
use crate::Theme;

/// Result of a dialog action.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogResult {
    /// Dialog confirmed (OK, Yes, etc.).
    Confirmed,
    /// Dialog cancelled (Cancel, No, Close).
    Cancelled,
    /// Custom button clicked.
    Custom(String),
    /// Dialog still open (no result yet).
    Pending,
}

/// Button configuration for dialogs.
#[derive(Debug, Clone)]
pub struct DialogButton {
    /// Button ID (for result matching).
    pub id: String,
    /// Display label.
    pub label: String,
    /// Whether this is the primary/default button.
    pub primary: bool,
    /// Whether pressing Enter activates this button.
    pub is_confirm: bool,
    /// Whether pressing Escape activates this button.
    pub is_cancel: bool,
}

impl DialogButton {
    /// Creates an OK button (Enter key binding).
    #[must_use]
    pub fn ok() -> Self {
        Self {
            id: "ok".into(),
            label: "OK".into(),
            primary: true,
            is_confirm: true,
            is_cancel: false,
        }
    }

    /// Creates a Cancel button (Escape key binding).
    #[must_use]
    pub fn cancel() -> Self {
        Self {
            id: "cancel".into(),
            label: "Cancel".into(),
            primary: false,
            is_confirm: false,
            is_cancel: true,
        }
    }

    /// Creates a custom button.
    pub fn custom(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            primary: false,
            is_confirm: false,
            is_cancel: false,
        }
    }

    /// Sets the button as primary.
    #[must_use]
    pub fn with_primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Sets the button label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets whether Enter activates this button.
    #[must_use]
    pub fn with_confirm(mut self, is_confirm: bool) -> Self {
        self.is_confirm = is_confirm;
        self
    }

    /// Sets whether Escape activates this button.
    #[must_use]
    pub fn with_cancel(mut self, is_cancel: bool) -> Self {
        self.is_cancel = is_cancel;
        self
    }
}

/// Dialog widget - a modal floating window with title bar, content, and action buttons.
///
/// # Example
///
/// ```ignore
/// let dialog = Dialog::new("Confirm Delete")
///     .with_size(300.0, 150.0)
///     .with_button(DialogButton::ok().with_label("Delete"))
///     .with_button(DialogButton::cancel());
/// ```
pub struct Dialog {
    base: WidgetBase,

    // Configuration
    /// Title text displayed in the title bar.
    title: String,
    /// Content widget handle.
    content: Option<WidgetHandle>,
    /// Dialog buttons.
    buttons: Vec<DialogButton>,

    // State
    /// Whether the dialog is visible/open.
    is_visible: bool,
    /// Current position (top-left of dialog).
    position: Vec2,
    /// Dialog size.
    size: Size,
    /// Whether dialog is being dragged.
    dragging: bool,
    /// Offset from mouse to dialog position during drag.
    drag_offset: Vec2,
    /// Current dialog result.
    result: DialogResult,
    /// Hovered button index.
    hovered_button: Option<usize>,
    /// Pressed button index.
    pressed_button: Option<usize>,

    // Appearance
    /// Title bar height.
    pub title_bar_height: f32,
    /// Button area height.
    pub button_area_height: f32,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom title bar color.
    pub title_bar_color: Option<Color>,
    /// Custom border color.
    pub border_color: Option<Color>,
    /// Whether to show backdrop dimming.
    pub show_backdrop: bool,
    /// Backdrop color.
    pub backdrop_color: Color,
    /// Shadow offset.
    pub shadow_offset: Vec2,
    /// Content padding.
    pub padding: f32,
    /// Button spacing.
    pub button_spacing: f32,
    /// Button width.
    pub button_width: f32,
    /// Button height.
    pub button_height: f32,
}

impl Dialog {
    /// Creates a new dialog with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            base: WidgetBase::new("Dialog"),
            title: title.into(),
            content: None,
            buttons: Vec::new(),
            is_visible: false,
            position: Vec2::ZERO,
            size: Size::new(400.0, 300.0),
            dragging: false,
            drag_offset: Vec2::ZERO,
            result: DialogResult::Pending,
            hovered_button: None,
            pressed_button: None,
            title_bar_height: 32.0,
            button_area_height: 52.0,
            background: None,
            title_bar_color: None,
            border_color: None,
            show_backdrop: true,
            backdrop_color: Color::new(0.0, 0.0, 0.0, 0.5),
            shadow_offset: Vec2::new(4.0, 4.0),
            padding: 16.0,
            button_spacing: 8.0,
            button_width: 80.0,
            button_height: 28.0,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the content widget handle.
    #[must_use]
    pub fn with_content(mut self, content: WidgetHandle) -> Self {
        self.content = Some(content);
        self
    }

    /// Sets the dialog size.
    #[must_use]
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    /// Adds a button to the dialog.
    #[must_use]
    pub fn with_button(mut self, button: DialogButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// Adds OK and Cancel buttons.
    #[must_use]
    pub fn with_ok_cancel(self) -> Self {
        self.with_button(DialogButton::ok())
            .with_button(DialogButton::cancel())
    }

    /// Sets whether to show backdrop.
    #[must_use]
    pub fn with_backdrop(mut self, show: bool) -> Self {
        self.show_backdrop = show;
        self
    }

    /// Sets the backdrop color.
    #[must_use]
    pub fn with_backdrop_color(mut self, color: Color) -> Self {
        self.backdrop_color = color;
        self
    }

    /// Sets the title bar height.
    #[must_use]
    pub fn with_title_bar_height(mut self, height: f32) -> Self {
        self.title_bar_height = height;
        self
    }

    /// Sets the button area height.
    #[must_use]
    pub fn with_button_area_height(mut self, height: f32) -> Self {
        self.button_area_height = height;
        self
    }

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the title bar color.
    #[must_use]
    pub fn with_title_bar_color(mut self, color: Color) -> Self {
        self.title_bar_color = Some(color);
        self
    }

    /// Sets the border color.
    #[must_use]
    pub fn with_border_color(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Shows the dialog, centering it on screen.
    pub fn show_centered(&mut self, screen_size: Size) {
        self.position = Vec2::new(
            (screen_size.width - self.size.width) / 2.0,
            (screen_size.height - self.size.height) / 2.0,
        );
        self.is_visible = true;
        self.result = DialogResult::Pending;
        self.dragging = false;
        self.hovered_button = None;
        self.pressed_button = None;
    }

    /// Shows the dialog at a specific position.
    pub fn show_at(&mut self, position: Vec2) {
        self.position = position;
        self.is_visible = true;
        self.result = DialogResult::Pending;
        self.dragging = false;
        self.hovered_button = None;
        self.pressed_button = None;
    }

    /// Hides the dialog.
    pub fn hide(&mut self) {
        self.is_visible = false;
        self.dragging = false;
    }

    /// Returns whether the dialog is visible.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.is_visible
    }

    /// Returns the dialog result.
    #[must_use]
    pub fn result(&self) -> &DialogResult {
        &self.result
    }

    /// Takes the result, resetting it to Pending.
    pub fn take_result(&mut self) -> DialogResult {
        std::mem::replace(&mut self.result, DialogResult::Pending)
    }

    /// Returns the content widget handle.
    #[must_use]
    pub fn content(&self) -> Option<WidgetHandle> {
        self.content
    }

    /// Returns the dialog rect.
    #[must_use]
    pub fn dialog_rect(&self) -> Rect {
        Rect::new(
            self.position.x,
            self.position.y,
            self.size.width,
            self.size.height,
        )
    }

    /// Returns the title bar rect.
    fn title_bar_rect(&self) -> Rect {
        Rect::new(
            self.position.x,
            self.position.y,
            self.size.width,
            self.title_bar_height,
        )
    }

    /// Returns the content area rect.
    #[must_use]
    pub fn content_rect(&self) -> Rect {
        Rect::new(
            self.position.x + self.padding,
            self.position.y + self.title_bar_height + self.padding,
            self.size.width - self.padding * 2.0,
            self.size.height - self.title_bar_height - self.button_area_height - self.padding * 2.0,
        )
    }

    /// Returns the button area rect.
    fn button_area_rect(&self) -> Rect {
        Rect::new(
            self.position.x,
            self.position.y + self.size.height - self.button_area_height,
            self.size.width,
            self.button_area_height,
        )
    }

    /// Returns the rect for a button at the given index.
    fn button_rect(&self, index: usize) -> Rect {
        let button_area = self.button_area_rect();
        let total_buttons = self.buttons.len();
        let total_width = total_buttons as f32 * self.button_width
            + (total_buttons - 1) as f32 * self.button_spacing;

        // Right-align buttons
        let start_x = button_area.x + button_area.width - self.padding - total_width;
        let x = start_x + index as f32 * (self.button_width + self.button_spacing);
        let y = button_area.y + (button_area.height - self.button_height) / 2.0;

        Rect::new(x, y, self.button_width, self.button_height)
    }

    /// Finds the button index at the given position.
    fn button_at_position(&self, position: Vec2) -> Option<usize> {
        self.buttons
            .iter()
            .enumerate()
            .map(|(i, _)| i)
            .find(|&i| self.button_rect(i).contains(position))
    }

    /// Finds the confirm button index.
    fn find_confirm_button(&self) -> Option<usize> {
        self.buttons.iter().position(|b| b.is_confirm)
    }

    /// Finds the cancel button index.
    fn find_cancel_button(&self) -> Option<usize> {
        self.buttons.iter().position(|b| b.is_cancel)
    }

    /// Activates a button by index.
    fn activate_button(&mut self, index: usize) {
        if let Some(button) = self.buttons.get(index) {
            self.result = if button.is_confirm {
                DialogResult::Confirmed
            } else if button.is_cancel {
                DialogResult::Cancelled
            } else {
                DialogResult::Custom(button.id.clone())
            };
            self.is_visible = false;
        }
    }

    /// Clamps dialog position to screen bounds.
    fn clamp_to_screen(&mut self, screen_size: Size) {
        // Keep at least title bar visible
        let min_visible = 50.0;
        self.position.x = self.position.x.clamp(
            min_visible - self.size.width,
            screen_size.width - min_visible,
        );
        self.position.y = self
            .position
            .y
            .clamp(0.0, screen_size.height - self.title_bar_height);
    }

    /// Handles events for the dialog. Returns true if event was consumed.
    pub fn handle_event_at(&mut self, event: &UiEvent, screen_size: Size, _theme: &Theme) -> bool {
        if !self.is_visible {
            return false;
        }

        let dialog_rect = self.dialog_rect();
        let title_bar_rect = self.title_bar_rect();
        let button_area_rect = self.button_area_rect();

        match event {
            UiEvent::MouseButton {
                button: MouseButton::Left,
                state,
                position,
                ..
            } => {
                match state {
                    ButtonState::Pressed => {
                        // Title bar dragging
                        if title_bar_rect.contains(*position) {
                            self.dragging = true;
                            self.drag_offset = *position - self.position;
                            return true;
                        }

                        // Button press
                        if button_area_rect.contains(*position) {
                            if let Some(idx) = self.button_at_position(*position) {
                                self.pressed_button = Some(idx);
                            }
                            return true;
                        }

                        // Click inside dialog - consume but don't close
                        if dialog_rect.contains(*position) {
                            return true;
                        }

                        // Click outside - modal blocks it
                        true
                    }
                    ButtonState::Released => {
                        if self.dragging {
                            self.dragging = false;
                            return true;
                        }

                        // Button release
                        if let Some(pressed_idx) = self.pressed_button.take() {
                            if let Some(hover_idx) = self.button_at_position(*position) {
                                if pressed_idx == hover_idx {
                                    self.activate_button(pressed_idx);
                                }
                            }
                            return true;
                        }

                        true
                    }
                }
            }

            UiEvent::MouseMove { position } => {
                if self.dragging {
                    self.position = *position - self.drag_offset;
                    self.clamp_to_screen(screen_size);
                    return true;
                }

                // Update button hover
                self.hovered_button = self.button_at_position(*position);
                true
            }

            UiEvent::KeyDown { key, .. } => {
                match key {
                    KeyCode::Escape => {
                        if let Some(cancel_idx) = self.find_cancel_button() {
                            self.activate_button(cancel_idx);
                        } else {
                            // No cancel button - just close
                            self.result = DialogResult::Cancelled;
                            self.is_visible = false;
                        }
                        true
                    }
                    KeyCode::Enter => {
                        if let Some(confirm_idx) = self.find_confirm_button() {
                            self.activate_button(confirm_idx);
                        }
                        true
                    }
                    _ => true, // Modal consumes all keys
                }
            }

            // Modal consumes all other events
            _ => true,
        }
    }

    /// Draws the dialog as an overlay.
    pub fn draw_overlay(&self, ctx: &mut DrawContext, screen_size: Size) {
        if !self.is_visible {
            return;
        }

        let theme = ctx.theme;
        let dialog_rect = self.dialog_rect();

        // 1. Draw backdrop
        if self.show_backdrop {
            let backdrop_rect = Rect::new(0.0, 0.0, screen_size.width, screen_size.height);
            ctx.rect(backdrop_rect, self.backdrop_color);
        }

        // 2. Draw shadow
        let shadow_rect = Rect::new(
            dialog_rect.x + self.shadow_offset.x,
            dialog_rect.y + self.shadow_offset.y,
            dialog_rect.width,
            dialog_rect.height,
        );
        ctx.rounded_rect(
            shadow_rect,
            Color::new(0.0, 0.0, 0.0, 0.4),
            theme.border_radius,
        );

        // 3. Draw dialog background
        let bg_color = self.background.unwrap_or(theme.background);
        ctx.rounded_rect(dialog_rect, bg_color, theme.border_radius);

        // 4. Draw title bar
        self.draw_title_bar(ctx, theme);

        // 5. Draw button area separator
        let button_area = self.button_area_rect();
        let separator_rect = Rect::new(
            button_area.x + self.padding,
            button_area.y,
            button_area.width - self.padding * 2.0,
            1.0,
        );
        ctx.rect(separator_rect, theme.border);

        // 6. Draw buttons
        self.draw_buttons(ctx, theme);

        // 7. Draw border
        let border_color = self.border_color.unwrap_or(theme.border);
        ctx.rounded_rect_outline(dialog_rect, border_color, 1.0, theme.border_radius);
    }

    /// Draws the title bar.
    fn draw_title_bar(&self, ctx: &mut DrawContext, theme: &Theme) {
        let title_rect = self.title_bar_rect();

        // Title bar background
        let title_bg = self.title_bar_color.unwrap_or(theme.background_secondary);

        // Draw rounded top corners only
        ctx.rounded_rect(
            Rect::new(
                title_rect.x,
                title_rect.y,
                title_rect.width,
                title_rect.height + theme.border_radius,
            ),
            title_bg,
            theme.border_radius,
        );
        // Cover the bottom rounded part
        ctx.rect(
            Rect::new(
                title_rect.x,
                title_rect.y + title_rect.height - theme.border_radius,
                title_rect.width,
                theme.border_radius,
            ),
            title_bg,
        );

        // Title bar bottom border
        ctx.rect(
            Rect::new(
                title_rect.x,
                title_rect.y + title_rect.height - 1.0,
                title_rect.width,
                1.0,
            ),
            theme.border,
        );

        // Title text
        let font_size = theme.font_size;
        let text_y = title_rect.y + (title_rect.height - font_size) / 2.0;
        ctx.text(
            &self.title,
            Vec2::new(title_rect.x + self.padding, text_y),
            font_size,
            theme.foreground,
        );
    }

    /// Draws the buttons.
    fn draw_buttons(&self, ctx: &mut DrawContext, theme: &Theme) {
        let font_size = theme.font_size_small;

        for (i, button) in self.buttons.iter().enumerate() {
            let rect = self.button_rect(i);
            let is_hovered = self.hovered_button == Some(i);
            let is_pressed = self.pressed_button == Some(i);

            // Button background
            let bg_color = if is_pressed {
                theme.background_active
            } else if is_hovered {
                theme.background_hover
            } else if button.primary {
                theme.accent
            } else {
                theme.background_secondary
            };

            ctx.rounded_rect(rect, bg_color, theme.border_radius_small);

            // Button border (for non-primary buttons)
            if !button.primary && !is_hovered && !is_pressed {
                ctx.rounded_rect_outline(rect, theme.border, 1.0, theme.border_radius_small);
            }

            // Button text
            let text_width = button.label.len() as f32 * font_size * 0.6;
            let text_x = rect.x + (rect.width - text_width) / 2.0;
            let text_y = rect.y + (rect.height - font_size) / 2.0;

            let text_color = if button.primary || is_pressed {
                Color::WHITE
            } else {
                theme.foreground
            };

            ctx.text(
                &button.label,
                Vec2::new(text_x, text_y),
                font_size,
                text_color,
            );
        }
    }
}

impl Default for Dialog {
    fn default() -> Self {
        Self::new("Dialog")
    }
}

impl Widget for Dialog {
    fn handle(&self) -> WidgetHandle {
        self.base.handle
    }

    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut WidgetBase {
        &mut self.base
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        self.size
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, _event: &UiEvent) -> EventResponse {
        // Events are handled via handle_event_at() called by DialogManager
        EventResponse::Ignored
    }

    fn draw(&self, _ctx: &mut DrawContext) {
        // Drawing is handled via draw_overlay() called by DialogManager
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dialog_button_ok() {
        let button = DialogButton::ok();
        assert_eq!(button.id, "ok");
        assert_eq!(button.label, "OK");
        assert!(button.primary);
        assert!(button.is_confirm);
        assert!(!button.is_cancel);
    }

    #[test]
    fn test_dialog_button_cancel() {
        let button = DialogButton::cancel();
        assert_eq!(button.id, "cancel");
        assert_eq!(button.label, "Cancel");
        assert!(!button.primary);
        assert!(!button.is_confirm);
        assert!(button.is_cancel);
    }

    #[test]
    fn test_dialog_button_custom() {
        let button = DialogButton::custom("save", "Save");
        assert_eq!(button.id, "save");
        assert_eq!(button.label, "Save");
        assert!(!button.primary);
        assert!(!button.is_confirm);
        assert!(!button.is_cancel);
    }

    #[test]
    fn test_dialog_button_builder() {
        let button = DialogButton::custom("delete", "Delete")
            .with_primary(true)
            .with_confirm(true);
        assert!(button.primary);
        assert!(button.is_confirm);
    }

    #[test]
    fn test_dialog_new() {
        let dialog = Dialog::new("Test Dialog");
        assert_eq!(dialog.title, "Test Dialog");
        assert!(!dialog.is_visible);
        assert!(dialog.buttons.is_empty());
        assert_eq!(dialog.result, DialogResult::Pending);
    }

    #[test]
    fn test_dialog_builder() {
        let dialog = Dialog::new("Test")
            .with_size(500.0, 400.0)
            .with_button(DialogButton::ok())
            .with_button(DialogButton::cancel())
            .with_backdrop(true);

        assert_eq!(dialog.size.width, 500.0);
        assert_eq!(dialog.size.height, 400.0);
        assert_eq!(dialog.buttons.len(), 2);
        assert!(dialog.show_backdrop);
    }

    #[test]
    fn test_dialog_with_ok_cancel() {
        let dialog = Dialog::new("Confirm").with_ok_cancel();
        assert_eq!(dialog.buttons.len(), 2);
        assert!(dialog.buttons[0].is_confirm);
        assert!(dialog.buttons[1].is_cancel);
    }

    #[test]
    fn test_dialog_show_centered() {
        let mut dialog = Dialog::new("Test").with_size(400.0, 300.0);
        dialog.show_centered(Size::new(1000.0, 800.0));

        assert!(dialog.is_visible);
        assert_eq!(dialog.position.x, 300.0); // (1000 - 400) / 2
        assert_eq!(dialog.position.y, 250.0); // (800 - 300) / 2
        assert_eq!(dialog.result, DialogResult::Pending);
    }

    #[test]
    fn test_dialog_hide() {
        let mut dialog = Dialog::new("Test");
        dialog.show_centered(Size::new(800.0, 600.0));
        assert!(dialog.is_visible);

        dialog.hide();
        assert!(!dialog.is_visible);
    }

    #[test]
    fn test_dialog_rects() {
        let dialog = Dialog::new("Test").with_size(400.0, 300.0);

        // Manually set position for testing
        let mut dialog = dialog;
        dialog.position = Vec2::new(100.0, 50.0);

        let dialog_rect = dialog.dialog_rect();
        assert_eq!(dialog_rect.x, 100.0);
        assert_eq!(dialog_rect.y, 50.0);
        assert_eq!(dialog_rect.width, 400.0);
        assert_eq!(dialog_rect.height, 300.0);

        let title_rect = dialog.title_bar_rect();
        assert_eq!(title_rect.x, 100.0);
        assert_eq!(title_rect.y, 50.0);
        assert_eq!(title_rect.height, dialog.title_bar_height);
    }

    #[test]
    fn test_dialog_find_buttons() {
        let dialog = Dialog::new("Test")
            .with_button(DialogButton::custom("save", "Save").with_confirm(true))
            .with_button(DialogButton::cancel());

        assert_eq!(dialog.find_confirm_button(), Some(0));
        assert_eq!(dialog.find_cancel_button(), Some(1));
    }

    #[test]
    fn test_dialog_activate_button() {
        let mut dialog = Dialog::new("Test")
            .with_button(DialogButton::ok())
            .with_button(DialogButton::cancel());
        dialog.show_centered(Size::new(800.0, 600.0));

        dialog.activate_button(0);
        assert_eq!(dialog.result, DialogResult::Confirmed);
        assert!(!dialog.is_visible);
    }

    #[test]
    fn test_dialog_activate_cancel() {
        let mut dialog = Dialog::new("Test")
            .with_button(DialogButton::ok())
            .with_button(DialogButton::cancel());
        dialog.show_centered(Size::new(800.0, 600.0));

        dialog.activate_button(1);
        assert_eq!(dialog.result, DialogResult::Cancelled);
        assert!(!dialog.is_visible);
    }

    #[test]
    fn test_dialog_activate_custom() {
        let mut dialog = Dialog::new("Test").with_button(DialogButton::custom("delete", "Delete"));
        dialog.show_centered(Size::new(800.0, 600.0));

        dialog.activate_button(0);
        assert_eq!(dialog.result, DialogResult::Custom("delete".into()));
        assert!(!dialog.is_visible);
    }

    #[test]
    fn test_dialog_take_result() {
        let mut dialog = Dialog::new("Test").with_button(DialogButton::ok());
        dialog.show_centered(Size::new(800.0, 600.0));
        dialog.activate_button(0);

        let result = dialog.take_result();
        assert_eq!(result, DialogResult::Confirmed);
        assert_eq!(dialog.result, DialogResult::Pending);
    }

    #[test]
    fn test_dialog_clamp_to_screen() {
        let mut dialog = Dialog::new("Test").with_size(400.0, 300.0);

        // Position off screen to the left
        dialog.position = Vec2::new(-500.0, 100.0);
        dialog.clamp_to_screen(Size::new(800.0, 600.0));
        assert!(dialog.position.x >= -350.0); // min_visible - width

        // Position off screen to the right
        dialog.position = Vec2::new(900.0, 100.0);
        dialog.clamp_to_screen(Size::new(800.0, 600.0));
        assert!(dialog.position.x <= 750.0); // width - min_visible

        // Position off screen at bottom
        dialog.position = Vec2::new(100.0, 700.0);
        dialog.clamp_to_screen(Size::new(800.0, 600.0));
        assert!(dialog.position.y <= 600.0 - dialog.title_bar_height);
    }
}
