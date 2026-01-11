//! Dialog manager - coordinates dialog lifecycle and modal behavior.

use crate::context::UiContext;
use crate::event::UiEvent;
use crate::handle::WidgetHandle;
use crate::widget::Size;
use crate::widgets::dialog::{Dialog, DialogResult};

/// Manages dialog lifecycle and ensures modal behavior.
///
/// The `DialogManager` maintains a stack of active dialogs, supporting nested dialogs.
/// When a dialog is open, it intercepts all events to ensure modal behavior.
///
/// # Example
///
/// ```ignore
/// let mut dialog_manager = DialogManager::new();
///
/// // Show a dialog
/// let dialog = Dialog::new("Confirm").with_ok_cancel();
/// let handle = ui.add_widget(dialog);
/// dialog_manager.show(handle, ui);
///
/// // In event loop
/// if dialog_manager.handle_event(&event, &mut ui) {
///     // Event was consumed by dialog
///     return;
/// }
///
/// // Check for results
/// if let Some((handle, result)) = dialog_manager.take_result(&mut ui) {
///     match result {
///         DialogResult::Confirmed => { /* handle confirm */ }
///         DialogResult::Cancelled => { /* handle cancel */ }
///         _ => {}
///     }
/// }
/// ```
pub struct DialogManager {
    /// Stack of active dialogs (supports nested dialogs).
    dialog_stack: Vec<WidgetHandle>,
    /// Pending dialog to show (deferred to next frame).
    pending_show: Option<WidgetHandle>,
    /// Screen size for centering dialogs.
    screen_size: Size,
}

impl DialogManager {
    /// Creates a new dialog manager.
    #[must_use]
    pub fn new() -> Self {
        Self {
            dialog_stack: Vec::new(),
            pending_show: None,
            screen_size: Size::new(800.0, 600.0),
        }
    }

    /// Sets the screen size (used for centering dialogs).
    pub fn set_screen_size(&mut self, size: Size) {
        self.screen_size = size;
    }

    /// Shows a dialog, making it the active modal.
    ///
    /// The dialog will be centered on screen and shown on the next frame.
    pub fn show(&mut self, dialog_handle: WidgetHandle, ui: &mut UiContext) {
        // Show the dialog immediately
        if let Some(dialog) = ui.get_mut::<Dialog>(dialog_handle) {
            dialog.show_centered(self.screen_size);
            self.dialog_stack.push(dialog_handle);
        }
    }

    /// Shows a dialog at a specific position.
    pub fn show_at(
        &mut self,
        dialog_handle: WidgetHandle,
        position: glam::Vec2,
        ui: &mut UiContext,
    ) {
        if let Some(dialog) = ui.get_mut::<Dialog>(dialog_handle) {
            dialog.show_at(position);
            self.dialog_stack.push(dialog_handle);
        }
    }

    /// Closes the topmost dialog.
    pub fn close_top(&mut self, ui: &mut UiContext) {
        if let Some(handle) = self.dialog_stack.pop() {
            if let Some(dialog) = ui.get_mut::<Dialog>(handle) {
                dialog.hide();
            }
        }
    }

    /// Closes all dialogs.
    pub fn close_all(&mut self, ui: &mut UiContext) {
        while !self.dialog_stack.is_empty() {
            self.close_top(ui);
        }
    }

    /// Returns the currently active dialog handle.
    #[must_use]
    pub fn active_dialog(&self) -> Option<WidgetHandle> {
        self.dialog_stack.last().copied()
    }

    /// Returns true if any dialog is open.
    #[must_use]
    pub fn has_active_dialog(&self) -> bool {
        !self.dialog_stack.is_empty()
    }

    /// Returns the number of open dialogs.
    #[must_use]
    pub fn dialog_count(&self) -> usize {
        self.dialog_stack.len()
    }

    /// Handles events for the dialog system.
    ///
    /// Returns true if event was consumed by a dialog.
    pub fn handle_event(&mut self, event: &UiEvent, ui: &mut UiContext) -> bool {
        // Process any pending show
        if let Some(handle) = self.pending_show.take() {
            if let Some(dialog) = ui.get_mut::<Dialog>(handle) {
                dialog.show_centered(self.screen_size);
                self.dialog_stack.push(handle);
            }
        }

        // Forward events to active dialog
        if let Some(active) = self.active_dialog() {
            let theme = ui.theme().clone();

            if let Some(dialog) = ui.get_mut::<Dialog>(active) {
                let handled = dialog.handle_event_at(event, self.screen_size, &theme);

                // Check if dialog closed itself
                if !dialog.is_visible() {
                    self.dialog_stack.pop();
                }

                return handled;
            }
        }

        false
    }

    /// Takes the result from the most recently closed dialog.
    ///
    /// Returns the dialog handle and result if a dialog has a non-pending result.
    pub fn take_result(&mut self, ui: &mut UiContext) -> Option<(WidgetHandle, DialogResult)> {
        // Check the top dialog for a result
        if let Some(&handle) = self.dialog_stack.last() {
            if let Some(dialog) = ui.get_mut::<Dialog>(handle) {
                let result = dialog.result().clone();
                if result != DialogResult::Pending {
                    let result = dialog.take_result();
                    self.dialog_stack.pop();
                    return Some((handle, result));
                }
            }
        }
        None
    }

    /// Checks if a specific dialog has a result ready.
    #[must_use]
    pub fn has_result(&self, handle: WidgetHandle, ui: &UiContext) -> bool {
        if let Some(dialog) = ui.get::<Dialog>(handle) {
            *dialog.result() != DialogResult::Pending
        } else {
            false
        }
    }

    /// Gets the result of a specific dialog without taking it.
    #[must_use]
    pub fn peek_result(&self, handle: WidgetHandle, ui: &UiContext) -> Option<DialogResult> {
        ui.get::<Dialog>(handle).map(|d| d.result().clone())
    }
}

impl Default for DialogManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: Full integration tests require UiContext which is complex to set up.
    // These tests verify the basic state management.

    #[test]
    fn test_dialog_manager_new() {
        let manager = DialogManager::new();
        assert!(!manager.has_active_dialog());
        assert_eq!(manager.dialog_count(), 0);
        assert!(manager.active_dialog().is_none());
    }

    #[test]
    fn test_dialog_manager_set_screen_size() {
        let mut manager = DialogManager::new();
        manager.set_screen_size(Size::new(1920.0, 1080.0));
        assert_eq!(manager.screen_size.width, 1920.0);
        assert_eq!(manager.screen_size.height, 1080.0);
    }
}
