//! The texts that are drawn over the finished picture: those of the scene (REQ-TEXT-005), and
//! the debug overlay over them ([`super::overlay`]). And the texts in the world, which a pass of
//! the render graph draws ([`world`]).
//!
//! The first two use the same pipeline and the same atlas of glyphs, and all use the same fonts:
//! those of the world that is drawn, which its menus are measured with too
//! ([`crate::game_fonts`]).

use std::sync::Arc;

use vibe_assets::AssetId;
use vibe_renderer::{
    FixedView, ScreenBoxes, ScreenText, TextDraw, TextLook, TextOnScreen, TextOutline,
    TEXT_ATLAS_SIZE,
};
use vibe_text::{LayoutCache, Text, TextLayout, TextStyle};

use self::menus::menu_draws;
use self::view_menus::ViewMenus;
use self::world::WorldTexts;
use super::extraction::{ExtractedMenu, ExtractedText, ExtractedTexts, SceneText};
use super::RenderState;
use crate::asset_loading::{Found, Stores};
use crate::game_fonts::{FontsSeen, GameFonts};
use crate::ui::{MenuArea, MenuUnits, ScreenArea};

mod menus;
mod view_menus;
mod world;

/// A device and its queue.
type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

/// The texts and menus of a frame, the size of its target in pixels, and the fixed view of the
/// game if it has one.
type Prepared = (ExtractedTexts, [u32; 2], Option<FixedView>);

/// What the texts are drawn with.
pub(crate) struct FrameText {
    /// The fonts of the world that is drawn. Until the first frame, and for a world without
    /// menus, they are fonts of this renderer alone.
    pub(super) fonts: GameFonts,
    pub(super) overlay_layouts: LayoutCache,
    screen: ScreenText,
    /// What draws the boxes of menus, made with the first menu.
    boxes: Option<ScreenBoxes>,
    /// What draws the menus in the pixels of a fixed view, made with the first such menu.
    view_menus: Option<ViewMenus>,
    /// The number of menus that are prepared.
    menu_parts: usize,
    format: wgpu::TextureFormat,
    scene_layouts: LayoutCache,
    world: WorldTexts,
    /// What `fonts` were when the layouts and the glyphs were made.
    seen: FontsSeen,
    /// The texts of the scene whose glyphs `screen` has, the size of their target and the
    /// fixed view. `None` when `screen` has something else.
    prepared: Option<Prepared>,
}

impl FrameText {
    /// Makes what is needed to draw on targets of `format`.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self::with_fonts(device, format, GameFonts::new())
    }

    /// The same, with these fonts, of which nothing is laid out or drawn yet.
    fn with_fonts(device: &wgpu::Device, format: wgpu::TextureFormat, fonts: GameFonts) -> Self {
        let seen = fonts.lock().seen();
        Self {
            fonts,
            overlay_layouts: LayoutCache::new(),
            screen: ScreenText::new(device, format),
            boxes: None,
            view_menus: None,
            menu_parts: 0,
            format,
            scene_layouts: LayoutCache::new(),
            world: WorldTexts::default(),
            seen,
            prepared: None,
        }
    }

    /// Draws the texts and the menus of the scene over what the target shows, at the size of
    /// the target in pixels, with the fixed view of the game if it has one. Texts and menus
    /// that are those of the frame before are only drawn: nothing is laid out, made or sent to
    /// the GPU.
    fn draw_scene(
        &mut self,
        gpu: Gpu<'_>,
        target: (&wgpu::TextureView, [u32; 2], Option<FixedView>),
        texts: &ExtractedTexts,
        stores: Stores<'_>,
    ) {
        self.follow_fonts(gpu.0, stores);
        if texts.is_empty() {
            return;
        }
        let texts = Self::ready(texts, stores);
        if texts.is_empty() {
            return;
        }
        let prepared = (texts, target.1, target.2);
        if self.prepared.as_ref() != Some(&prepared) {
            self.prepare_scene(gpu, &prepared);
            self.prepared = Some(prepared);
        }
        self.render(gpu, target.0, "Screen Text Encoder");
    }

    /// Takes the fonts of the world that is drawn, and brings them to the loaded fonts of
    /// its store, in their order (REQ-UI-002, criterion 8). The menus of the world are
    /// measured with the same fonts, so they have what is added here at once.
    ///
    /// When the fonts were made again, because a font left its store, has other data there
    /// than the glyphs were made from (REQ-ASSET-030), or has its place before another, this
    /// starts again without any glyph. A removal waits for the end of the uses, so this is
    /// seldom. When a font was added, all texts are laid out again: it can have a character
    /// that a text did not find before.
    pub(super) fn follow_fonts(&mut self, device: &wgpu::Device, stores: Stores<'_>) {
        let of_world = stores.game_fonts().filter(|fonts| !fonts.is(&self.fonts));
        if let Some(fonts) = of_world {
            *self = Self::with_fonts(device, self.format, fonts.clone());
        }
        stores.follow_fonts(&mut self.fonts.lock());
        let now = self.fonts.lock().seen();
        if now.made != self.seen.made {
            *self = Self::with_fonts(device, self.format, self.fonts.clone());
        } else if now != self.seen {
            self.seen = now;
            self.scene_layouts = LayoutCache::new();
            self.prepared = None;
            self.world.layouts = LayoutCache::new();
            self.world.shown.clear();
        }
    }

    /// The texts and menus that can be drawn now, with the font that each is drawn in:
    /// without those whose font is still loading, and with the built-in font for those whose
    /// font failed.
    fn ready(texts: &ExtractedTexts, stores: Stores<'_>) -> ExtractedTexts {
        let ready = texts.texts.iter();
        let ready = ready
            .filter_map(|text| Self::with_font(text, stores))
            .collect();
        let menu = |shown: &ExtractedMenu| {
            let menu = Self::with_font(&shown.menu, stores)?;
            Some(ExtractedMenu {
                menu,
                state: shown.state,
            })
        };
        let menus = texts.menus.iter().filter_map(menu).collect();
        ExtractedTexts {
            texts: ready,
            menus,
            scale: texts.scale,
        }
    }

    /// The same for one text. `None` while its font is loading. A font that is loaded is
    /// among the fonts: [`Self::follow_fonts`] ran with the same stores.
    pub(super) fn with_font<T: SceneText>(
        text: &ExtractedText<T>,
        stores: Stores<'_>,
    ) -> Option<ExtractedText<T>> {
        let font = match text.font.map(|id| (id, stores.font(id))) {
            Some((_, Found::Waiting)) => return None,
            None | Some((_, Found::Failed)) => None,
            Some((id, Found::Loaded(_))) => Some(id),
        };
        let text = Arc::clone(&text.text);
        Some(ExtractedText { text, font })
    }

    /// Lays out the texts and the menus that changed, and sends all glyphs and boxes to the
    /// GPU. The menus in the pixels of the view are drawn on its picture.
    fn prepare_scene(&mut self, gpu: Gpu<'_>, (texts, target, view): &Prepared) {
        let scale = texts.scale;
        let mut laid_out = Vec::with_capacity(texts.texts.len());
        for ExtractedText { text, font } in &texts.texts {
            if let Some(described) = describe(&text.text, &text.look, *font, scale) {
                let fonts = &mut self.fonts.lock().fonts;
                let layout = self.scene_layouts.get(fonts, &described);
                laid_out.push((text, layout));
            }
        }
        let window = ScreenArea {
            size: *target,
            scale,
        };
        let in_view = MenuArea::of(MenuUnits::ViewPixels, window, *view);
        let (mut menus, mut on_view) = (Vec::new(), Vec::new());
        for menu in &texts.menus {
            if view.is_some() && menu.menu.text.units == MenuUnits::ViewPixels {
                on_view.push(self.lay_out_menu(menu, in_view.screen));
            } else {
                menus.push(self.lay_out_menu(menu, window));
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
        let encode = !self.format.has_srgb_suffix();
        if encode {
            draws.iter_mut().for_each(encode_colors);
        }
        let (menu_draws, boxes) = menu_draws(&menus, encode);
        let mut parts: Vec<&[TextDraw<'_>]> = vec![&draws];
        parts.extend(menu_draws.iter().map(Vec::as_slice));
        let mut set = self.fonts.lock();
        self.screen
            .prepare_parts(gpu.0, gpu.1, &mut set.fonts, *target, &parts);
        drop(set);
        self.prepare_boxes(gpu, *target, &boxes);
        self.prepare_view_menus(gpu, (in_view, *target), &on_view, encode);
    }

    /// Sends the glyphs of `draws` to the GPU, in place of those before.
    pub(super) fn prepare(&mut self, gpu: Gpu<'_>, target: [u32; 2], draws: &[TextDraw<'_>]) {
        self.prepared = None;
        self.menu_parts = 0;
        if let Some(view) = &mut self.view_menus {
            view.hide();
        }
        let fonts = &mut self.fonts.lock().fonts;
        self.screen.prepare(gpu.0, gpu.1, fonts, target, draws);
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
        let view = crate::ui::fixed_view(&self.pipeline_config.smoothing);
        let gpu = (&self.context.device, &self.context.queue);
        self.text
            .draw_scene(gpu, (output, [width, height], view), texts, stores);
    }
}

/// The name under which `Fonts` has a font of the game.
pub(crate) fn family_of(font: AssetId) -> String {
    format!("asset {}", font.id())
}

/// The text as `vibe-text` lays it out, in pixels, of which a length of the look has `scale`.
/// `None` for a size that cannot be drawn.
pub(crate) fn describe(
    text: &str,
    look: &TextLook,
    font: Option<AssetId>,
    scale: f32,
) -> Option<Text> {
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
    encode_color(&mut draw.color);
    if let Some(outline) = &mut draw.outline {
        encode_color(&mut outline.color);
    }
}

/// Encodes one linear colour as the display shows it.
fn encode_color(color: &mut [f32; 4]) {
    for channel in &mut color[..3] {
        *channel = match *channel {
            low if low <= 0.003_130_8 => low * 12.92,
            high => 1.055 * high.powf(1.0 / 2.4) - 0.055,
        };
    }
}

#[cfg(test)]
mod tests;
