//! Debug overlay for displaying runtime information on screen.

use vibe_core::ecs::World;
use vibe_renderer::{TextDraw, TextOutline};
use vibe_text::{Text, TextStyle};

use super::extraction::ExtractedSceneData;
use super::text::FrameText;
use super::{DisplayScale, RenderState};
use crate::asset_loading::Stores;

/// The size of the text when the program does not choose one, in the same units as the
/// window size. The display scales it.
const DEFAULT_OVERLAY_FONT_SIZE: f32 = 20.0;
/// The height of a line, as a multiple of the size of the text.
const LINE_HEIGHT: f32 = 1.3;
/// The distance of the text from the top left corner, in the units of the window size.
const PADDING: f32 = 12.0;
/// The width of the dark outline around the text, in the units of the window size.
const OUTLINE: f32 = 1.5;
/// The most pixels that the outline is wide, on a display of any scale.
const WIDEST_OUTLINE: f32 = 4.0;

const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing and over the texts of the scene, in the engine's built-in font, whose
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

/// The overlay of a frame, as it is read from the world.
pub(crate) struct ExtractedOverlay {
    lines: Vec<String>,
    font_size: f32,
    scale: f32,
}

impl ExtractedOverlay {
    /// The overlay of a world. `None` when there is none, or when it has no lines.
    pub(super) fn of(world: &World) -> Option<Self> {
        let overlay = world.get_resource::<DebugOverlay>()?;
        (!overlay.lines.is_empty()).then(|| Self {
            lines: overlay.lines.clone(),
            font_size: overlay.font_size,
            scale: DisplayScale::of(world).0,
        })
    }
}

impl RenderState {
    /// Draws what is over the finished picture, at the size of the display: the texts of the
    /// scene if the picture is `complete`, and the overlay in front of them. The overlay is
    /// drawn also when a pass has failed, as its lines can help to find out why.
    pub(super) fn draw_over_picture(
        &mut self,
        output: &wgpu::TextureView,
        (scene, stores): (&ExtractedSceneData, Stores<'_>),
        complete: bool,
    ) {
        if complete {
            self.draw_texts(output, &scene.texts, stores);
        }
        let Some(overlay) = &scene.overlay else {
            return;
        };
        let (width, height) = self.dimensions();
        self.text.draw_overlay(
            (&self.context.device, &self.context.queue),
            (output, [width, height]),
            &overlay.lines,
            overlay.font_size,
            overlay.scale,
        );
    }
}

impl FrameText {
    /// Draws the `lines` of the overlay over what the target shows. Each line is laid out only
    /// when it changes. The target is a view and its size in pixels, and `scale` is the number
    /// of pixels per unit of the window size.
    pub(crate) fn draw_overlay(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        target: (&wgpu::TextureView, [u32; 2]),
        lines: &[String],
        font_size: f32,
        scale: f32,
    ) {
        let style = TextStyle::new(font_size * scale);
        let layouts: Vec<_> = lines
            .iter()
            .map(|line| {
                let text = Text::new(line, style.clone());
                self.overlay_layouts
                    .get(&mut self.fonts.lock().fonts, &text)
            })
            .collect();
        self.overlay_layouts.end_frame();
        let draws: Vec<TextDraw> = layouts
            .iter()
            .enumerate()
            .map(|(i, layout)| TextDraw {
                layout,
                position: line_position(i, font_size, scale),
                color: WHITE,
                outline: Some(TextOutline {
                    width: (OUTLINE * scale).min(WIDEST_OUTLINE),
                    color: BLACK,
                }),
            })
            .collect();
        self.prepare(gpu, target.1, &draws);
        self.render(gpu, target.0, "Debug Overlay Encoder");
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
