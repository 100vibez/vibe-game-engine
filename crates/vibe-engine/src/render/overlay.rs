//! Debug overlay for displaying runtime information on screen.

use bevy_ecs::prelude::*;

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing.
#[derive(Resource, Default)]
pub struct DebugOverlay {
    /// Lines of text to display.
    pub lines: Vec<String>,
}

impl DebugOverlay {
    /// Creates an empty debug overlay.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all lines.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Adds a line of text.
    pub fn add_line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// Sets a line at the given index, extending the list if needed.
    pub fn set_line(&mut self, index: usize, text: impl Into<String>) {
        let text = text.into();
        if index >= self.lines.len() {
            self.lines.resize(index + 1, String::new());
        }
        self.lines[index] = text;
    }
}
