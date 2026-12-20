//! What the tests of the scripts of REQ-TEXT-003 share: the fonts of `fonts/`, whose README
//! says where each comes from, and the glyphs of a layout with their pictures. No GPU and no
//! font of the operating system.
//!
//! The expected widths, numbers of glyphs and orders in the tests are HarfBuzz's (`hb-shape`
//! 15.2.0) on the same files at the same size, a shaper other than the one the engine uses. A
//! glyph is told by its key, which names its font and its glyph in the font, and not where it
//! is drawn.
#![allow(dead_code)]

use std::collections::BTreeSet;

use vibe_text::{Fonts, GlyphImage, GlyphKey, PlacedGlyph, Text, TextLayout, TextStyle};

/// The size of the text in pixels. HarfBuzz's numbers in the tests are for this size.
pub const SIZE: f32 = 40.0;

pub const INTER: &str = "Inter";
pub const ARABIC: &str = "Noto Sans Arabic";
pub const HEBREW: &str = "Noto Sans Hebrew";
pub const DEVANAGARI: &str = "Noto Sans Devanagari";
pub const THAI: &str = "Noto Sans Thai";
pub const CHINESE: &str = "Noto Sans SC";
pub const JAPANESE: &str = "Noto Sans JP";
pub const KOREAN: &str = "Noto Sans KR";

/// The font files, in the order of loading, which is the order in which they stand in for
/// each other. The sets of characters of the three subsets do not overlap.
const FILES: [(&str, &[u8]); 9] = [
    (
        "Inter-Regular.ttf",
        include_bytes!("../../../vibe-editor/assets/fonts/Inter-Regular.ttf"),
    ),
    ("Inter-Bold.ttf", include_bytes!("../fonts/Inter-Bold.ttf")),
    (
        "NotoSansArabic-Regular.ttf",
        include_bytes!("../fonts/NotoSansArabic-Regular.ttf"),
    ),
    (
        "NotoSansHebrew-Regular.ttf",
        include_bytes!("../fonts/NotoSansHebrew-Regular.ttf"),
    ),
    (
        "NotoSansDevanagari-Regular.ttf",
        include_bytes!("../fonts/NotoSansDevanagari-Regular.ttf"),
    ),
    (
        "NotoSansThai-Regular.ttf",
        include_bytes!("../fonts/NotoSansThai-Regular.ttf"),
    ),
    (
        "NotoSansSC-Regular-subset.otf",
        include_bytes!("../fonts/NotoSansSC-Regular-subset.otf"),
    ),
    (
        "NotoSansJP-Regular-subset.otf",
        include_bytes!("../fonts/NotoSansJP-Regular-subset.otf"),
    ),
    (
        "NotoSansKR-Regular-subset.otf",
        include_bytes!("../fonts/NotoSansKR-Regular-subset.otf"),
    ),
];

/// The built-in font with every font of the tests.
pub fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    for (name, data) in FILES {
        if let Err(error) = fonts.load(name, data.to_vec()) {
            panic!("{name}: {error}");
        }
    }
    for family in [
        INTER, ARABIC, HEBREW, DEVANAGARI, THAI, CHINESE, JAPANESE, KOREAN,
    ] {
        assert!(fonts.has_family(family), "{family}: {:?}", fonts.families());
    }
    fonts
}

pub fn style(family: &str) -> TextStyle {
    TextStyle::new(SIZE).with_family(family)
}

pub fn layout(fonts: &mut Fonts, text: &str, family: &str) -> TextLayout {
    fonts.layout(&Text::new(text, style(family)))
}

/// A glyph of a layout as it is drawn, with the layout's top left corner at 0, 0.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub key: GlyphKey,
    /// Where the glyph starts, in pixels from the left of the text.
    pub x: f32,
    pub color: Option<[f32; 4]>,
    /// The smallest box around its pixels with any coverage: left, top, right and bottom, the
    /// right and bottom outside. `None` for a glyph that covers nothing, such as a space.
    pub ink: Option<[i32; 4]>,
    /// The columns in which at least one of its pixels has coverage.
    pub columns: BTreeSet<i32>,
    /// The sum of its coverage.
    pub coverage: u64,
}

/// The glyphs of a layout, from left to right, with their pictures.
pub fn drawn(fonts: &mut Fonts, layout: &TextLayout) -> Vec<Drawn> {
    let places: Vec<PlacedGlyph> = layout.place([0.0, 0.0]).collect();
    let mut glyphs: Vec<Drawn> = layout
        .glyphs()
        .zip(places)
        .map(|(glyph, placed)| {
            let pixels = fonts
                .rasterize(placed.key)
                .map_or_else(Vec::new, |image| covered(&placed, &image));
            Drawn {
                key: glyph.key,
                x: glyph.x,
                color: glyph.color,
                ink: ink_box(&pixels),
                columns: pixels.iter().map(|&(x, _, _)| x).collect(),
                coverage: pixels.iter().map(|&(_, _, c)| u64::from(c)).sum(),
            }
        })
        .collect();
    glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
    glyphs
}

/// The pixels of a glyph's picture that have coverage, at their places in the text: column,
/// row and coverage.
fn covered(placed: &PlacedGlyph, image: &GlyphImage) -> Vec<(i32, i32, u8)> {
    let width = image.width as usize;
    let (left, top) = (placed.x + image.left, placed.y - image.top);
    image
        .coverage
        .iter()
        .enumerate()
        .filter(|(_, &coverage)| coverage > 0)
        .map(|(i, &coverage)| {
            let (column, row) = ((i % width) as i32, (i / width) as i32);
            (left + column, top + row, coverage)
        })
        .collect()
}

fn ink_box(pixels: &[(i32, i32, u8)]) -> Option<[i32; 4]> {
    let xs = pixels.iter().map(|&(x, _, _)| x);
    let ys = pixels.iter().map(|&(_, y, _)| y);
    Some([
        xs.clone().min()?,
        ys.clone().min()?,
        xs.max()? + 1,
        ys.max()? + 1,
    ])
}

/// How many runs of columns without any coverage lie between columns with coverage.
pub fn gaps(glyphs: &[Drawn]) -> usize {
    let columns: BTreeSet<i32> = glyphs
        .iter()
        .flat_map(|g| g.columns.iter().copied())
        .collect();
    let columns: Vec<i32> = columns.into_iter().collect();
    columns
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > 1)
        .count()
}

/// The keys of a text's glyphs from left to right.
pub fn keys(fonts: &mut Fonts, text: &str, family: &str) -> Vec<GlyphKey> {
    keys_of(fonts, text, style(family))
}

/// The keys of a text's glyphs in a style, from left to right.
pub fn keys_of(fonts: &mut Fonts, text: &str, style: TextStyle) -> Vec<GlyphKey> {
    let layout = fonts.layout(&Text::new(text, style));
    drawn(fonts, &layout)
        .iter()
        .map(|glyph| glyph.key)
        .collect()
}

/// The one glyph of a text of one glyph.
pub fn key(fonts: &mut Fonts, text: &str, family: &str) -> GlyphKey {
    let keys = keys(fonts, text, family);
    assert_eq!(keys.len(), 1, "{text}");
    keys[0]
}

/// Asserts a width in pixels, HarfBuzz's to a thousandth of a pixel.
pub fn assert_width(layout: &TextLayout, expected: f32, what: &str) {
    let width = layout.size().0;
    assert!(
        (width - expected).abs() < 0.01,
        "{what}: {width} px, HarfBuzz {expected} px"
    );
}

/// Asserts that no font lacked a character, and that every glyph but the spaces is drawn.
pub fn assert_complete(fonts: &mut Fonts, layout: &TextLayout, text: &str) {
    let glyphs = drawn(fonts, layout);
    let blank = glyphs.iter().filter(|glyph| glyph.ink.is_none()).count();
    assert_eq!(
        blank,
        text.matches(' ').count(),
        "{text}: glyphs without ink"
    );
    assert_eq!(fonts.take_reports(), Vec::new(), "{text}");
}
