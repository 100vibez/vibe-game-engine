//! Dropdown widget - a selection control with expandable options list.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// A dropdown selection widget.
///
/// Displays a button showing the current selection. When clicked,
/// expands to show a list of options that can be selected.
///
/// # Example
///
/// ```ignore
/// let dropdown = Dropdown::new()
///     .with_options(vec!["Option 1", "Option 2", "Option 3"])
///     .with_selected(0);
/// ```
pub struct Dropdown {
    base: WidgetBase,
    /// List of option labels.
    options: Vec<String>,
    /// Currently selected option index.
    selected: usize,
    /// Whether the dropdown is currently open.
    is_open: bool,
    /// Index of currently hovered option (when open).
    hovered_option: Option<usize>,
    /// Whether the closed button is hovered.
    is_hovered: bool,
    /// Placeholder text when no selection.
    placeholder: String,
    /// Custom background color.
    background: Option<Color>,
    /// Custom text color.
    text_color: Option<Color>,
    /// Whether selection changed since last check.
    changed: bool,
}

impl Default for Dropdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Dropdown {
    /// Creates a new empty dropdown.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Dropdown"),
            options: Vec::new(),
            selected: 0,
            is_open: false,
            hovered_option: None,
            is_hovered: false,
            placeholder: "Select...".to_string(),
            background: None,
            text_color: None,
            changed: false,
        }
    }

    /// Sets the options for the dropdown.
    #[must_use]
    pub fn with_options(mut self, options: Vec<impl Into<String>>) -> Self {
        self.options = options.into_iter().map(std::convert::Into::into).collect();
        self
    }

    /// Sets the initially selected option index.
    #[must_use]
    pub fn with_selected(mut self, index: usize) -> Self {
        self.selected = index.min(self.options.len().saturating_sub(1));
        self
    }

    /// Sets the placeholder text shown when no option is selected.
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets a custom background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets a custom text color.
    #[must_use]
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Returns the list of options.
    #[must_use]
    pub fn options(&self) -> &[String] {
        &self.options
    }

    /// Sets the options.
    pub fn set_options(&mut self, options: Vec<impl Into<String>>) {
        self.options = options.into_iter().map(std::convert::Into::into).collect();
        if self.selected >= self.options.len() {
            self.selected = self.options.len().saturating_sub(1);
        }
    }

    /// Returns the currently selected index.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Returns the currently selected option text, if any.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.options
            .get(self.selected)
            .map(std::string::String::as_str)
    }

    /// Sets the selected index.
    pub fn set_selected(&mut self, index: usize) {
        let new_selected = index.min(self.options.len().saturating_sub(1));
        if new_selected != self.selected {
            self.selected = new_selected;
            self.changed = true;
        }
    }

    /// Returns true if the selection changed since last call to `take_changed`.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.changed
    }

    /// Returns and clears the changed flag.
    pub fn take_changed(&mut self) -> bool {
        let was_changed = self.changed;
        self.changed = false;
        was_changed
    }

    /// Returns whether the dropdown is currently open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Opens the dropdown.
    pub fn open(&mut self) {
        self.is_open = true;
        self.hovered_option = Some(self.selected);
    }

    /// Closes the dropdown.
    pub fn close(&mut self) {
        self.is_open = false;
        self.hovered_option = None;
    }

    /// Toggles the dropdown open/closed state.
    pub fn toggle(&mut self) {
        if self.is_open {
            self.close();
        } else {
            self.open();
        }
    }

    /// Returns the rect for the dropdown button (closed state).
    fn button_rect(&self) -> Rect {
        self.base.rect
    }

    /// Returns the rect for the options list (open state).
    fn options_rect(&self, item_height: f32) -> Rect {
        let button = self.button_rect();
        let list_height = self.options.len() as f32 * item_height;
        Rect::new(
            button.x,
            button.y + button.height,
            button.width,
            list_height,
        )
    }

    /// Returns the rect for a specific option item.
    fn option_rect(&self, index: usize, item_height: f32) -> Rect {
        let options = self.options_rect(item_height);
        Rect::new(
            options.x,
            options.y + index as f32 * item_height,
            options.width,
            item_height,
        )
    }

    /// Draws a small downward-pointing arrow.
    fn draw_arrow(&self, ctx: &mut DrawContext, x: f32, y: f32, size: f32, color: Color) {
        let _ = self; // Reserved for future style configuration
                      // Draw a simple chevron/arrow using small rectangles
        let half = size / 2.0;
        let thickness = 2.0;

        // Left part of chevron (angled down-left)
        ctx.rect(Rect::new(x, y + half - thickness, half, thickness), color);
        // Right part of chevron (angled down-right)
        ctx.rect(
            Rect::new(x + half, y + half - thickness, half, thickness),
            color,
        );
    }
}

impl Widget for Dropdown {
    impl_widget_base!(Dropdown);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        // Dropdown size: enough for text + arrow + padding
        let font_size = ctx.theme.font_size;
        let padding = ctx.theme.spacing_md * 2.0;
        let arrow_space = 24.0;
        let min_width = 120.0;

        let text = self.selected_text().unwrap_or(&self.placeholder);
        let char_width = font_size * 0.6;
        let text_width = text.len() as f32 * char_width;

        Size::new(
            (text_width + padding * 2.0 + arrow_space).max(min_width),
            font_size + padding,
        )
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        let rect = self.button_rect();
        let item_height = 24.0;

        match event {
            UiEvent::MouseMove { position } => {
                let was_hovered = self.is_hovered;
                self.is_hovered = rect.contains(*position);

                if self.is_open {
                    let options_rect = self.options_rect(item_height);
                    if options_rect.contains(*position) {
                        // Find which option is hovered
                        let relative_y = position.y - options_rect.y;
                        let index = (relative_y / item_height) as usize;
                        if index < self.options.len() {
                            self.hovered_option = Some(index);
                        }
                    } else {
                        self.hovered_option = None;
                    }
                }

                if was_hovered == self.is_hovered {
                    EventResponse::Ignored
                } else {
                    EventResponse::Handled
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                ..
            } => {
                if self.is_open {
                    let options_rect = self.options_rect(item_height);
                    if options_rect.contains(*position) {
                        // Click on an option
                        let relative_y = position.y - options_rect.y;
                        let index = (relative_y / item_height) as usize;
                        if index < self.options.len() {
                            self.set_selected(index);
                        }
                        self.close();
                        return EventResponse::Handled;
                    } else if rect.contains(*position) {
                        // Click on button while open - close it
                        self.close();
                        return EventResponse::Handled;
                    }
                    // Click outside - close
                    self.close();
                    return EventResponse::Handled;
                } else if rect.contains(*position) {
                    // Click on closed dropdown - open it
                    self.open();
                    return EventResponse::Handled;
                }

                EventResponse::Ignored
            }

            UiEvent::KeyDown { key, .. } => {
                use crate::event::KeyCode;

                if self.is_open {
                    match key {
                        KeyCode::Escape => {
                            self.close();
                            return EventResponse::Handled;
                        }
                        KeyCode::Enter => {
                            if let Some(hovered) = self.hovered_option {
                                self.set_selected(hovered);
                            }
                            self.close();
                            return EventResponse::Handled;
                        }
                        KeyCode::Up => {
                            if let Some(current) = self.hovered_option {
                                if current > 0 {
                                    self.hovered_option = Some(current - 1);
                                }
                            } else {
                                self.hovered_option = Some(self.selected);
                            }
                            return EventResponse::Handled;
                        }
                        KeyCode::Down => {
                            if let Some(current) = self.hovered_option {
                                if current + 1 < self.options.len() {
                                    self.hovered_option = Some(current + 1);
                                }
                            } else {
                                self.hovered_option = Some(self.selected);
                            }
                            return EventResponse::Handled;
                        }
                        _ => {}
                    }
                }

                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let rect = self.button_rect();
        let padding = 8.0;
        let font_size = theme.font_size;
        let item_height = 24.0;
        let arrow_size = 8.0;

        // Button background
        let bg_color = if self.is_hovered || self.is_open {
            self.background.unwrap_or(theme.background_hover)
        } else {
            self.background.unwrap_or(theme.background_secondary)
        };
        ctx.rounded_rect(rect, bg_color, theme.border_radius_small);

        // Button border
        let border_color = if self.is_open {
            theme.accent
        } else {
            theme.border
        };
        ctx.rounded_rect_outline(rect, border_color, 1.0, theme.border_radius_small);

        // Selected text or placeholder
        let text = self.selected_text().unwrap_or(&self.placeholder);
        let text_color = self.text_color.unwrap_or(theme.foreground);
        let text_y = rect.y + (rect.height - font_size) / 2.0;
        ctx.text(
            text,
            Vec2::new(rect.x + padding, text_y),
            font_size,
            text_color,
        );

        // Dropdown arrow
        let arrow_x = rect.x + rect.width - padding - arrow_size;
        let arrow_y = rect.y + (rect.height - arrow_size) / 2.0;
        self.draw_arrow(
            ctx,
            arrow_x,
            arrow_y,
            arrow_size,
            theme.foreground_secondary,
        );

        // Draw options list if open
        if self.is_open && !self.options.is_empty() {
            let options_rect = self.options_rect(item_height);

            // Options background with shadow
            let shadow_color = Color::new(0.0, 0.0, 0.0, 0.3);
            let shadow_rect = Rect::new(
                options_rect.x + 2.0,
                options_rect.y + 2.0,
                options_rect.width,
                options_rect.height,
            );
            ctx.rounded_rect(shadow_rect, shadow_color, theme.border_radius_small);
            ctx.rounded_rect(options_rect, theme.background, theme.border_radius_small);
            ctx.rounded_rect_outline(options_rect, theme.border, 1.0, theme.border_radius_small);

            // Draw each option
            for (i, option) in self.options.iter().enumerate() {
                let option_rect = self.option_rect(i, item_height);
                let is_selected = i == self.selected;
                let is_hovered = self.hovered_option == Some(i);

                // Option background
                if is_hovered {
                    ctx.rect(option_rect, theme.accent);
                } else if is_selected {
                    ctx.rect(option_rect, theme.background_active);
                }

                // Option text
                let option_text_color = if is_hovered {
                    Color::new(1.0, 1.0, 1.0, 1.0) // White
                } else {
                    theme.foreground
                };
                let option_text_y = option_rect.y + (option_rect.height - font_size) / 2.0;
                ctx.text(
                    option,
                    Vec2::new(option_rect.x + padding, option_text_y),
                    font_size,
                    option_text_color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dropdown_new() {
        let dropdown = Dropdown::new();
        assert!(dropdown.options().is_empty());
        assert_eq!(dropdown.selected(), 0);
        assert!(!dropdown.is_open());
    }

    #[test]
    fn test_dropdown_with_options() {
        let dropdown = Dropdown::new()
            .with_options(vec!["A", "B", "C"])
            .with_selected(1);

        assert_eq!(dropdown.options().len(), 3);
        assert_eq!(dropdown.selected(), 1);
        assert_eq!(dropdown.selected_text(), Some("B"));
    }

    #[test]
    fn test_dropdown_set_selected() {
        let mut dropdown = Dropdown::new().with_options(vec!["A", "B", "C"]);

        dropdown.set_selected(2);
        assert_eq!(dropdown.selected(), 2);
        assert!(dropdown.take_changed());
        assert!(!dropdown.is_changed());
    }

    #[test]
    fn test_dropdown_open_close() {
        let mut dropdown = Dropdown::new();

        assert!(!dropdown.is_open());
        dropdown.open();
        assert!(dropdown.is_open());
        dropdown.close();
        assert!(!dropdown.is_open());
    }

    #[test]
    fn test_dropdown_toggle() {
        let mut dropdown = Dropdown::new();

        dropdown.toggle();
        assert!(dropdown.is_open());
        dropdown.toggle();
        assert!(!dropdown.is_open());
    }

    #[test]
    fn test_dropdown_selected_bounds() {
        let dropdown = Dropdown::new()
            .with_options(vec!["A", "B"])
            .with_selected(10); // Out of bounds

        assert_eq!(dropdown.selected(), 1); // Should clamp to max valid index
    }
}
