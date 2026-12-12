//! Fonts and text layout for the Vibe game engine.
//!
//! This crate knows nothing about the GPU (`docs/decisions/ADR-0004-text-rendering.md`). It
//! holds the fonts, arranges the characters of a text, says how large the result is, and
//! turns single glyphs into pictures of their coverage. `vibe-renderer` draws them.
//!
//! - [`Fonts`] holds the fonts: the built-in one, those of the game, and the fonts of the
//!   operating system only when the game asks for them.
//! - [`Text`] describes a text: its parts, each with a [`TextStyle`], and a width to break at.
//! - [`Fonts::layout`] arranges a text into a [`TextLayout`], which has its size and glyphs.
//! - [`LayoutCache`] keeps layouts between frames, so that a text that does not change is
//!   not arranged again.
//!
//! ```
//! use vibe_text::{Fonts, Text, TextStyle};
//!
//! let mut fonts = Fonts::new();
//! let layout = fonts.layout(&Text::new("Hello", TextStyle::new(20.0)));
//! assert_eq!(layout.size(), (60.0, 26.0));
//! ```
//!
//! The library that shapes the text is an implementation detail: none of its types are part
//! of this crate's interface.

mod cache;
mod fallback;
mod field;
mod fonts;
mod layout;
mod raster;
mod style;

pub use cache::LayoutCache;
pub use field::{GlyphField, FIELD_REACH, FIELD_SIZE};
pub use fonts::{FontError, FontFile, Fonts, TextReport};
pub use layout::{FreeGlyph, GlyphKey, LineBox, PlacedGlyph, TextLayout};
pub use raster::GlyphImage;
pub use style::{Align, Text, TextStyle};

/// The font that comes with the engine: JetBrains Mono NL, Regular, version 2.304.
///
/// All its characters are equally wide. It is used for the debug overlay, and for any
/// character that the fonts of a game do not have.
pub const BUILTIN_FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMonoNL-Regular.ttf");

/// The licence of [`BUILTIN_FONT`], the SIL Open Font License 1.1. A program that contains the
/// font must carry this text.
pub const BUILTIN_FONT_LICENSE: &str = include_str!("../assets/fonts/JetBrainsMono-OFL.txt");

/// The family name of [`BUILTIN_FONT`].
pub const BUILTIN_FAMILY: &str = "JetBrains Mono NL";
