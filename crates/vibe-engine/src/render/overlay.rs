//! Debug overlay for displaying runtime information on screen.

use bevy_ecs::prelude::*;
use glam::Vec2;
use vibe_ui::draw::DrawList;
use vibe_ui::theme::Color;

/// Text size, in the same units as the window size. The display scales it.
const FONT_SIZE: f32 = 20.0;
const LINE_HEIGHT: f32 = 26.0;
const PADDING: f32 = 12.0;

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing. The text is white with a dark
/// outline, and has the same size on displays of any pixel density.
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

/// Places the lines of the overlay.
pub(super) fn draw_lines(lines: &[String]) -> DrawList {
    let mut draw_list = DrawList::new();
    let outline = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    for (i, line) in lines.iter().enumerate() {
        let position = Vec2::new(PADDING, PADDING + i as f32 * LINE_HEIGHT);
        for offset in outline {
            let position = position + Vec2::from(offset);
            draw_list.text(line, position, FONT_SIZE, Color::new(0.0, 0.0, 0.0, 1.0));
        }
        draw_list.text(line, position, FONT_SIZE, Color::new(1.0, 1.0, 1.0, 1.0));
    }
    draw_list
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_ui::draw::DrawCommand;

    #[test]
    fn lines_do_not_overlap_and_are_drawn_over_their_outline() {
        let draw_list = draw_lines(&["first".to_string(), "second".to_string()]);
        let white: Vec<_> = draw_list
            .commands
            .iter()
            .enumerate()
            .filter_map(|(i, command)| match command {
                DrawCommand::Text {
                    position, color, ..
                } if color.r > 0.5 => Some((i, position.y)),
                _ => None,
            })
            .collect();
        assert_eq!(white.len(), 2);
        assert!(white[1].1 - white[0].1 > FONT_SIZE);
        // Each line comes after the four dark copies that form its outline.
        assert_eq!((white[0].0, white[1].0), (4, 9));
    }
}
