//! The texts that are drawn over the finished picture: those of the scene (REQ-TEXT-005), and
//! the debug overlay over them ([`super::overlay`]). And the texts in the world, which a pass of
//! the render graph draws ([`world`]).
//!
//! The first two use the same pipeline and the same atlas of glyphs, and all use the same fonts.

use std::collections::HashSet;
use std::sync::Arc;

use vibe_assets::AssetId;
use vibe_renderer::{ScreenText, TextDraw, TextLook, TextOnScreen, TextOutline, TEXT_ATLAS_SIZE};
use vibe_text::{FontFile, Fonts, LayoutCache, Text, TextLayout, TextStyle};

use self::world::WorldTexts;
use super::extraction::{ExtractedText, ExtractedTexts, SceneText};
use super::RenderState;
use crate::asset_loading::{Found, Stores};

mod world;

/// A device and its queue.
type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

/// What the texts are drawn with.
pub(crate) struct FrameText {
    pub(super) fonts: Fonts,
    pub(super) overlay_layouts: LayoutCache,
    screen: ScreenText,
    format: wgpu::TextureFormat,
    scene_layouts: LayoutCache,
    world: WorldTexts,
    /// The fonts of the game that `fonts` has.
    loaded: HashSet<AssetId>,
    /// See [`Stores::removals`].
    removals: u64,
    /// The texts of the scene whose glyphs `screen` has, and the size of their target. `None`
    /// when `screen` has something else.
    prepared: Option<(ExtractedTexts, [u32; 2])>,
}

impl FrameText {
    /// Makes what is needed to draw on targets of `format`.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            fonts: Fonts::new(),
            overlay_layouts: LayoutCache::new(),
            screen: ScreenText::new(device, format),
            format,
            scene_layouts: LayoutCache::new(),
            world: WorldTexts::default(),
            loaded: HashSet::new(),
            removals: 0,
            prepared: None,
        }
    }

    /// Draws the texts of the scene over what the target shows, at the size of the target in
    /// pixels. Texts that are those of the frame before are only drawn: nothing is laid out,
    /// made or sent to the GPU.
    fn draw_scene(
        &mut self,
        gpu: Gpu<'_>,
        target: (&wgpu::TextureView, [u32; 2]),
        texts: &ExtractedTexts,
        stores: Stores<'_>,
    ) {
        self.forget_removed_fonts(gpu.0, stores);
        if texts.texts.is_empty() {
            return;
        }
        let texts = self.with_fonts(texts, stores);
        if texts.texts.is_empty() {
            return;
        }
        let prepared = (texts, target.1);
        if self.prepared.as_ref() != Some(&prepared) {
            self.prepare_scene(gpu, &prepared);
            self.prepared = Some(prepared);
        }
        self.render(gpu, target.0, "Screen Text Encoder");
    }

    /// Starts again without any font when a font of the game was removed from its store. The
    /// fonts that are still used are added again from there. A removal waits for the end of
    /// the uses, so this is seldom.
    fn forget_removed_fonts(&mut self, device: &wgpu::Device, stores: Stores<'_>) {
        if self.removals == stores.removals() {
            return;
        }
        self.removals = stores.removals();
        let is_there = |font: &AssetId| matches!(stores.font(*font), Found::Loaded(_));
        if !self.loaded.iter().all(is_there) {
            *self = Self {
                removals: self.removals,
                ..Self::new(device, self.format)
            };
        }
    }

    /// The texts that can be drawn now, with the font that each is drawn in: without those
    /// whose font is still loading, and with the built-in font for those whose font failed.
    /// Fonts that are new are added.
    fn with_fonts(&mut self, texts: &ExtractedTexts, stores: Stores<'_>) -> ExtractedTexts {
        let ready = texts.texts.iter();
        ExtractedTexts {
            texts: ready
                .filter_map(|text| self.with_font(text, stores))
                .collect(),
            scale: texts.scale,
        }
    }

    /// The same for one text. `None` while its font is loading.
    fn with_font<T: SceneText>(
        &mut self,
        text: &ExtractedText<T>,
        stores: Stores<'_>,
    ) -> Option<ExtractedText<T>> {
        let font = match text.font.map(|id| (id, stores.font(id))) {
            Some((_, Found::Waiting)) => return None,
            None | Some((_, Found::Failed)) => None,
            Some((id, Found::Loaded(file))) => {
                self.add_font(id, file);
                Some(id)
            }
        };
        let text = Arc::clone(&text.text);
        Some(ExtractedText { text, font })
    }

    /// Adds a font that is loaded, if it is new. All texts are laid out again then: the font
    /// can have a character that a text did not find before.
    fn add_font(&mut self, id: AssetId, file: &FontFile) {
        if self.loaded.insert(id) {
            self.fonts.add_as(&family_of(id), file);
            self.scene_layouts = LayoutCache::new();
            self.prepared = None;
            self.world.layouts = LayoutCache::new();
            self.world.shown.clear();
        }
    }

    /// Lays out the texts that changed, and sends all glyphs to the GPU.
    fn prepare_scene(&mut self, gpu: Gpu<'_>, (texts, target): &(ExtractedTexts, [u32; 2])) {
        let scale = texts.scale;
        let mut laid_out = Vec::with_capacity(texts.texts.len());
        for ExtractedText { text, font } in &texts.texts {
            if let Some(described) = describe(&text.text, &text.look, *font, scale) {
                let layout = self.scene_layouts.get(&mut self.fonts, &described);
                laid_out.push((text, layout));
            }
        }
        self.scene_layouts.end_frame();
        let mut draws = Vec::with_capacity(laid_out.len());
        for (text, layout) in &laid_out {
            let position = position_of(text, layout.size(), *target, scale);
            // A shadow is in whole pixels, as the text is.
            let shadow = text.look.shadow.map_or(0.0, |shadow| shadow.width * scale);
            let shadow = shadow.round();
            draws.extend(layers(layout, &text.look, position, scale, shadow));
        }
        if !self.format.has_srgb_suffix() {
            draws.iter_mut().for_each(encode_colors);
        }
        self.prepare(gpu, *target, &draws);
    }

    /// Sends the glyphs of `draws` to the GPU, in place of those before.
    pub(super) fn prepare(&mut self, gpu: Gpu<'_>, target: [u32; 2], draws: &[TextDraw<'_>]) {
        self.prepared = None;
        self.screen
            .prepare(gpu.0, gpu.1, &mut self.fonts, target, draws);
    }

    /// Draws the prepared glyphs over what `target` shows.
    pub(super) fn render(&self, gpu: Gpu<'_>, target: &wgpu::TextureView, label: &str) {
        let mut encoder = gpu
            .0
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        self.screen.render(&mut encoder, target);
        gpu.1.submit(std::iter::once(encoder.finish()));
    }
}

impl RenderState {
    /// Draws the texts of the scene over the finished picture, at the size of the display.
    pub(super) fn draw_texts(
        &mut self,
        output: &wgpu::TextureView,
        texts: &ExtractedTexts,
        stores: Stores<'_>,
    ) {
        let (width, height) = self.dimensions();
        let gpu = (&self.context.device, &self.context.queue);
        self.text
            .draw_scene(gpu, (output, [width, height]), texts, stores);
    }
}

/// The name under which `Fonts` has a font of the game.
fn family_of(font: AssetId) -> String {
    format!("asset {}", font.id())
}

/// The text as `vibe-text` lays it out, in pixels, of which a length of the look has `scale`.
/// `None` for a size that cannot be drawn.
fn describe(text: &str, look: &TextLook, font: Option<AssetId>, scale: f32) -> Option<Text> {
    let size = look.size * scale;
    if !(size.is_finite() && size > 0.0) {
        return None;
    }
    // A glyph larger than the atlas has no place in it.
    let mut style = TextStyle::new(size.min(TEXT_ATLAS_SIZE as f32));
    style.family = font.map(family_of);
    let described = Text::new(text, style).with_align(look.align.into());
    Some(match look.width {
        Some(width) => described.with_width((width * scale).max(0.0)),
        None => described,
    })
}

/// What a text is drawn as, from the back to the front: its shadow, its outline, and its
/// glyphs. Each is drawn for the whole text before the next, so that the outline of a glyph
/// does not cover the glyph beside it.
///
/// `position` and `shadow_by`, how far the shadow is moved, are in pixels of the layout, of which
/// a length of the look has `scale`.
fn layers<'a>(
    layout: &'a TextLayout,
    look: &TextLook,
    position: [f32; 2],
    scale: f32,
    shadow_by: f32,
) -> impl Iterator<Item = TextDraw<'a>> {
    let outline = look.outline.filter(|outline| outline.width > 0.0);
    let width = outline.map_or(0.0, |outline| outline.width * scale);
    // The outline of a text covers the inside of its glyphs too.
    let outline_only = move |position, color| TextDraw {
        layout,
        position,
        color: [0.0; 4],
        outline: Some(TextOutline { width, color }),
    };
    let glyphs_only = move |position, color| TextDraw {
        layout,
        position,
        color,
        outline: None,
    };
    let behind = [position[0] + shadow_by, position[1] + shadow_by];
    let shadow = look.shadow.map(|shadow| match outline {
        Some(_) => outline_only(behind, shadow.color),
        None => glyphs_only(behind, shadow.color),
    });
    let outline = outline.map(|outline| outline_only(position, outline.color));
    let glyphs = glyphs_only(position, look.color);
    shadow.into_iter().chain(outline).chain([glyphs])
}

/// Where the top left corner of a text is, in whole pixels, so that its glyphs are sharp.
fn position_of(text: &TextOnScreen, size: (f32, f32), target: [u32; 2], scale: f32) -> [f32; 2] {
    let at = text.place.fractions();
    let along = |at: f32, target: u32, size: f32, offset: f32| {
        (at * (target as f32 - size) + offset * scale).round()
    };
    [
        along(at[0], target[0], size.0, text.offset[0]),
        along(at[1], target[1], size.1, text.offset[1]),
    ]
}

/// Encodes the colours of a text for a target that does not do it, so that they are on the
/// screen what they are on a target that does.
fn encode_colors(draw: &mut TextDraw<'_>) {
    let encode = |color: &mut [f32; 4]| {
        for channel in &mut color[..3] {
            *channel = match *channel {
                low if low <= 0.003_130_8 => low * 12.92,
                high => 1.055 * high.powf(1.0 / 2.4) - 0.055,
            };
        }
    };
    encode(&mut draw.color);
    if let Some(outline) = &mut draw.outline {
        encode(&mut outline.color);
    }
}

#[cfg(test)]
mod tests;
