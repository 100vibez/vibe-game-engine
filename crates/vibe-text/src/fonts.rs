//! The fonts that text can use.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use cosmic_text::fontdb::{self, Source};
use cosmic_text::{FontSystem, SwashCache};

use crate::fallback::EngineFallback;
use crate::{BUILTIN_FAMILY, BUILTIN_FONT};

/// The locale for choosing between forms of characters. It is fixed, so that the same text
/// looks the same on every machine.
const LOCALE: &str = "en-US";

/// A font that could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// The data is not a font that can be read.
    NotAFont {
        /// The name the font was loaded under.
        name: String,
    },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFont { name } => write!(f, "'{name}' is not a font that can be read"),
        }
    }
}

impl std::error::Error for FontError {}

/// Something about the fonts or a text that a program should know. Each is reported once,
/// to the log as a warning and to [`Fonts::take_reports`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TextReport {
    /// A font could not be loaded. Texts that ask for it use the next font in the order of
    /// replacements.
    FontNotLoaded(String),
    /// A text asks for a family that no loaded font has. It is drawn with the next font in
    /// the order of replacements.
    FamilyNotFound(String),
    /// No font has this character. It is drawn as an empty box.
    MissingCharacter(char),
}

impl fmt::Display for TextReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FontNotLoaded(name) => write!(f, "the font '{name}' could not be loaded"),
            Self::FamilyNotFound(family) => write!(f, "no font has the family '{family}'"),
            Self::MissingCharacter(c) => {
                write!(
                    f,
                    "no font has the character '{c}' (U+{:04X})",
                    u32::from(*c)
                )
            }
        }
    }
}

/// The fonts that texts can use, and what is needed to lay out and draw with them.
///
/// It starts with the built-in font only, [`crate::BUILTIN_FONT`]. A game adds its fonts
/// with [`Self::load`]. The fonts of the operating system are used only after
/// [`Self::load_system_fonts`].
///
/// When a font has no glyph for a character, the next one in the order of replacements is
/// used: first the family the text asks for, then the built-in font, then the other loaded
/// fonts in the order in which they were loaded.
pub struct Fonts {
    pub(crate) system: FontSystem,
    pub(crate) scaler: SwashCache,
    families: HashSet<String>,
    reported: HashSet<TextReport>,
    reports: Vec<TextReport>,
}

impl Fonts {
    /// Fonts with only the built-in font.
    #[must_use]
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        database.load_font_source(Source::Binary(Arc::new(BUILTIN_FONT)));
        let system = FontSystem::new_with_locale_and_db_and_fallback(
            LOCALE.to_string(),
            database,
            EngineFallback,
        );
        let mut fonts = Self {
            system,
            scaler: SwashCache::new(),
            families: HashSet::new(),
            reported: HashSet::new(),
            reports: Vec::new(),
        };
        fonts.update_families();
        debug_assert!(fonts.has_family(BUILTIN_FAMILY));
        fonts
    }

    /// Loads a font file, such as a `.ttf` or `.otf` file of the game. `name` names it in
    /// reports, for example the path of the file.
    ///
    /// Returns the families that the file has. The texts refer to the font by family,
    /// weight and style.
    ///
    /// # Errors
    ///
    /// [`FontError::NotAFont`] when the data cannot be read as a font. This is also reported
    /// once as [`TextReport::FontNotLoaded`].
    pub fn load(&mut self, name: &str, data: Vec<u8>) -> Result<Vec<String>, FontError> {
        let ids = self
            .system
            .db_mut()
            .load_font_source(Source::Binary(Arc::new(data)));
        let database = self.system.db();
        let mut families: Vec<String> = ids
            .iter()
            .filter_map(|id| database.face(*id))
            .flat_map(|face| face.families.iter().map(|(family, _)| family.clone()))
            .collect();
        families.dedup();
        if families.is_empty() {
            self.report(TextReport::FontNotLoaded(name.to_string()));
            return Err(FontError::NotAFont {
                name: name.to_string(),
            });
        }
        self.update_families();
        Ok(families)
    }

    /// Adds the fonts of the operating system. They differ between machines and do not exist
    /// on the web, so a game asks for them only when it must.
    pub fn load_system_fonts(&mut self) {
        self.system.db_mut().load_system_fonts();
        self.update_families();
    }

    /// Whether a loaded font has this family.
    #[must_use]
    pub fn has_family(&self, family: &str) -> bool {
        self.families.contains(family)
    }

    /// The families of the loaded fonts, sorted.
    #[must_use]
    pub fn families(&self) -> Vec<String> {
        let mut families: Vec<String> = self.families.iter().cloned().collect();
        families.sort();
        families
    }

    /// The reports since the last call, oldest first. Each one is made only once in the life
    /// of these fonts.
    pub fn take_reports(&mut self) -> Vec<TextReport> {
        std::mem::take(&mut self.reports)
    }

    /// Reports something once: to the log, and to [`Self::take_reports`].
    pub(crate) fn report(&mut self, report: TextReport) {
        if self.reported.insert(report.clone()) {
            log::warn!("Text: {report}");
            self.reports.push(report);
        }
    }

    fn update_families(&mut self) {
        self.families = self
            .system
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(family, _)| family.clone()))
            .collect();
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Fonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fonts")
            .field("families", &self.families())
            .finish_non_exhaustive()
    }
}
