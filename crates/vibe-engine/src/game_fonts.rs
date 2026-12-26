//! The fonts of a world as its texts are laid out with them: one set, which the menus are
//! measured with and which the renderer draws with, so that a text has the same glyphs in
//! both (REQ-UI-002, criterion 8; ADR-0029).
//!
//! The set has the built-in font and every loaded font of the store, whether a text names
//! it or not: a character that the font of a text lacks comes from the others, in the order
//! in which the set has them. That order is by the path of the font's file as the table of
//! names holds it, then by the handle, and not by when a file was read, which differs from
//! run to run. A font without a name comes after those that have one.

use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use vibe_assets::{AssetId, AssetNames, Assets};
use vibe_text::{FontFile, Fonts};

use crate::render::family_of_font;

/// A font of the game that the set has.
struct Held {
    /// The path of its file, if its handle has a name.
    path: Option<String>,
    id: AssetId,
    /// The file that was added. It is kept, so that no other file can have its place in
    /// memory while it is compared with the file of the store.
    file: FontFile,
}

impl Held {
    /// Named fonts by their path, then those without a name, then by the handle.
    fn order(&self, other: &Self) -> Ordering {
        let key = |font: &Self| (font.path.is_none(), font.path.clone(), font.id.id());
        key(self).cmp(&key(other))
    }

    /// Whether this is the same file under the same handle.
    fn is(&self, id: AssetId, file: &FontFile) -> bool {
        self.id == id && std::ptr::eq(self.file.bytes(), file.bytes())
    }
}

/// What a user of the set last saw of it. While it is the same, a text is laid out as before
/// and a glyph that was drawn is still the glyph of its key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FontsSeen {
    /// How often the set was made again from the built-in font. The glyphs that were made
    /// from the set before are then those of other fonts.
    pub made: u64,
    /// The number of fonts of the game. A font that was added can have a character that a
    /// text did not find before.
    pub count: usize,
}

/// The fonts of a world: the built-in one, and the loaded fonts of the game in their order.
pub(crate) struct FontSet {
    /// What lays out and draws with them.
    pub fonts: Fonts,
    held: Vec<Held>,
    made: u64,
}

impl FontSet {
    fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            held: Vec::new(),
            made: 0,
        }
    }

    /// What a user compares with what it saw before.
    pub fn seen(&self) -> FontsSeen {
        FontsSeen {
            made: self.made,
            count: self.held.len(),
        }
    }

    /// Whether the set has this font of the game.
    pub fn has(&self, id: AssetId) -> bool {
        self.held.iter().any(|font| font.id == id)
    }

    /// The fonts of the game that the set has, in their order.
    #[cfg(test)]
    pub fn ids(&self) -> Vec<AssetId> {
        self.held.iter().map(|font| font.id).collect()
    }

    /// Brings the set to the loaded fonts of a store, in their order. A font that comes
    /// after those of the set is added. Any other change makes the set again from the
    /// built-in font: a font that left its store or has other data there (REQ-ASSET-030),
    /// and one whose place is before a font of the set.
    pub fn follow(&mut self, names: Option<&AssetNames>, store: Option<&Assets<FontFile>>) {
        let path = |id| Some(names?.name_of(id)?.as_str());
        let loaded = |id| store.and_then(|store| store.get_by_id(id));
        let same = |font: &Held| {
            loaded(font.id).is_some_and(|file| font.is(font.id, file))
                && path(font.id) == font.path.as_deref()
        };
        if store.map_or(0, Assets::len) == self.held.len() && self.held.iter().all(same) {
            return;
        }
        let fonts = store.into_iter().flat_map(Assets::iter);
        let mut wanted: Vec<Held> = fonts
            .map(|(id, file)| Held {
                path: path(*id).map(str::to_string),
                id: *id,
                file: file.clone(),
            })
            .collect();
        wanted.sort_by(Held::order);
        let begins_with_held = self.held.len() <= wanted.len()
            && self
                .held
                .iter()
                .zip(&wanted)
                .all(|(held, font)| held.is(font.id, &font.file));
        if !begins_with_held {
            *self = Self {
                made: self.made + 1,
                ..Self::new()
            };
        }
        for font in &wanted[self.held.len()..] {
            self.fonts.add_as(&family_of_font(font.id), &font.file);
        }
        self.held = wanted;
    }
}

/// The set of fonts of a world, in the hands of each of its users. The menus and the
/// renderer of a world have the same one.
#[derive(Clone)]
pub(crate) struct GameFonts(Arc<Mutex<FontSet>>);

impl GameFonts {
    /// With the built-in font only.
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(FontSet::new())))
    }

    /// The set, for one use. Nothing else may ask for it before this use ends: each use is
    /// one statement.
    pub fn lock(&self) -> MutexGuard<'_, FontSet> {
        // A panic while the set was held leaves the fonts as they were added.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether these are the same fonts, and not only equal ones.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
