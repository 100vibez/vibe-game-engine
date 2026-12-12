//! REQ-TEXT-001: text looks the same on every machine. These tests use no GPU and no font of
//! the operating system.

use vibe_text::{FontError, Fonts, Text, TextReport, TextStyle, BUILTIN_FAMILY};

/// A second font from the repository, as a game would bring one.
const INTER: &[u8] = include_bytes!("../../vibe-editor/assets/fonts/Inter-Regular.ttf");
/// The bold and the italic face of the same family and release, for the tests only.
const INTER_BOLD: &[u8] = include_bytes!("fonts/Inter-Bold.ttf");
const INTER_ITALIC: &[u8] = include_bytes!("fonts/Inter-Italic.ttf");
/// One face with every weight from 100 to 900: a variable font.
const INTER_VARIABLE: &[u8] = include_bytes!("fonts/InterVariable.ttf");

fn width(fonts: &mut Fonts, text: &str, style: TextStyle) -> f32 {
    fonts.layout(&Text::new(text, style)).size().0
}

/// The pictures of all glyphs of a text, whether each has one.
fn drawn(fonts: &mut Fonts, text: &str) -> Vec<bool> {
    let layout = fonts.layout(&Text::new(text, TextStyle::new(20.0)));
    let glyphs: Vec<_> = layout.place([0.0, 0.0]).collect();
    glyphs
        .into_iter()
        .map(|glyph| fonts.rasterize(glyph.key).is_some())
        .collect()
}

#[test]
fn req_text_001_1_the_built_in_font_draws_without_any_other_font() {
    let mut fonts = Fonts::new();
    assert_eq!(fonts.families(), vec![BUILTIN_FAMILY.to_string()]);
    assert_eq!(drawn(&mut fonts, "Az09"), vec![true; 4]);
    assert!(fonts.take_reports().is_empty());
}

#[test]
fn req_text_001_2_widths_and_line_breaks_are_fixed_numbers() {
    let mut fonts = Fonts::new();
    // Every character of the built-in font is 0.6 of the size wide.
    assert_eq!(
        width(&mut fonts, "Hello, world!", TextStyle::new(20.0)),
        156.0
    );
    assert_eq!(width(&mut fonts, "0123456789", TextStyle::new(10.0)), 60.0);

    let text = Text::new(
        "The quick brown fox jumps over the lazy dog",
        TextStyle::new(20.0),
    )
    .with_width(200.0);
    let layout = fonts.layout(&text);
    let widths: Vec<f32> = layout.lines().iter().map(|line| line.width).collect();
    // "The quick brown", "fox jumps over" and "the lazy dog": the spaces at the ends of the
    // lines are not counted.
    assert_eq!(widths, vec![180.0, 168.0, 144.0]);
    assert_eq!(layout.size(), (200.0, 78.0));
}

#[test]
fn req_text_001_3_a_game_font_is_used_by_its_family() {
    let mut fonts = Fonts::new();
    let families = fonts
        .load("Inter-Regular.ttf", INTER.to_vec())
        .expect("Inter loads");
    assert_eq!(families, vec!["Inter".to_string()]);
    assert!(fonts.has_family("Inter"));

    let built_in = width(&mut fonts, "Hello", TextStyle::new(20.0));
    let inter = width(
        &mut fonts,
        "Hello",
        TextStyle::new(20.0).with_family("Inter"),
    );
    assert_ne!(built_in, inter);
    // A weight or style the file does not have uses the nearest face of the same family.
    let bold = TextStyle::new(20.0)
        .with_family("Inter")
        .with_weight(700)
        .italic();
    assert_eq!(width(&mut fonts, "Hello", bold), inter);
    assert!(fonts.take_reports().is_empty());
}

/// The width of "Hello" in `style`, with only the face of `file` loaded.
fn width_with_only(file: &[u8], style: TextStyle) -> f32 {
    let mut fonts = Fonts::new();
    fonts.load("Inter.ttf", file.to_vec()).expect("Inter loads");
    width(&mut fonts, "Hello", style)
}

#[test]
fn req_text_001_3_a_weight_and_a_style_choose_their_face() {
    let inter = TextStyle::new(20.0).with_family("Inter");
    let (bold_style, italic_style) = (inter.clone().with_weight(700), inter.clone().italic());
    // Each face alone, asked for by its own weight and style. Their widths differ, so a
    // width tells which face drew the text.
    let regular = width_with_only(INTER, inter.clone());
    let bold = width_with_only(INTER_BOLD, bold_style.clone());
    let italic = width_with_only(INTER_ITALIC, italic_style.clone());
    assert!(
        regular != bold && regular != italic && bold != italic,
        "the three faces have different widths: {regular}, {bold}, {italic}"
    );

    let mut fonts = Fonts::new();
    for (name, file) in [
        ("Inter-Regular.ttf", INTER),
        ("Inter-Bold.ttf", INTER_BOLD),
        ("Inter-Italic.ttf", INTER_ITALIC),
    ] {
        let families = fonts.load(name, file.to_vec()).expect("Inter loads");
        assert_eq!(families, vec!["Inter".to_string()]);
    }
    assert_eq!(width(&mut fonts, "Hello", inter), regular);
    assert_eq!(width(&mut fonts, "Hello", bold_style), bold);
    assert_eq!(width(&mut fonts, "Hello", italic_style), italic);
    assert!(fonts.take_reports().is_empty());
}

#[test]
fn req_text_001_3_a_weight_or_a_style_the_family_lacks_uses_the_nearest_face() {
    let inter = TextStyle::new(20.0).with_family("Inter");
    let regular = width_with_only(INTER, inter.clone());
    let bold = width_with_only(INTER_BOLD, inter.clone().with_weight(700));
    let italic = width_with_only(INTER_ITALIC, inter.clone().italic());

    // With one face, every weight and style of the family gets that face.
    for weight in [100, 400, 900] {
        let style = inter.clone().with_weight(weight);
        assert_eq!(
            width_with_only(INTER_BOLD, style),
            bold,
            "bold face, {weight}"
        );
    }
    let style = inter.clone().with_weight(700);
    assert_eq!(width_with_only(INTER, style), regular, "regular face, 700");
    assert_eq!(
        width_with_only(INTER_ITALIC, inter.clone()),
        italic,
        "upright"
    );

    // With two, the nearest as CSS chooses: above 500 the heavier face first, below 400 the
    // lighter one first.
    let mut fonts = Fonts::new();
    for (name, file) in [("Inter-Regular.ttf", INTER), ("Inter-Bold.ttf", INTER_BOLD)] {
        fonts.load(name, file.to_vec()).expect("Inter loads");
    }
    let width_at =
        |fonts: &mut Fonts, weight| width(fonts, "Hello", inter.clone().with_weight(weight));
    assert_eq!(width_at(&mut fonts, 600), bold);
    assert_eq!(width_at(&mut fonts, 300), regular);
    assert!(fonts.take_reports().is_empty());
}

#[test]
fn req_text_001_3_a_variable_font_draws_the_weight_asked_for() {
    let mut fonts = Fonts::new();
    let families = fonts
        .load("InterVariable.ttf", INTER_VARIABLE.to_vec())
        .expect("Inter loads");
    let [family] = families.as_slice() else {
        panic!("one family: {families:?}");
    };
    let style = TextStyle::new(20.0).with_family(family.clone());
    let widths: Vec<f32> = [100, 400, 700, 900]
        .into_iter()
        .map(|weight| width(&mut fonts, "Hello", style.clone().with_weight(weight)))
        .collect();
    // Heavier glyphs of Inter are wider, so each weight was drawn as its own.
    assert!(
        widths.windows(2).all(|pair| pair[0] < pair[1]),
        "{widths:?}"
    );
    assert!(fonts.take_reports().is_empty());
}

#[test]
fn req_text_001_4_a_font_that_cannot_be_loaded_is_reported_once_and_replaced() {
    let mut fonts = Fonts::new();
    let error = fonts
        .load("broken.ttf", vec![0; 64])
        .expect_err("not a font");
    assert_eq!(
        error,
        FontError::NotAFont {
            name: "broken.ttf".to_string()
        }
    );
    assert_eq!(
        fonts.take_reports(),
        vec![TextReport::FontNotLoaded("broken.ttf".to_string())]
    );

    let style = TextStyle::new(20.0).with_family("Broken");
    let replaced = width(&mut fonts, "Hello", style.clone());
    assert_eq!(width(&mut fonts, "Hello", style), replaced);
    assert_eq!(replaced, width(&mut fonts, "Hello", TextStyle::new(20.0)));
    assert_eq!(
        fonts.take_reports(),
        vec![TextReport::FamilyNotFound("Broken".to_string())]
    );
}

#[test]
fn req_text_001_5_a_character_no_font_has_is_a_box_reported_once() {
    let mut fonts = Fonts::new();
    // The built-in font has no Chinese characters.
    assert_eq!(drawn(&mut fonts, "a漢b"), vec![true; 3]);
    assert_eq!(drawn(&mut fonts, "漢"), vec![true]);
    assert_eq!(
        fonts.take_reports(),
        vec![TextReport::MissingCharacter('漢')]
    );

    let style = TextStyle::new(20.0);
    let with = fonts.layout(&Text::new("a漢b", style.clone()));
    let without = fonts.layout(&Text::new("a b", style));
    let keys = |layout: &vibe_text::TextLayout| -> Vec<_> {
        layout
            .place([0.0, 0.0])
            .map(|glyph| (glyph.key, glyph.x))
            .collect()
    };
    let (with, without) = (keys(&with), keys(&without));
    assert_eq!((with[0], with[2]), (without[0], without[2]));
}

#[test]
fn req_text_001_6_system_fonts_only_when_asked_for() {
    let mut fonts = Fonts::new();
    fonts.layout(&Text::new("Ωμέγα Жж", TextStyle::new(20.0)));
    assert_eq!(fonts.families(), vec![BUILTIN_FAMILY.to_string()]);
    fonts.load_system_fonts();
    assert!(fonts.has_family(BUILTIN_FAMILY));
}
