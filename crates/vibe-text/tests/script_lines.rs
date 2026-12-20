//! REQ-TEXT-003: all ten scripts of criterion 1 in one line, and parts of a text with their
//! own weight and font (criterion 3). Each script alone is in `scripts.rs`.

mod common;

use std::collections::HashSet;

use common::{
    assert_complete, assert_width, drawn, keys, keys_of, layout, style, Drawn, ARABIC, CHINESE,
    DEVANAGARI, HEBREW, INTER, JAPANESE, KOREAN, SIZE, THAI,
};
use vibe_text::{Fonts, GlyphKey, Text, TextLayout, TextStyle};

/// One word of each script, with the family that draws it, in the order of the requirement.
const WORDS: [(&str, &str); 10] = [
    ("Hello", INTER),
    ("Ελληνικά", INTER),
    ("Привет", INTER),
    ("مرحبا", ARABIC),
    ("שלום", HEBREW),
    ("हिन्दी", DEVANAGARI),
    ("สวัสดี", THAI),
    ("中文", CHINESE),
    ("日本語", JAPANESE),
    ("한국어", KOREAN),
];

/// Hebrew follows Arabic in the text, and the two, with the space between them, are one run
/// from right to left: Hebrew is drawn left of Arabic.
const VISUAL: [usize; 10] = [0, 1, 2, 4, 3, 5, 6, 7, 8, 9];

/// Asserts that a line has the glyphs of each word as the word alone has them, and that the
/// ink of the words is apart, with an empty column between, from left to right in the order
/// `VISUAL`.
fn assert_words(fonts: &mut Fonts, line: &TextLayout) {
    let glyphs = drawn(fonts, line);
    let mut extents = Vec::new();
    for (word, family) in WORDS {
        let alone = keys(fonts, word, family);
        let found: Vec<&Drawn> = glyphs.iter().filter(|g| alone.contains(&g.key)).collect();
        let found_keys: Vec<GlyphKey> = found.iter().map(|g| g.key).collect();
        assert_eq!(found_keys, alone, "{word}");
        let columns = found.iter().flat_map(|g| g.columns.iter().copied());
        let left = columns.clone().min().expect("ink");
        extents.push((word, left, columns.max().expect("ink")));
    }
    for pair in VISUAL.windows(2) {
        let (first, _, right) = extents[pair[0]];
        let (second, left, _) = extents[pair[1]];
        assert!(
            right + 1 < left,
            "{first} ends at {right}, before {second} at {left}"
        );
    }
}

#[test]
fn req_text_003_1_all_ten_scripts_in_one_line_take_their_fonts_in_turn() {
    let mut fonts = common::fonts();
    let text = WORDS.map(|(word, _)| word).join(" ");
    let line = layout(&mut fonts, &text, INTER);
    assert_eq!(line.lines().len(), 1);
    assert_words(&mut fonts, &line);
    assert_complete(&mut fonts, &line, &text);
}

#[test]
fn req_text_003_1_3_all_ten_scripts_in_one_line_of_parts_with_their_own_font() {
    let mut fonts = common::fonts();
    let mut text = Text::new(format!("{} ", WORDS[0].0), style(WORDS[0].1));
    for (i, (word, family)) in WORDS.iter().enumerate().skip(1) {
        let space = if i + 1 < WORDS.len() { " " } else { "" };
        text = text.with_span(format!("{word}{space}"), style(family));
    }
    let line = fonts.layout(&text);
    assert_eq!(line.lines().len(), 1);
    assert_words(&mut fonts, &line);
    assert_eq!(fonts.take_reports(), Vec::new());
}

#[test]
fn req_text_003_1_without_the_fonts_of_the_scripts_their_characters_are_missing() {
    // The fonts of the tests, not of the machine, draw the scripts: the built-in font alone
    // reports them.
    let mut fonts = Fonts::new();
    let text = WORDS.map(|(word, _)| word).join(" ");
    fonts.layout(&Text::new(text, TextStyle::new(SIZE)));
    let missing: Vec<String> = fonts
        .take_reports()
        .into_iter()
        .map(|report| report.to_string())
        .collect();
    for character in ['م', 'ש', 'ह', 'ส', '中', '日', '한'] {
        let name = format!("U+{:04X}", u32::from(character));
        assert!(
            missing.iter().any(|report| report.contains(&name)),
            "{character}: {missing:?}"
        );
    }
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// The glyphs of one part of a line, told by its colour, and their keys.
fn part(glyphs: &[Drawn], color: [f32; 4]) -> (Vec<&Drawn>, Vec<GlyphKey>) {
    let part: Vec<&Drawn> = glyphs.iter().filter(|g| g.color == Some(color)).collect();
    let keys = part.iter().map(|g| g.key).collect();
    (part, keys)
}

#[test]
fn req_text_003_3_parts_have_their_own_weight() {
    let mut fonts = common::fonts();
    let regular = style(INTER);
    let bold = style(INTER).with_weight(700);
    let text = Text::new("Hello ", regular.clone().with_color(RED))
        .with_span("Hello", bold.clone().with_color(BLUE));
    let line = fonts.layout(&text);
    // HarfBuzz: "Hello " of the regular face and "Hello" of the bold one.
    assert_width(&line, 107.657 + 99.922, "regular and bold");
    let glyphs = drawn(&mut fonts, &line);
    let (light, light_keys) = part(&glyphs, RED);
    let (heavy, heavy_keys) = part(&glyphs, BLUE);
    assert_eq!(light_keys, keys_of(&mut fonts, "Hello ", regular));
    assert_eq!(heavy_keys, keys_of(&mut fonts, "Hello", bold));
    assert!(light_keys.iter().all(|key| !heavy_keys.contains(key)));
    // The same letters, drawn bold, cover more.
    let ink = |part: &[&Drawn]| part.iter().map(|g| g.coverage).sum::<u64>();
    let (light, heavy) = (ink(&light), ink(&heavy));
    assert!(heavy * 4 > light * 5, "bold {heavy}, regular {light}");
    assert_eq!(fonts.take_reports(), Vec::new());
}

#[test]
fn req_text_003_3_parts_have_their_own_font() {
    let mut fonts = common::fonts();
    let built_in = TextStyle::new(SIZE);
    let text = Text::new("Hello ", built_in.clone().with_color(RED))
        .with_span("Hello ", style(INTER).with_color(GREEN))
        .with_span("שלום", style(HEBREW).with_color(BLUE));
    let line = fonts.layout(&text);
    // Six characters of the built-in font, each 0.6 of the size, then HarfBuzz's widths.
    assert_width(&line, 144.0 + 107.657 + 89.08, "three fonts");
    let glyphs = drawn(&mut fonts, &line);
    let expected = [
        (RED, keys_of(&mut fonts, "Hello ", built_in)),
        (GREEN, keys_of(&mut fonts, "Hello ", style(INTER))),
        (BLUE, keys_of(&mut fonts, "שלום", style(HEBREW))),
    ];
    let mut right = f32::MIN;
    for (color, keys) in expected {
        let (part, part_keys) = part(&glyphs, color);
        assert_eq!(part_keys, keys, "{color:?}");
        let left = part.iter().map(|g| g.x).fold(f32::MAX, f32::min);
        assert!(right < left, "{color:?} starts after the part before");
        right = part.iter().map(|g| g.x).fold(f32::MIN, f32::max);
    }
    let built_in_keys: HashSet<GlyphKey> = part(&glyphs, RED).1.into_iter().collect();
    assert!(part(&glyphs, GREEN)
        .1
        .iter()
        .all(|key| !built_in_keys.contains(key)));
    assert_eq!(fonts.take_reports(), Vec::new());
}
