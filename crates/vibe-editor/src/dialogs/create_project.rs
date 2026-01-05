//! Create Project dialog - allows users to create a new project.

use glam::Vec2;
use vibe_ui::draw::DrawContext;
use vibe_ui::event::{ButtonState, KeyCode, MouseButton, UiEvent};
use vibe_ui::theme::Color;
use vibe_ui::widget::{Rect, Size};
use vibe_ui::widgets::{Dialog, DialogButton, DialogResult};
use vibe_ui::Theme;

/// Input field state for text editing.
#[derive(Debug, Clone)]
struct InputField {
    /// Current text content.
    text: String,
    /// Cursor position (byte index).
    cursor: usize,
    /// Whether this field is focused.
    focused: bool,
    /// Cursor blink timer.
    blink_timer: f32,
}

impl InputField {
    fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.len();
        Self {
            text,
            cursor,
            focused: false,
            blink_timer: 0.0,
        }
    }

    fn cursor_visible(&self) -> bool {
        self.focused && self.blink_timer < 0.5
    }

    fn reset_blink(&mut self) {
        self.blink_timer = 0.0;
    }

    fn insert_char(&mut self, c: char) {
        self.text.insert(self.cursor, c);
        self.cursor += c.len_utf8();
        self.reset_blink();
    }

    fn delete_backward(&mut self) {
        if self.cursor > 0 {
            let prev = self.text[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.text.remove(prev);
            self.cursor = prev;
            self.reset_blink();
        }
    }

    fn delete_forward(&mut self) {
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
            self.reset_blink();
        }
    }

    fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.text[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.reset_blink();
        }
    }

    fn move_right(&mut self) {
        if self.cursor < self.text.len() {
            self.cursor = self.text[self.cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.cursor + i)
                .unwrap_or(self.text.len());
            self.reset_blink();
        }
    }

    fn move_home(&mut self) {
        self.cursor = 0;
        self.reset_blink();
    }

    fn move_end(&mut self) {
        self.cursor = self.text.len();
        self.reset_blink();
    }
}

/// Result of the Create Project dialog.
#[derive(Debug, Clone)]
pub struct CreateProjectResult {
    /// Project name.
    pub name: String,
    /// Project path/location.
    pub path: String,
}

/// Create Project dialog.
///
/// A modal dialog for creating new projects with name and path inputs.
pub struct CreateProjectDialog {
    /// The underlying dialog (handles chrome).
    dialog: Dialog,
    /// Project name input.
    name_input: InputField,
    /// Project path input.
    path_input: InputField,
    /// Which input is currently focused (0 = name, 1 = path).
    focused_input: usize,
    /// Dialog result (if confirmed).
    project_result: Option<CreateProjectResult>,
}

impl CreateProjectDialog {
    /// Creates a new Create Project dialog.
    pub fn new() -> Self {
        let dialog = Dialog::new("Create New Project")
            .with_size(450.0, 200.0)
            .with_button(DialogButton::ok().with_label("Create"))
            .with_button(DialogButton::cancel());

        // Default project path
        let default_path = dirs_next::document_dir()
            .or_else(dirs_next::home_dir)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "~/Projects".into());

        Self {
            dialog,
            name_input: InputField::new("My Project"),
            path_input: InputField::new(default_path),
            focused_input: 0,
            project_result: None,
        }
    }

    /// Shows the dialog centered on screen.
    pub fn show_centered(&mut self, screen_size: Size) {
        self.dialog.show_centered(screen_size);
        self.project_result = None;
        self.focused_input = 0;
        self.name_input.focused = true;
        self.name_input.reset_blink();
        self.path_input.focused = false;
    }

    /// Returns whether the dialog is visible.
    pub fn is_visible(&self) -> bool {
        self.dialog.is_visible()
    }

    /// Hides the dialog.
    pub fn hide(&mut self) {
        self.dialog.hide();
    }

    /// Returns the dialog result if confirmed.
    pub fn take_result(&mut self) -> Option<CreateProjectResult> {
        self.project_result.take()
    }

    /// Updates the dialog (cursor blink).
    pub fn update(&mut self, delta_time: f32) {
        if self.name_input.focused {
            self.name_input.blink_timer += delta_time;
            if self.name_input.blink_timer >= 1.0 {
                self.name_input.blink_timer -= 1.0;
            }
        }
        if self.path_input.focused {
            self.path_input.blink_timer += delta_time;
            if self.path_input.blink_timer >= 1.0 {
                self.path_input.blink_timer -= 1.0;
            }
        }
    }

    /// Returns the rects for the input fields.
    fn input_rects(&self) -> (Rect, Rect) {
        let content = self.dialog.content_rect();
        let label_width = 80.0;
        let input_height = 28.0;
        let row_spacing = 16.0;

        let name_rect = Rect::new(
            content.x + label_width,
            content.y,
            content.width - label_width,
            input_height,
        );

        let path_rect = Rect::new(
            content.x + label_width,
            content.y + input_height + row_spacing,
            content.width - label_width,
            input_height,
        );

        (name_rect, path_rect)
    }

    /// Handles events for the dialog. Returns true if event was consumed.
    pub fn handle_event(&mut self, event: &UiEvent, screen_size: Size, theme: &Theme) -> bool {
        if !self.dialog.is_visible() {
            return false;
        }

        let (name_rect, path_rect) = self.input_rects();

        // Handle input field clicks
        if let UiEvent::MouseButton {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            position,
            ..
        } = event
        {
            if name_rect.contains(*position) {
                self.focused_input = 0;
                self.name_input.focused = true;
                self.name_input.reset_blink();
                self.path_input.focused = false;
                return true;
            }
            if path_rect.contains(*position) {
                self.focused_input = 1;
                self.path_input.focused = true;
                self.path_input.reset_blink();
                self.name_input.focused = false;
                return true;
            }
        }

        // Handle keyboard input for focused field
        if let UiEvent::KeyDown { key, .. } = event {
            match key {
                KeyCode::Tab => {
                    // Cycle between inputs
                    self.focused_input = (self.focused_input + 1) % 2;
                    self.name_input.focused = self.focused_input == 0;
                    self.path_input.focused = self.focused_input == 1;
                    if self.name_input.focused {
                        self.name_input.reset_blink();
                    }
                    if self.path_input.focused {
                        self.path_input.reset_blink();
                    }
                    return true;
                }
                KeyCode::Enter => {
                    // Confirm the dialog
                    if !self.name_input.text.is_empty() {
                        self.project_result = Some(CreateProjectResult {
                            name: self.name_input.text.clone(),
                            path: self.path_input.text.clone(),
                        });
                        self.dialog.hide();
                        return true;
                    }
                }
                KeyCode::Escape => {
                    self.dialog.hide();
                    return true;
                }
                _ => {}
            }

            // Handle input for focused field
            let input = if self.focused_input == 0 {
                &mut self.name_input
            } else {
                &mut self.path_input
            };

            match key {
                KeyCode::Backspace => {
                    input.delete_backward();
                    return true;
                }
                KeyCode::Delete => {
                    input.delete_forward();
                    return true;
                }
                KeyCode::Left => {
                    input.move_left();
                    return true;
                }
                KeyCode::Right => {
                    input.move_right();
                    return true;
                }
                KeyCode::Home => {
                    input.move_home();
                    return true;
                }
                KeyCode::End => {
                    input.move_end();
                    return true;
                }
                _ => {}
            }
        }

        // Handle character input
        if let UiEvent::CharInput { char } = event {
            if !char.is_control() {
                let input = if self.focused_input == 0 {
                    &mut self.name_input
                } else {
                    &mut self.path_input
                };
                input.insert_char(*char);
                return true;
            }
        }

        // Forward to base dialog for dragging/buttons
        let consumed = self.dialog.handle_event_at(event, screen_size, theme);

        // Check if dialog confirmed via button click
        if *self.dialog.result() == DialogResult::Confirmed {
            if !self.name_input.text.is_empty() {
                self.project_result = Some(CreateProjectResult {
                    name: self.name_input.text.clone(),
                    path: self.path_input.text.clone(),
                });
            }
            // Dialog already hidden by activate_button
        }

        consumed
    }

    /// Draws the dialog as an overlay.
    pub fn draw_overlay(&self, ctx: &mut DrawContext, screen_size: Size) {
        if !self.dialog.is_visible() {
            return;
        }

        // Draw base dialog chrome
        self.dialog.draw_overlay(ctx, screen_size);

        // Draw content (inputs)
        self.draw_content(ctx);
    }

    /// Draws the dialog content (labels and inputs).
    fn draw_content(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let content = self.dialog.content_rect();
        let font_size = theme.font_size;
        let label_width = 80.0;
        let input_height = 28.0;
        let row_spacing = 16.0;

        // Row 1: Project Name
        let label_y = content.y + (input_height - font_size) / 2.0;
        ctx.text(
            "Name:",
            Vec2::new(content.x, label_y),
            font_size,
            theme.foreground,
        );

        let name_rect = Rect::new(
            content.x + label_width,
            content.y,
            content.width - label_width,
            input_height,
        );
        self.draw_input_field(ctx, &name_rect, &self.name_input, "Project name");

        // Row 2: Project Path
        let row2_y = content.y + input_height + row_spacing;
        let label2_y = row2_y + (input_height - font_size) / 2.0;
        ctx.text(
            "Location:",
            Vec2::new(content.x, label2_y),
            font_size,
            theme.foreground,
        );

        let path_rect = Rect::new(
            content.x + label_width,
            row2_y,
            content.width - label_width,
            input_height,
        );
        self.draw_input_field(ctx, &path_rect, &self.path_input, "Project path");
    }

    /// Draws a single input field.
    fn draw_input_field(
        &self,
        ctx: &mut DrawContext,
        rect: &Rect,
        input: &InputField,
        placeholder: &str,
    ) {
        let theme = ctx.theme;
        let padding = 8.0;
        let font_size = theme.font_size;

        // Background
        let bg_color = theme.background_secondary;
        ctx.rounded_rect(*rect, bg_color, theme.border_radius_small);

        // Border
        let border_color = if input.focused {
            theme.accent
        } else {
            theme.border
        };
        ctx.rounded_rect_outline(*rect, border_color, 1.0, theme.border_radius_small);

        // Text
        let text_y = rect.y + (rect.height - font_size) / 2.0;
        let text_x = rect.x + padding;

        if input.text.is_empty() {
            // Placeholder
            ctx.text(
                placeholder,
                Vec2::new(text_x, text_y),
                font_size,
                theme.foreground_disabled,
            );
        } else {
            // Content
            ctx.text(
                &input.text,
                Vec2::new(text_x, text_y),
                font_size,
                theme.foreground,
            );
        }

        // Cursor - approximate position (matches TextBox widget behavior)
        // TODO: Add proper text measurement to DrawContext for accurate cursor placement
        if input.cursor_visible() {
            let text_before_cursor = &input.text[..input.cursor];
            let char_width = font_size * 0.6; // Same as TextBox widget
            let cursor_x = text_x + text_before_cursor.chars().count() as f32 * char_width;
            let cursor_rect = Rect::new(cursor_x, rect.y + 4.0, 2.0, rect.height - 8.0);
            ctx.rect(cursor_rect, theme.foreground);
        }
    }
}

impl Default for CreateProjectDialog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_field_new() {
        let input = InputField::new("test");
        assert_eq!(input.text, "test");
        assert_eq!(input.cursor, 4);
        assert!(!input.focused);
    }

    #[test]
    fn test_input_field_insert_char() {
        let mut input = InputField::new("");
        input.insert_char('a');
        input.insert_char('b');
        assert_eq!(input.text, "ab");
        assert_eq!(input.cursor, 2);
    }

    #[test]
    fn test_input_field_delete_backward() {
        let mut input = InputField::new("abc");
        input.delete_backward();
        assert_eq!(input.text, "ab");
        assert_eq!(input.cursor, 2);
    }

    #[test]
    fn test_input_field_movement() {
        let mut input = InputField::new("abc");
        input.move_left();
        assert_eq!(input.cursor, 2);
        input.move_home();
        assert_eq!(input.cursor, 0);
        input.move_end();
        assert_eq!(input.cursor, 3);
    }

    #[test]
    fn test_create_project_dialog_new() {
        let dialog = CreateProjectDialog::new();
        assert!(!dialog.is_visible());
        assert!(dialog.project_result.is_none());
    }

    #[test]
    fn test_create_project_dialog_show() {
        let mut dialog = CreateProjectDialog::new();
        dialog.show_centered(Size::new(800.0, 600.0));
        assert!(dialog.is_visible());
        assert!(dialog.name_input.focused);
        assert!(!dialog.path_input.focused);
    }
}
