use super::*;
use crate::{FontFile, Text, TextStyle};

const INTER: &[u8] = include_bytes!("../../../vibe-editor/assets/fonts/Inter-Regular.ttf");

/// The size of the font in the picture that a field is compared with.
const LARGE: f32 = 1024.0;

/// The keys of the glyphs of a text in a font, at a size that no field is made for.
fn keys(fonts: &mut Fonts, family: &str, text: &str) -> Vec<GlyphKey> {
    let mut style = TextStyle::new(20.0);
    style.family = Some(family.to_string());
    let layout = fonts.layout(&Text::new(text, style));
    layout.glyphs().map(|glyph| glyph.key).collect()
}

/// How far the glyph reaches outside of its edge at a point, in texels, read between the four
/// nearest texels as a GPU does.
fn distance_at(field: &GlyphField, [x, y]: Point) -> f32 {
    let (x, y) = (x - field.left as f32 - 0.5, y + field.top as f32 - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let at = |right: usize, down: usize| {
        let row = (top as usize + down) * field.width as usize;
        let byte = field.distances[row + left as usize + right];
        (f32::from(byte) / 255.0 * 2.0 - 1.0) * FIELD_REACH
    };
    let (x, y) = (x - left, y - top);
    let above = at(0, 0) * (1.0 - x) + at(1, 0) * x;
    let below = at(0, 1) * (1.0 - x) + at(1, 1) * x;
    above * (1.0 - y) + below * y
}

/// How far the edge that the field gives is from the true one on average, in pixels of a font
/// of the size [`LARGE`].
fn edge_error(fonts: &mut Fonts, key: GlyphKey) -> f32 {
    let field = fonts.field(key).expect("the glyph has a shape");
    let large = CacheKey {
        font_size_bits: LARGE.to_bits(),
        flags: CacheKeyFlags::DISABLE_HINTING,
        ..key.0
    };
    let picture = fonts.rasterize(GlyphKey(large)).expect("the same glyph");
    let scale = LARGE / FIELD_SIZE;
    let (mut wrong, mut at_the_edge) = (0.0, 1.0);
    for (index, coverage) in picture.coverage.iter().enumerate() {
        let (x, y) = (index as u32 % picture.width, index as u32 / picture.width);
        let x = (x as i32 + picture.left) as f32 + 0.5;
        let y = (y as i32 - picture.top) as f32 + 0.5;
        let seen = distance_at(&field, [x / scale, y / scale]) * scale + 0.5;
        wrong += (seen.clamp(0.0, 1.0) - f32::from(*coverage) / 255.0).abs();
        at_the_edge += f32::from(u8::from(!matches!(coverage, 0 | 255)));
    }
    wrong / at_the_edge
}

#[test]
fn req_text_006_3_the_edge_of_a_field_is_the_edge_of_the_glyph() {
    let mut fonts = Fonts::new();
    let file = FontFile::new(INTER.to_vec()).expect("a font");
    fonts.add_as("Inter", &file);
    for family in [crate::BUILTIN_FAMILY, "Inter"] {
        for key in keys(&mut fonts, family, "AOQSWag&@8%#") {
            let error = edge_error(&mut fonts, key);
            // A texel has 16 pixels.
            assert!(error < 1.2, "{family}, {key:?}: {error} pixels of {LARGE}");
        }
    }
}

#[test]
fn a_field_holds_the_distance_to_the_edge_on_both_sides() {
    let mut fonts = Fonts::new();
    // Half of the picture is covered, 40 pixels wide and 60 high.
    let picture = GlyphImage {
        width: 40,
        height: 60,
        left: 4,
        top: 60,
        coverage: vec![255; 40 * 60],
    };
    let field = field_of(&picture, FIELD_REACH);
    assert_eq!((field.width, field.height), (20 + 24, 30 + 24));
    assert_eq!((field.left, field.top), (2 - 12, 30 + 12));
    let middle = 15.0 - 30.0;
    for (x, expected) in [
        (2.0 - 11.0, -11.0),
        (2.0 - 3.5, -3.5),
        (2.0, 0.0),
        (2.0 + 4.5, 4.5),
        (2.0 + 8.0, 8.0),
        (22.0 + 6.0, -6.0),
    ] {
        let distance = distance_at(&field, [x, middle]);
        assert!((distance - expected).abs() < 0.1, "{x}: {distance}");
    }
    // Around a corner, the distance is that to the corner, which is a little rounded.
    let corner = distance_at(&field, [2.0 - 3.0, -30.0 - 4.0]);
    assert!((corner + 5.0).abs() < 0.25, "{corner}");

    let space = keys(&mut fonts, crate::BUILTIN_FAMILY, " ");
    assert_eq!(fonts.field(space[0]), None);
}

#[test]
fn a_glyph_has_one_field_wherever_it_is_in_a_text() {
    let mut fonts = Fonts::new();
    let mut same = keys(&mut fonts, crate::BUILTIN_FAMILY, "aaaaaaa\naaa");
    same.dedup();
    assert_eq!(same.len(), 1);

    let layout = fonts.layout(&Text::new("ab\na", TextStyle::new(64.0)));
    let places: Vec<_> = layout.glyphs().map(|glyph| (glyph.x, glyph.y)).collect();
    // A character is 0.6 times as wide as the size of the font, and a line 1.3 times as high.
    assert!(
        (places[1].0 - places[0].0 - 38.4).abs() < 0.01,
        "{places:?}"
    );
    assert!(
        (places[2].1 - places[0].1 - 83.2).abs() < 0.01,
        "{places:?}"
    );
}
