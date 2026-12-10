//! Debug overlay for displaying runtime information on screen.

use vibe_renderer::{ScreenText, TextDraw, TextOutline};
use vibe_text::{Fonts, LayoutCache, Text, TextStyle};

/// The size of the text when the program does not choose one, in the same units as the
/// window size. The display scales it.
const DEFAULT_OVERLAY_FONT_SIZE: f32 = 20.0;
/// The height of a line, as a multiple of the size of the text.
const LINE_HEIGHT: f32 = 1.3;
/// The distance of the text from the top left corner, in the units of the window size.
const PADDING: f32 = 12.0;
/// The width of the dark outline around the text, in the units of the window size.
const OUTLINE: f32 = 1.5;

const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing, in the engine's built-in font, whose
/// digits are equally wide. The text is white with a dark outline, and has the same size on
/// displays of any pixel density.
pub struct DebugOverlay {
    /// Lines of text to display.
    pub lines: Vec<String>,
    /// The size of the text, in the same units as the window size.
    pub font_size: f32,
}
vibe_core::resource!(DebugOverlay);

impl Default for DebugOverlay {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            font_size: DEFAULT_OVERLAY_FONT_SIZE,
        }
    }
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

/// Draws the lines of the overlay. Each line is laid out only when it changes.
pub(crate) struct OverlayText {
    fonts: Fonts,
    layouts: LayoutCache,
    screen: ScreenText,
}

impl OverlayText {
    /// Makes what is needed to draw on targets of `format`.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            fonts: Fonts::new(),
            layouts: LayoutCache::new(),
            screen: ScreenText::new(device, format),
        }
    }

    /// Draws `lines` over what the target shows. The target is a view and its size in
    /// pixels, and `scale` is the number of pixels per unit of the window size.
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: (&wgpu::TextureView, [u32; 2]),
        lines: &[String],
        font_size: f32,
        scale: f32,
    ) {
        let style = TextStyle::new(font_size * scale);
        let layouts: Vec<_> = lines
            .iter()
            .map(|line| {
                self.layouts
                    .get(&mut self.fonts, &Text::new(line, style.clone()))
            })
            .collect();
        self.layouts.end_frame();
        let draws: Vec<TextDraw> = layouts
            .iter()
            .enumerate()
            .map(|(i, layout)| TextDraw {
                layout,
                position: line_position(i, font_size, scale),
                color: WHITE,
                outline: Some(TextOutline {
                    width: OUTLINE * scale,
                    color: BLACK,
                }),
            })
            .collect();
        self.screen
            .prepare(device, queue, &mut self.fonts, target.1, &draws);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Debug Overlay Encoder"),
        });
        self.screen.render(&mut encoder, target.0);
        queue.submit(std::iter::once(encoder.finish()));
    }

    /// How many layouts were made since this was created.
    #[cfg(test)]
    pub(crate) fn layouts(&self) -> u64 {
        self.layouts.layouts()
    }
}

/// Where line `index` starts, in pixels.
fn line_position(index: usize, font_size: f32, scale: f32) -> [f32; 2] {
    let padding = (PADDING * scale).round();
    let line = font_size * LINE_HEIGHT * scale;
    [padding, padding + (index as f32 * line).round()]
}

#[cfg(test)]
mod tests;
mod times;
