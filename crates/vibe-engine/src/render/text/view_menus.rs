//! The menus that are laid out in the pixels of a fixed view (REQ-UI-008, ADR-0131). Their
//! boxes and texts are drawn on a picture at the size of the view, which is then shown over the
//! window as the view is: each of its pixels a square of whole pixels of the window.

use vibe_renderer::{BoxDraw, PixelLayer, ScreenBoxes, ScreenText, TextDraw};
use vibe_text::Fonts;

use super::Gpu;
use crate::ui::MenuArea;

/// What draws the menus in the pixels of the view. It is made with the first such menu, so a
/// game without one makes nothing for it.
pub(super) struct ViewMenus {
    text: ScreenText,
    boxes: ScreenBoxes,
    layer: PixelLayer,
    /// Whether the picture is shown in the frame, and if so whether by a whole factor.
    shown: Option<bool>,
}

/// The texts and the boxes of the menus, one part for each menu, from the back.
pub(super) type Parts<'a, 'b> = (&'a [&'a [TextDraw<'b>]], &'a [&'a [BoxDraw]]);

impl ViewMenus {
    /// Makes what draws on the picture, and what shows it on targets of `format`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            text: ScreenText::new(device, PixelLayer::FORMAT),
            boxes: ScreenBoxes::new(device, PixelLayer::FORMAT),
            layer: PixelLayer::new(device, format),
            shown: None,
        }
    }

    /// Draws the menus on the picture of the area, each menu over those before it, and places
    /// the picture where the area is in a window of `window` pixels.
    pub(super) fn prepare(
        &mut self,
        gpu: Gpu<'_>,
        fonts: &mut Fonts,
        (area, window): (MenuArea, [u32; 2]),
        (texts, boxes): Parts<'_, '_>,
    ) {
        let size = area.screen.size;
        self.text.prepare_parts(gpu.0, gpu.1, fonts, size, texts);
        self.boxes.prepare(gpu.0, gpu.1, size, boxes);
        self.layer.resize(gpu.0, size);
        let shown = area.to_window(crate::ui::Rect {
            x: 0.0,
            y: 0.0,
            width: size[0] as f32,
            height: size[1] as f32,
        });
        self.layer.place(gpu.1, shown.to_array(), window);
        let label = Some("Menus in View Pixels");
        let mut encoder = gpu
            .0
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
        if let Some(mut pass) = self.layer.begin(&mut encoder) {
            for part in 0..texts.len() {
                self.boxes.draw_part(&mut pass, part);
                self.text.draw_part(&mut pass, part);
            }
        }
        gpu.1.submit(std::iter::once(encoder.finish()));
        self.shown = Some(area.factor >= 1.0);
    }

    /// Shows nothing until the next [`Self::prepare`].
    pub(super) fn hide(&mut self) {
        self.shown = None;
    }

    /// Shows the picture in a render pass of the window, if there are menus on it.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(nearest) = self.shown {
            self.layer.draw(pass, nearest);
        }
    }
}
