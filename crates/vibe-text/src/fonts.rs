//! The fonts that text can use.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use cosmic_text::fontdb::{self, Language, Source, Stretch, Style, Weight};
use cosmic_text::{FontSystem, SwashCache};

use crate::fallback::{kept, EngineFallback};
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

/// The content of a font file, such as a `.ttf` or `.otf` file, that was read and checked.
///
/// This is what a store of assets keeps for a font. Clones share the bytes, and so do the
/// [`Fonts`] that the file is added to.
///
/// ```
/// use vibe_text::{FontFile, BUILTIN_FONT};
///
/// assert!(FontFile::new(BUILTIN_FONT.to_vec()).is_some());
/// assert!(FontFile::new(b"not a font".to_vec()).is_none());
/// ```
#[derive(Clone, Debug)]
pub struct FontFile {
    bytes: Arc<Vec<u8>>,
}

impl FontFile {
    /// Takes the content of a font file. `None` when it is not a font that can be read.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        let bytes = Arc::new(bytes);
        let faces = fontdb::Database::new().load_font_source(Source::Binary(bytes.clone()));
        (!faces.is_empty()).then_some(Self { bytes })
    }

    /// The bytes of the file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// The fonts that texts can use, and what is needed to lay out and draw with them.
///
/// It starts with the built-in font only, [`crate::BUILTIN_FONT`]. A game adds its fonts
/// with [`Self::load`]. The fonts of the operating system are used only after
/// [`Self::load_system_fonts`].
///
/// When a font has no glyph for a character, the next one in the order of replacements is
/// used: first the family the text asks for, then the built-in font, then the other fonts in
/// the order in which they were added, whatever their names are. Only a font with a face in
/// the weight of the text is taken so; when none of them has the character, the faces of
/// other weights follow in the order of the shaping library.
pub struct Fonts {
    pub(crate) system: FontSystem,
    pub(crate) scaler: SwashCache,
    families: HashSet<String>,
    /// The families of the fonts that were added, each once, in the order of adding.
    added: Vec<&'static str>,
    reported: HashSet<TextReport>,
    reports: Vec<TextReport>,
}

impl Fonts {
    /// Fonts with only the built-in font.
    #[must_use]
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        database.load_font_source(Source::Binary(Arc::new(BUILTIN_FONT)));
        let mut fonts = Self {
            system: system_of(database, &[]),
            scaler: SwashCache::new(),
            families: HashSet::new(),
            added: Vec::new(),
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
        for family in &families {
            self.replaces_after_the_others(family);
        }
        self.update_families();
        Ok(families)
    }

    /// Adds a font file under a family name that the caller chooses, in place of the names,
    /// the weight and the style that the file has. A text that asks for `family`, regular, is
    /// drawn with exactly this file, also when another file has the same names.
    ///
    /// Of a file with several faces, the first is added.
    pub fn add_as(&mut self, family: &str, file: &FontFile) {
        let database = self.system.db_mut();
        let faces = database.load_font_source(Source::Binary(file.bytes.clone()));
        let first = faces.first().and_then(|id| database.face(*id)).cloned();
        for id in faces {
            database.remove_face(id);
        }
        // A `FontFile` has at least one face.
        let Some(mut face) = first else { return };
        face.families = vec![(family.to_string(), Language::English_UnitedStates)];
        face.weight = Weight::NORMAL;
        face.style = Style::Normal;
        face.stretch = Stretch::Normal;
        database.push_face_info(face);
        self.replaces_after_the_others(family);
        self.update_families();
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

    /// Puts a family that is new at the end of the order of replacements. The shaping
    /// library takes that order when it is made, so it is made again around the same faces;
    /// what it had worked out for the texts so far is worked out again when they are laid out.
    fn replaces_after_the_others(&mut self, family: &str) {
        if self.added.iter().any(|added| *added == family) {
            return;
        }
        self.added.push(kept(family));
        let empty = system_of(fontdb::Database::new(), &[]);
        let (_, database) = std::mem::replace(&mut self.system, empty).into_locale_and_db();
        self.system = system_of(database, &self.added);
    }
}

/// The shaping library around these faces, with the families of the added fonts in the order
/// of adding.
fn system_of(database: fontdb::Database, added: &[&'static str]) -> FontSystem {
    let order = EngineFallback::new(added);
    FontSystem::new_with_locale_and_db_and_fallback(LOCALE.to_string(), database, order)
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
