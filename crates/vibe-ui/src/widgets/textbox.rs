//! `TextBox` widget - single-line text input.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// A single-line text input widget.
pub struct TextBox {
    base: WidgetBase,
    /// The current text content.
    text: String,
    /// Placeholder text shown when empty.
    placeholder: String,
    /// Current cursor position (character index).
    cursor_pos: usize,
    /// Selection start position (None if no selection).
    selection_start: Option<usize>,
    /// Whether the textbox currently has focus.
    focused: bool,
    /// Whether the textbox is currently hovered.
    hovered: bool,
    /// Cursor blink timer (for animation).
    cursor_blink_timer: f32,
    /// Whether the text was modified since last check.
    modified: bool,
    /// Whether Enter was pressed (for submit callback).
    submitted: bool,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom placeholder color.
    pub placeholder_color: Option<Color>,
    /// Custom border color.
    pub border_color: Option<Color>,
}

impl TextBox {
    /// Creates a new empty textbox.
    #[must_use]
    pub fn new() -> Self {
        let mut base = WidgetBase::new("TextBox");
        base.focusable = true;

        Self {
            base,
            text: String::new(),
            placeholder: String::new(),
            cursor_pos: 0,
            selection_start: None,
            focused: false,
            hovered: false,
            cursor_blink_timer: 0.0,
            modified: false,
            submitted: false,
            background: None,
            text_color: None,
            placeholder_color: None,
            border_color: None,
        }
    }

    /// Creates a new textbox with initial text.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self.cursor_pos = self.text.len();
        self
    }

    /// Sets the placeholder text.
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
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

    /// Sets a custom placeholder color.
    #[must_use]
    pub fn with_placeholder_color(mut self, color: Color) -> Self {
        self.placeholder_color = Some(color);
        self
    }

    /// Sets a custom border color.
    #[must_use]
    pub fn with_border_color(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Returns the current text content.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the text content.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor_pos = self.cursor_pos.min(self.text.len());
        self.clear_selection();
    }

    /// Returns the placeholder text.
    #[must_use]
    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    /// Sets the placeholder text.
    pub fn set_placeholder(&mut self, placeholder: impl Into<String>) {
        self.placeholder = placeholder.into();
    }

    /// Returns `true` if the textbox is focused.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Returns `true` if the textbox is hovered.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Returns `true` if the text was modified since last check.
    ///
    /// This clears the modified flag.
    pub fn was_modified(&mut self) -> bool {
        let modified = self.modified;
        self.modified = false;
        modified
    }

    /// Returns `true` if Enter was pressed since last check.
    ///
    /// This clears the submitted flag.
    pub fn was_submitted(&mut self) -> bool {
        let submitted = self.submitted;
        self.submitted = false;
        submitted
    }

    /// Returns the current cursor position.
    #[must_use]
    pub fn cursor_position(&self) -> usize {
        self.cursor_pos
    }

    /// Sets the cursor position.
    pub fn set_cursor_position(&mut self, pos: usize) {
        self.cursor_pos = pos.min(self.text.len());
    }

    /// Returns the selection range, if any.
    #[must_use]
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.selection_start.map(|start| {
            if start < self.cursor_pos {
                (start, self.cursor_pos)
            } else {
                (self.cursor_pos, start)
            }
        })
    }

    /// Clears the current selection.
    pub fn clear_selection(&mut self) {
        self.selection_start = None;
    }

    /// Selects all text.
    pub fn select_all(&mut self) {
        if !self.text.is_empty() {
            self.selection_start = Some(0);
            self.cursor_pos = self.text.len();
        }
    }

    /// Returns the selected text, if any.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|(start, end)| &self.text[start..end])
    }

    /// Deletes the selected text and returns it.
    fn delete_selection(&mut self) -> Option<String> {
        if let Some((start, end)) = self.selection() {
            let deleted = self.text[start..end].to_string();
            self.text.replace_range(start..end, "");
            self.cursor_pos = start;
            self.selection_start = None;
            self.modified = true;
            Some(deleted)
        } else {
            None
        }
    }

    /// Inserts a character at the cursor position.
    fn insert_char(&mut self, c: char) {
        // Delete selection first if present
        self.delete_selection();

        self.text.insert(self.cursor_pos, c);
        self.cursor_pos += c.len_utf8();
        self.modified = true;
        self.reset_cursor_blink();
    }

    /// Inserts a string at the cursor position.
    /// Used for clipboard paste operations.
    #[allow(dead_code)] // Reserved for clipboard paste functionality
    fn insert_str(&mut self, s: &str) {
        // Delete selection first if present
        self.delete_selection();

        self.text.insert_str(self.cursor_pos, s);
        self.cursor_pos += s.len();
        self.modified = true;
        self.reset_cursor_blink();
    }

    /// Deletes the character before the cursor (backspace).
    fn delete_backward(&mut self) {
        if self.delete_selection().is_some() {
            return;
        }

        if self.cursor_pos > 0 {
            // Find the start of the previous character
            let prev_char_boundary = self.text[..self.cursor_pos]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);

            self.text.remove(prev_char_boundary);
            self.cursor_pos = prev_char_boundary;
            self.modified = true;
            self.reset_cursor_blink();
        }
    }

    /// Deletes the character after the cursor (delete).
    fn delete_forward(&mut self) {
        if self.delete_selection().is_some() {
            return;
        }

        if self.cursor_pos < self.text.len() {
            self.text.remove(self.cursor_pos);
            self.modified = true;
            self.reset_cursor_blink();
        }
    }

    /// Moves the cursor left.
    fn move_left(&mut self, extend_selection: bool) {
        if extend_selection && self.selection_start.is_none() {
            self.selection_start = Some(self.cursor_pos);
        } else if !extend_selection {
            self.clear_selection();
        }

        if self.cursor_pos > 0 {
            // Find the start of the previous character
            let prev_char_boundary = self.text[..self.cursor_pos]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);

            self.cursor_pos = prev_char_boundary;
            self.reset_cursor_blink();
        }
    }

    /// Moves the cursor right.
    fn move_right(&mut self, extend_selection: bool) {
        if extend_selection && self.selection_start.is_none() {
            self.selection_start = Some(self.cursor_pos);
        } else if !extend_selection {
            self.clear_selection();
        }

        if self.cursor_pos < self.text.len() {
            // Find the end of the current character
            let next_char_boundary = self.text[self.cursor_pos..]
                .char_indices()
                .nth(1)
                .map_or(self.text.len(), |(i, _)| self.cursor_pos + i);

            self.cursor_pos = next_char_boundary;
            self.reset_cursor_blink();
        }
    }

    /// Moves the cursor to the start.
    fn move_home(&mut self, extend_selection: bool) {
        if extend_selection && self.selection_start.is_none() {
            self.selection_start = Some(self.cursor_pos);
        } else if !extend_selection {
            self.clear_selection();
        }

        self.cursor_pos = 0;
        self.reset_cursor_blink();
    }

    /// Moves the cursor to the end.
    fn move_end(&mut self, extend_selection: bool) {
        if extend_selection && self.selection_start.is_none() {
            self.selection_start = Some(self.cursor_pos);
        } else if !extend_selection {
            self.clear_selection();
        }

        self.cursor_pos = self.text.len();
        self.reset_cursor_blink();
    }

    /// Resets the cursor blink timer.
    fn reset_cursor_blink(&mut self) {
        self.cursor_blink_timer = 0.0;
    }

    /// Updates the cursor blink timer.
    pub fn update(&mut self, delta_time: f32) {
        if self.focused {
            self.cursor_blink_timer += delta_time;
            // Blink period: 1 second (0.5s on, 0.5s off)
            if self.cursor_blink_timer >= 1.0 {
                self.cursor_blink_timer -= 1.0;
            }
        }
    }

    /// Returns `true` if the cursor should be visible (blink state).
    fn cursor_visible(&self) -> bool {
        self.focused && self.cursor_blink_timer < 0.5
    }

    /// Calculates the character index at a given x position.
    fn char_index_at_x(&self, x: f32, font_size: f32) -> usize {
        let char_width = font_size * 0.6;
        let relative_x = x - self.base.rect.x - 8.0; // Subtract padding

        if relative_x <= 0.0 {
            return 0;
        }

        let char_index = (relative_x / char_width).floor() as usize;
        char_index.min(self.text.chars().count())
    }

    /// Converts a character index to a byte position.
    fn char_to_byte_pos(&self, char_index: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_index)
            .map_or(self.text.len(), |(i, _)| i)
    }

    /// Converts a key code to a character, if applicable.
    fn key_to_char(key: KeyCode, shift: bool) -> Option<char> {
        match key {
            KeyCode::A => Some(if shift { 'A' } else { 'a' }),
            KeyCode::B => Some(if shift { 'B' } else { 'b' }),
            KeyCode::C => Some(if shift { 'C' } else { 'c' }),
            KeyCode::D => Some(if shift { 'D' } else { 'd' }),
            KeyCode::E => Some(if shift { 'E' } else { 'e' }),
            KeyCode::F => Some(if shift { 'F' } else { 'f' }),
            KeyCode::G => Some(if shift { 'G' } else { 'g' }),
            KeyCode::H => Some(if shift { 'H' } else { 'h' }),
            KeyCode::I => Some(if shift { 'I' } else { 'i' }),
            KeyCode::J => Some(if shift { 'J' } else { 'j' }),
            KeyCode::K => Some(if shift { 'K' } else { 'k' }),
            KeyCode::L => Some(if shift { 'L' } else { 'l' }),
            KeyCode::M => Some(if shift { 'M' } else { 'm' }),
            KeyCode::N => Some(if shift { 'N' } else { 'n' }),
            KeyCode::O => Some(if shift { 'O' } else { 'o' }),
            KeyCode::P => Some(if shift { 'P' } else { 'p' }),
            KeyCode::Q => Some(if shift { 'Q' } else { 'q' }),
            KeyCode::R => Some(if shift { 'R' } else { 'r' }),
            KeyCode::S => Some(if shift { 'S' } else { 's' }),
            KeyCode::T => Some(if shift { 'T' } else { 't' }),
            KeyCode::U => Some(if shift { 'U' } else { 'u' }),
            KeyCode::V => Some(if shift { 'V' } else { 'v' }),
            KeyCode::W => Some(if shift { 'W' } else { 'w' }),
            KeyCode::X => Some(if shift { 'X' } else { 'x' }),
            KeyCode::Y => Some(if shift { 'Y' } else { 'y' }),
            KeyCode::Z => Some(if shift { 'Z' } else { 'z' }),
            KeyCode::Key0 => Some(if shift { ')' } else { '0' }),
            KeyCode::Key1 => Some(if shift { '!' } else { '1' }),
            KeyCode::Key2 => Some(if shift { '@' } else { '2' }),
            KeyCode::Key3 => Some(if shift { '#' } else { '3' }),
            KeyCode::Key4 => Some(if shift { '$' } else { '4' }),
            KeyCode::Key5 => Some(if shift { '%' } else { '5' }),
            KeyCode::Key6 => Some(if shift { '^' } else { '6' }),
            KeyCode::Key7 => Some(if shift { '&' } else { '7' }),
            KeyCode::Key8 => Some(if shift { '*' } else { '8' }),
            KeyCode::Key9 => Some(if shift { '(' } else { '9' }),
            KeyCode::Space => Some(' '),
            _ => None,
        }
    }
}

impl Default for TextBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TextBox {
    impl_widget_base!(TextBox);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        let font_size = ctx.theme.font_size;
        let padding = ctx.theme.spacing_md;

        // Default width for text input
        let min_width = 150.0;
        let height = font_size + padding * 2.0;

        Size::new(min_width, height)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                self.hovered = self.base.rect.contains(*position);
                EventResponse::Handled
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let inside = self.base.rect.contains(*position);

                if inside {
                    self.focused = true;
                    self.reset_cursor_blink();

                    // Calculate cursor position from click
                    let font_size = 14.0; // Use default, ideally from context
                    let char_index = self.char_index_at_x(position.x, font_size);
                    self.cursor_pos = self.char_to_byte_pos(char_index);
                    self.clear_selection();

                    log::debug!(
                        "TextBox focused, cursor at {} (char {})",
                        self.cursor_pos,
                        char_index
                    );
                    EventResponse::Handled
                } else {
                    if self.focused {
                        self.focused = false;
                        log::debug!("TextBox lost focus");
                    }
                    EventResponse::Ignored
                }
            }

            UiEvent::KeyDown { key, modifiers } if self.focused => {
                match key {
                    KeyCode::Backspace => {
                        self.delete_backward();
                        EventResponse::Handled
                    }
                    KeyCode::Delete => {
                        self.delete_forward();
                        EventResponse::Handled
                    }
                    KeyCode::Left => {
                        self.move_left(modifiers.shift);
                        EventResponse::Handled
                    }
                    KeyCode::Right => {
                        self.move_right(modifiers.shift);
                        EventResponse::Handled
                    }
                    KeyCode::Home => {
                        self.move_home(modifiers.shift);
                        EventResponse::Handled
                    }
                    KeyCode::End => {
                        self.move_end(modifiers.shift);
                        EventResponse::Handled
                    }
                    KeyCode::Enter => {
                        self.submitted = true;
                        log::debug!("TextBox submitted: '{}'", self.text);
                        EventResponse::Handled
                    }
                    KeyCode::Escape => {
                        self.focused = false;
                        self.clear_selection();
                        EventResponse::Handled
                    }
                    KeyCode::A if modifiers.ctrl || modifiers.logo => {
                        self.select_all();
                        EventResponse::Handled
                    }
                    _ => {
                        // Try to convert to character
                        if let Some(c) = Self::key_to_char(*key, modifiers.shift) {
                            self.insert_char(c);
                            EventResponse::Handled
                        } else {
                            EventResponse::Ignored
                        }
                    }
                }
            }

            UiEvent::CharInput { char } if self.focused => {
                // Handle character input (preferred over KeyDown for text)
                if char.is_control() {
                    EventResponse::Ignored
                } else {
                    self.insert_char(*char);
                    EventResponse::Handled
                }
            }

            UiEvent::FocusGained => {
                self.focused = true;
                self.reset_cursor_blink();
                EventResponse::Handled
            }

            UiEvent::FocusLost => {
                self.focused = false;
                self.hovered = false;
                self.clear_selection();
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;
        let padding = theme.spacing_md;
        let font_size = theme.font_size;

        // Determine background color based on state
        let bg_color = if self.base.enabled {
            self.background.unwrap_or(theme.background_secondary)
        } else {
            theme.background_active
        };

        // Determine border color based on state
        let border_color = if self.focused {
            theme.border_focus
        } else if self.hovered {
            theme.accent_hover
        } else {
            self.border_color.unwrap_or(theme.border)
        };

        // Draw background
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Draw border
        ctx.rounded_rect_outline(rect, border_color, theme.border_width, theme.border_radius);

        // Calculate text area
        let text_x = rect.x + padding;
        let text_y = rect.y + (rect.height - font_size) * 0.5;
        let char_width = font_size * 0.6;

        // Draw selection background if any
        if let Some((start, end)) = self.selection() {
            let start_chars = self.text[..start].chars().count();
            let end_chars = self.text[..end].chars().count();

            let sel_x = text_x + start_chars as f32 * char_width;
            let sel_width = (end_chars - start_chars) as f32 * char_width;

            let sel_rect = Rect::new(sel_x, rect.y + 2.0, sel_width, rect.height - 4.0);
            ctx.rect(sel_rect, theme.accent.with_alpha(0.3));
        }

        // Draw text or placeholder
        if self.text.is_empty() {
            // Draw placeholder
            let placeholder_color = self.placeholder_color.unwrap_or(theme.foreground_disabled);
            ctx.text(
                &self.placeholder,
                Vec2::new(text_x, text_y),
                font_size,
                placeholder_color,
            );
        } else {
            // Draw text content
            let text_color = if self.base.enabled {
                self.text_color.unwrap_or(theme.foreground)
            } else {
                theme.foreground_disabled
            };
            ctx.text(&self.text, Vec2::new(text_x, text_y), font_size, text_color);
        }

        // Draw cursor when focused and visible (blinking)
        if self.cursor_visible() {
            let cursor_chars = self.text[..self.cursor_pos].chars().count();
            let cursor_x = text_x + cursor_chars as f32 * char_width;
            let cursor_rect = Rect::new(cursor_x, rect.y + 4.0, 1.0, rect.height - 8.0);
            ctx.rect(cursor_rect, theme.foreground);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_textbox_new() {
        let tb = TextBox::new();
        assert!(tb.text().is_empty());
        assert_eq!(tb.cursor_position(), 0);
        assert!(!tb.is_focused());
    }

    #[test]
    fn test_textbox_with_text() {
        let tb = TextBox::new().with_text("hello");
        assert_eq!(tb.text(), "hello");
        assert_eq!(tb.cursor_position(), 5);
    }

    #[test]
    fn test_textbox_with_placeholder() {
        let tb = TextBox::new().with_placeholder("Enter text...");
        assert_eq!(tb.placeholder(), "Enter text...");
    }

    #[test]
    fn test_textbox_insert_char() {
        let mut tb = TextBox::new();
        tb.insert_char('a');
        tb.insert_char('b');
        tb.insert_char('c');
        assert_eq!(tb.text(), "abc");
        assert_eq!(tb.cursor_position(), 3);
    }

    #[test]
    fn test_textbox_delete_backward() {
        let mut tb = TextBox::new().with_text("abc");
        tb.delete_backward();
        assert_eq!(tb.text(), "ab");
        assert_eq!(tb.cursor_position(), 2);
    }

    #[test]
    fn test_textbox_delete_forward() {
        let mut tb = TextBox::new().with_text("abc");
        tb.cursor_pos = 0;
        tb.delete_forward();
        assert_eq!(tb.text(), "bc");
        assert_eq!(tb.cursor_position(), 0);
    }

    #[test]
    fn test_textbox_move_cursor() {
        let mut tb = TextBox::new().with_text("abc");
        tb.cursor_pos = 1;

        tb.move_left(false);
        assert_eq!(tb.cursor_position(), 0);

        tb.move_right(false);
        assert_eq!(tb.cursor_position(), 1);

        tb.move_home(false);
        assert_eq!(tb.cursor_position(), 0);

        tb.move_end(false);
        assert_eq!(tb.cursor_position(), 3);
    }

    #[test]
    fn test_textbox_selection() {
        let mut tb = TextBox::new().with_text("hello");
        tb.cursor_pos = 0;
        tb.move_right(true);
        tb.move_right(true);

        assert_eq!(tb.selection(), Some((0, 2)));
        assert_eq!(tb.selected_text(), Some("he"));
    }

    #[test]
    fn test_textbox_select_all() {
        let mut tb = TextBox::new().with_text("hello");
        tb.select_all();
        assert_eq!(tb.selection(), Some((0, 5)));
    }

    #[test]
    fn test_textbox_delete_selection() {
        let mut tb = TextBox::new().with_text("hello");
        tb.selection_start = Some(1);
        tb.cursor_pos = 4;

        let deleted = tb.delete_selection();
        assert_eq!(deleted, Some("ell".to_string()));
        assert_eq!(tb.text(), "ho");
        assert_eq!(tb.cursor_position(), 1);
    }
}
