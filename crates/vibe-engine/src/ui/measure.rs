//! The texts of a menu, measured without a GPU, and the rows that they need (REQ-UI-002).
//!
//! The system that finds the cursor and the renderer lay out a menu with the same function,
//! [`measured`], each with fonts of its own that are made from the same font files.

use std::collections::HashMap;
use std::sync::Arc;

use vibe_assets::{AssetId, AssetNames, Assets, StoreVersion};
use vibe_core::ecs::{OptionalRes, Query, ResMut};
use vibe_renderer::TextLook;
use vibe_text::{FontFile, Fonts, LayoutCache, Text, TextLayout};

use super::layout::{place, units_of};
use super::{Menu, MenuItem, MenuLayout, ScreenArea};
use crate::render::{describe_text, family_of_font};

/// The height of a line, as a multiple of the size of the font. It is that of `vibe-text`.
const LINE_HEIGHT: f32 = 1.3;

/// A menu that is laid out: where its boxes are, and each of its texts as it is drawn.
pub(crate) struct Measured {
    /// The panel and the rows.
    pub layout: MenuLayout,
    /// The text of each item. `None` for a text of a size that cannot be drawn.
    pub texts: Vec<Option<Arc<TextLayout>>>,
}

/// The look of the text of an item: that of the menu, at the size of a label for a label.
pub(crate) fn item_look(menu: &Menu, item: &MenuItem) -> TextLook {
    let mut look = menu.look.text.clone();
    look.width = None;
    if let MenuItem::Label { .. } = item {
        look.size = menu.look.label_size;
    }
    look
}

/// Lays out a menu on a screen, in the font of the game with this handle or in the built-in
/// font. `lay_out` lays out one text with the fonts of the caller.
pub(crate) fn measured(
    menu: &Menu,
    font: Option<AssetId>,
    screen: ScreenArea,
    lay_out: &mut dyn FnMut(&Text) -> Arc<TextLayout>,
) -> Measured {
    let (units, scale) = units_of(screen);
    let described = menu.items.iter().map(|item| {
        let look = item_look(menu, item);
        describe_text(item.text(), &look, font, scale)
    });
    let described: Vec<Option<Text>> = described.collect();
    let mut texts: Vec<Option<Arc<TextLayout>>> = described
        .iter()
        .map(|text| text.as_ref().map(&mut *lay_out))
        .collect();
    let widest = texts.iter().flatten().map(|text| text.size().0);
    let row = row_width(menu, screen, widest.fold(0.0, f32::max));
    let mut heights = Vec::with_capacity(menu.items.len());
    for ((item, text), laid_out) in menu.items.iter().zip(&described).zip(&mut texts) {
        let is_wider = laid_out.as_ref().is_some_and(|one| one.size().0 > row);
        let lines = match (text, is_wider) {
            // A text that is wider than the row is broken into lines of the row.
            (Some(text), true) => {
                let broken = lay_out(&text.clone().with_width(row));
                let lines = broken.lines().len();
                *laid_out = Some(broken);
                lines
            }
            _ => item.text().split('\n').count(),
        };
        let lines = lines.max(1) as f32;
        heights.push(match item {
            MenuItem::Label { .. } => units(lines * menu.look.label_size * LINE_HEIGHT),
            MenuItem::Button { .. } if is_wider => {
                units(menu.look.button[1]).max(units(lines * menu.look.text.size * LINE_HEIGHT))
            }
            MenuItem::Button { .. } => units(menu.look.button[1]),
        });
    }
    Measured {
        layout: place(menu, screen, row, &heights),
        texts,
    }
}

/// The width of the rows of a menu whose widest text has `widest` pixels: that of a button of
/// the look, or that of the text if it is more, up to the share of the screen that the look
/// gives. A button of the look that is wider than that share keeps its width.
fn row_width(menu: &Menu, screen: ScreenArea, widest: f32) -> f32 {
    let (units, _) = units_of(screen);
    let button = units(menu.look.button[0]);
    let share = menu.look.widest_row;
    let share = if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let limit = (share * screen.size[0] as f32).floor().max(button);
    widest.ceil().clamp(button, limit)
}

/// What measures the texts of menus for [`MenuLayout::of`]: fonts, and the layouts of the
/// texts that were measured in the last frame.
///
/// It has the built-in font. The engine adds the fonts of the game that the menus name when
/// they are loaded, and measures a menu in the built-in font until its own font is there.
///
/// A program that lays out a menu itself, such as a test that clicks a button, uses the one of
/// the world (`world.resource_mut::<MenuTexts>()`): it has the fonts of the game. One that a
/// program makes has the built-in font only and no way to get another, so for a menu with a
/// font of its own it gives other rows than the game does; and it keeps every layout that it
/// made, because only the engine ends a frame of the one of the world.
///
/// ```
/// use vibe_engine::ui::{Menu, MenuLayout, MenuTexts, ScreenArea};
///
/// let screen = ScreenArea { size: [640, 360], scale: 1.0 };
/// let menu = Menu::new().label("A line that is much wider than the window that shows it");
/// let layout = MenuLayout::of(&menu, screen, &mut MenuTexts::new());
/// // The row ends at 80% of the screen, and the text has more than one line.
/// assert_eq!(layout.items[0].width, 512.0);
/// assert!(layout.items[0].height > 42.0);
/// ```
pub struct MenuTexts {
    fonts: Fonts,
    layouts: LayoutCache,
    /// The fonts of the game that `fonts` has, by the name that a look gives them.
    named: HashMap<String, AssetId>,
    /// What the store of the fonts answered when the fonts of the game were last looked at
    /// ([`Assets::outdated`]).
    seen: StoreVersion,
}
vibe_core::resource!(MenuTexts);

impl Default for MenuTexts {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuTexts {
    /// With the built-in font only.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            layouts: LayoutCache::new(),
            named: HashMap::new(),
            seen: StoreVersion::default(),
        }
    }

    /// Lays out a menu on a screen, in its font if that was added.
    pub(crate) fn lay_out(&mut self, menu: &Menu, screen: ScreenArea) -> Measured {
        let font = menu.look.text.font.as_ref();
        let font = font.and_then(|name| self.named.get(name)).copied();
        let (fonts, layouts) = (&mut self.fonts, &mut self.layouts);
        measured(menu, font, screen, &mut |text| layouts.get(fonts, text))
    }

    /// Adds a font of the game under the name that a look gives it.
    fn add(&mut self, name: &str, id: AssetId, file: &FontFile) {
        self.fonts.add_as(&family_of_font(id), file);
        self.named.insert(name.to_string(), id);
        // The font can have a character that a text did not find before.
        self.layouts = LayoutCache::new();
    }

    /// Starts again without the fonts of the game when one of them left its store, or has
    /// other data there than it was added with (REQ-ASSET-030), as the renderer does with
    /// its fonts. Those that are still named are added again from the store.
    fn forget_outdated(&mut self, fonts: &Assets<FontFile>) {
        let now = fonts.outdated();
        let seen = std::mem::replace(&mut self.seen, now);
        if now == seen {
            return;
        }
        if self.named.values().any(|id| fonts.is_outdated(*id, seen)) {
            *self = Self {
                seen: now,
                ..Self::new()
            };
        }
    }
}

/// The names and the fonts of a world, if it has them.
type FontsOfGame<'w> = (
    OptionalRes<'w, AssetNames>,
    OptionalRes<'w, Assets<FontFile>>,
);

/// Ends the frame of the kept layouts, and adds the fonts that menus name and that are
/// loaded, before the menus react to the input.
pub(crate) fn know_fonts(
    menus: Query<&Menu>,
    (names, fonts): FontsOfGame<'_>,
    mut texts: ResMut<MenuTexts>,
) {
    texts.layouts.end_frame();
    let (Some(names), Some(fonts)) = (names.get(), fonts.get()) else {
        return;
    };
    texts.forget_outdated(fonts);
    for menu in menus.iter() {
        let Some(name) = menu.look.text.font.as_deref() else {
            continue;
        };
        if texts.named.contains_key(name) {
            continue;
        }
        let id = names.find::<FontFile>(name).map(|handle| handle.id());
        if let Some((id, file)) = id.and_then(|id| Some((id, fonts.get_by_id(id)?))) {
            texts.add(name, id, file);
        }
    }
}

#[cfg(test)]
mod tests;
