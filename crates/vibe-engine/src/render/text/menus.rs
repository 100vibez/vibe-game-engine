//! The menus over the finished picture (REQ-UI-005): their boxes, and their texts, which are
//! drawn with the texts of the scene.
//!
//! The texts of the scene are the first part of the glyphs. Each menu then adds a part of
//! boxes and a part of glyphs, so that a menu is in front of the texts and of the menus behind
//! it, all in one render pass.

use std::sync::Arc;

use vibe_renderer::{BoxBorder, BoxDraw, ScreenBoxes, TextDraw, TextLook};
use vibe_text::TextLayout;

use super::view_menus::ViewMenus;
use super::{describe, encode_color, encode_colors, layers, FrameText, Gpu};
use crate::render::extraction::ExtractedMenu;
use crate::ui::{BoxLook, Menu, MenuArea, MenuItem, MenuLayout, MenuState, Rect, ScreenArea};

/// A text of a menu, laid out, and where it is drawn.
pub(super) struct PlacedText {
    layout: Arc<TextLayout>,
    look: TextLook,
    position: [f32; 2],
}

/// What a menu is drawn as: its boxes, then its texts.
pub(super) struct MenuPart {
    pub(super) boxes: Vec<BoxDraw>,
    pub(super) texts: Vec<PlacedText>,
    /// The pixels of the area that a length of the look has.
    scale: f32,
}

impl MenuPart {
    /// The shadows, outlines and glyphs of the texts.
    pub(super) fn text_draws(&self) -> Vec<TextDraw<'_>> {
        let texts = self.texts.iter();
        texts.flat_map(|text| text.draws(self.scale)).collect()
    }
}

impl PlacedText {
    /// The shadow, the outline and the glyphs of the text.
    pub(super) fn draws(&self, scale: f32) -> impl Iterator<Item = TextDraw<'_>> {
        let shadow = self.look.shadow.map_or(0.0, |shadow| shadow.width * scale);
        layers(
            &self.layout,
            &self.look,
            self.position,
            scale,
            shadow.round(),
        )
    }
}

impl FrameText {
    /// Lays out a menu in an area: the target, or the picture of the fixed view. Its texts use
    /// the layouts of the texts of the scene, so a text that did not change is not laid out
    /// again.
    pub(super) fn lay_out_menu(&mut self, shown: &ExtractedMenu, area: ScreenArea) -> MenuPart {
        let menu: &Menu = &shown.menu.text;
        let scale = area.scale;
        let layout = MenuLayout::of(menu, area);
        let mut boxes = vec![box_of(layout.panel, &menu.look.panel, scale)];
        let mut texts = Vec::with_capacity(menu.items.len());
        for (index, (item, rect)) in menu.items.iter().zip(&layout.items).enumerate() {
            let look = box_look(menu, shown.state, index);
            boxes.extend(look.map(|look| box_of(*rect, look, scale)));
            let text_look = text_look(menu, item, look);
            let Some(described) = describe(item.text(), &text_look, shown.menu.font, scale) else {
                continue;
            };
            let laid_out = self.scene_layouts.get(&mut self.fonts, &described);
            let position = centred(*rect, laid_out.size());
            texts.push(PlacedText {
                layout: laid_out,
                look: text_look,
                position,
            });
        }
        MenuPart {
            boxes,
            texts,
            scale,
        }
    }

    /// Draws the menus in the pixels of the view on its picture, which is shown where the
    /// area is in a window of `window` pixels. With no such menu, the picture is not shown.
    pub(super) fn prepare_view_menus(
        &mut self,
        gpu: Gpu<'_>,
        (area, window): (MenuArea, [u32; 2]),
        menus: &[MenuPart],
        encode: bool,
    ) {
        if menus.is_empty() {
            if let Some(view) = &mut self.view_menus {
                view.hide();
            }
            return;
        }
        let (texts, boxes) = menu_draws(menus, encode);
        let texts: Vec<&[TextDraw<'_>]> = texts.iter().map(Vec::as_slice).collect();
        let boxes: Vec<&[BoxDraw]> = boxes.iter().map(Vec::as_slice).collect();
        let format = self.format;
        let view = self
            .view_menus
            .get_or_insert_with(|| ViewMenus::new(gpu.0, format));
        view.prepare(gpu, &mut self.fonts, (area, window), (&texts, &boxes));
    }

    /// Sends the boxes of the menus to the GPU, one part for each menu. The object that draws
    /// boxes is made with the first menu.
    pub(super) fn prepare_boxes(&mut self, gpu: Gpu<'_>, target: [u32; 2], parts: &[Vec<BoxDraw>]) {
        self.menu_parts = parts.len();
        if parts.is_empty() {
            return;
        }
        let format = self.format;
        let boxes = self
            .boxes
            .get_or_insert_with(|| ScreenBoxes::new(gpu.0, format));
        let parts: Vec<&[BoxDraw]> = parts.iter().map(Vec::as_slice).collect();
        boxes.prepare(gpu.0, gpu.1, target, &parts);
    }

    /// Draws what was prepared over what `target` shows: the texts of the scene, then the
    /// boxes and the texts of each menu.
    pub(in crate::render) fn render(&self, gpu: Gpu<'_>, target: &wgpu::TextureView, label: &str) {
        let mut encoder = gpu
            .0
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        self.draw_parts(&mut begin_pass(&mut encoder, target));
        gpu.1.submit(std::iter::once(encoder.finish()));
    }
}

impl FrameText {
    /// Draws the texts of the scene, then the picture of the menus in the pixels of the view,
    /// then the boxes and the texts of each other menu.
    fn draw_parts(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.screen.draw_part(pass, 0);
        if let Some(view) = &self.view_menus {
            view.draw(pass);
        }
        for part in 0..self.menu_parts {
            if let Some(boxes) = &self.boxes {
                boxes.draw_part(pass, part);
            }
            self.screen.draw_part(pass, part + 1);
        }
    }
}

/// What a button looks like in its state. `None` for a label.
fn box_look(menu: &Menu, state: MenuState, index: usize) -> Option<&BoxLook> {
    menu.items[index].button_name()?;
    let look = &menu.look;
    Some(if state.pressed() == Some(index) {
        &look.pressed
    } else if state.focused() == Some(index) {
        &look.focused
    } else {
        &look.normal
    })
}

/// The look of the text of an item: that of the menu, at the size of a label for a label,
/// and in the colour of the text on its box if that has one.
fn text_look(menu: &Menu, item: &MenuItem, on: Option<&BoxLook>) -> TextLook {
    let mut look = menu.look.text.clone();
    look.width = None;
    if let MenuItem::Label { .. } = item {
        look.size = menu.look.label_size;
    }
    if let Some(color) = on.and_then(|on| on.text_color) {
        look.color = color;
    }
    look
}

/// A box of the screen with a look, of which a length has `scale` pixels.
fn box_of(rect: Rect, look: &BoxLook, scale: f32) -> BoxDraw {
    let border = (look.border > 0.0).then(|| BoxBorder {
        width: (look.border * scale).max(1.0).round(),
        color: look.border_color,
    });
    BoxDraw {
        rect: rect.to_array(),
        color: look.color,
        border,
        corner: look.corner * scale,
    }
}

/// The top left corner of a text of `size` in the middle of a box, in whole pixels.
fn centred(rect: Rect, size: (f32, f32)) -> [f32; 2] {
    [
        (rect.x + (rect.width - size.0) / 2.0).round(),
        (rect.y + (rect.height - size.1) / 2.0).round(),
    ]
}

/// The texts and the boxes of each menu, encoded for a target that does not do it when
/// `encode`.
pub(super) fn menu_draws(
    menus: &[MenuPart],
    encode: bool,
) -> (Vec<Vec<TextDraw<'_>>>, Vec<Vec<BoxDraw>>) {
    let mut texts: Vec<Vec<TextDraw<'_>>> = menus.iter().map(MenuPart::text_draws).collect();
    let mut boxes: Vec<Vec<BoxDraw>> = menus.iter().map(|menu| menu.boxes.clone()).collect();
    if encode {
        texts.iter_mut().flatten().for_each(encode_colors);
        boxes.iter_mut().flatten().for_each(encode_box_colors);
    }
    (texts, boxes)
}

/// Encodes the colours of boxes for a target that does not do it.
fn encode_box_colors(draw: &mut BoxDraw) {
    encode_color(&mut draw.color);
    if let Some(border) = &mut draw.border {
        encode_color(&mut border.color);
    }
}

/// A render pass that draws over what `target` shows.
fn begin_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &'a wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Screen Text Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_ui_006_the_text_of_an_item_has_the_look_of_the_menu_and_of_its_box() {
        let mut menu = Menu::new().label("Paused").button("resume", "Resume");
        menu.look.text = TextLook::new(20.0).with_color([0.5, 0.5, 0.5, 1.0]);
        menu.look.label_size = 40.0;
        let lit = BoxLook::new([1.0; 4]).with_text_color([0.0, 0.0, 0.0, 1.0]);

        let label = text_look(&menu, &menu.items[0], None);
        assert_eq!((label.size, label.color), (40.0, [0.5, 0.5, 0.5, 1.0]));
        let button = text_look(&menu, &menu.items[1], Some(&menu.look.normal));
        assert_eq!((button.size, button.color), (20.0, [0.5, 0.5, 0.5, 1.0]));
        let on_lit = text_look(&menu, &menu.items[1], Some(&lit));
        assert_eq!(on_lit.color, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn req_ui_006_a_box_has_the_look_at_the_scale_of_the_display() {
        let look = BoxLook::new([1.0; 4])
            .with_border(1.5, [0.0, 0.0, 0.0, 1.0])
            .with_corner(6.0);
        let rect = Rect {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 40.0,
        };
        let drawn = box_of(rect, &look, 2.0);
        assert_eq!(drawn.rect, [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(drawn.corner, 12.0);
        let border = drawn.border.expect("a border");
        assert_eq!((border.width, border.color), (3.0, [0.0, 0.0, 0.0, 1.0]));
        assert_eq!(box_of(rect, &BoxLook::new([1.0; 4]), 2.0).border, None);
    }
}
