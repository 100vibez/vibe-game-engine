//! Confirm Save dialog - prompts user to save changes before destructive actions.

use vibe_ui::draw::DrawContext;
use vibe_ui::event::UiEvent;
use vibe_ui::widget::Size;
use vibe_ui::widgets::{Dialog, DialogButton, DialogResult};
use vibe_ui::Theme;

/// Result of the Confirm Save dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmSaveResult {
    /// User chose to save changes.
    Save,
    /// User chose to discard changes.
    DontSave,
    /// User cancelled the action.
    Cancel,
}

/// Confirm Save dialog.
///
/// Prompts the user with three options when closing a dirty scene:
/// - Save: Save changes, then proceed
/// - Don't Save: Discard changes, proceed anyway
/// - Cancel: Abort the action
pub struct ConfirmSaveDialog {
    /// The underlying dialog.
    dialog: Dialog,
    /// Name of the scene being prompted about.
    scene_name: String,
}

impl ConfirmSaveDialog {
    /// Creates a new Confirm Save dialog.
    pub fn new() -> Self {
        let dialog = Dialog::new("Unsaved Changes")
            .with_size(400.0, 150.0)
            .with_button(
                DialogButton::custom("save", "Save")
                    .with_primary(true)
                    .with_confirm(true),
            )
            .with_button(DialogButton::custom("dont_save", "Don't Save"))
            .with_button(DialogButton::cancel());

        Self {
            dialog,
            scene_name: String::new(),
        }
    }

    /// Shows the dialog for the given scene name.
    pub fn show(&mut self, screen_size: Size, scene_name: &str) {
        self.scene_name = scene_name.to_string();
        self.dialog.show_centered(screen_size);
    }

    /// Returns whether the dialog is visible.
    pub fn is_visible(&self) -> bool {
        self.dialog.is_visible()
    }

    /// Hides the dialog.
    #[allow(dead_code)] // Public API for programmatic dialog control
    pub fn hide(&mut self) {
        self.dialog.hide();
    }

    /// Takes the dialog result, if any.
    ///
    /// Returns `Some(result)` when a button was clicked, `None` if dialog is still open.
    pub fn take_result(&mut self) -> Option<ConfirmSaveResult> {
        let result = self.dialog.take_result();
        match result {
            DialogResult::Confirmed => Some(ConfirmSaveResult::Save),
            DialogResult::Cancelled => Some(ConfirmSaveResult::Cancel),
            DialogResult::Custom(id) if id == "dont_save" => Some(ConfirmSaveResult::DontSave),
            DialogResult::Custom(_) => None,
            DialogResult::Pending => None,
        }
    }

    /// Handles events for the dialog. Returns true if event was consumed.
    pub fn handle_event(&mut self, event: &UiEvent, screen_size: Size, theme: &Theme) -> bool {
        if !self.dialog.is_visible() {
            return false;
        }

        self.dialog.handle_event_at(event, screen_size, theme)
    }

    /// Draws the dialog as an overlay.
    pub fn draw_overlay(&self, ctx: &mut DrawContext, screen_size: Size) {
        if !self.dialog.is_visible() {
            return;
        }

        // Draw base dialog chrome
        self.dialog.draw_overlay(ctx, screen_size);

        // Draw the message content
        self.draw_message(ctx);
    }

    /// Draws the message content.
    fn draw_message(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let content = self.dialog.content_rect();
        let font_size = theme.font_size;

        let message = format!("Do you want to save changes to '{}'?", self.scene_name);

        // Center the message vertically in content area
        let text_y = content.y + (content.height - font_size) / 2.0;

        ctx.text(
            &message,
            glam::Vec2::new(content.x, text_y),
            font_size,
            theme.foreground,
        );
    }
}

impl Default for ConfirmSaveDialog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_confirm_save_dialog_new() {
        let dialog = ConfirmSaveDialog::new();
        assert!(!dialog.is_visible());
    }

    #[test]
    fn test_confirm_save_dialog_show() {
        let mut dialog = ConfirmSaveDialog::new();
        dialog.show(Size::new(800.0, 600.0), "Test Scene");
        assert!(dialog.is_visible());
        assert_eq!(dialog.scene_name, "Test Scene");
    }

    #[test]
    fn test_confirm_save_dialog_hide() {
        let mut dialog = ConfirmSaveDialog::new();
        dialog.show(Size::new(800.0, 600.0), "Test");
        dialog.hide();
        assert!(!dialog.is_visible());
    }
}
