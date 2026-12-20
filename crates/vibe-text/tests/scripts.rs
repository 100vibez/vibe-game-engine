//! REQ-TEXT-003, criterion 1: each script of the requirement alone, as HarfBuzz arranges it with
//! the same fonts. The scripts in one line, and criterion 3, are in `script_lines.rs`.

mod common;

use std::collections::HashSet;

use common::{
    assert_complete, assert_width, drawn, gaps, key, keys, layout, style, ARABIC, CHINESE,
    DEVANAGARI, HEBREW, INTER, JAPANESE, KOREAN, THAI,
};
use vibe_text::{Fonts, GlyphKey, Text};

#[test]
fn req_text_003_1_latin_is_kerned_and_greek_and_cyrillic_marks_join_their_letters() {
    let mut fonts = common::fonts();
    // "AV" moves closer than "A" and "V" side by side.
    let pair = layout(&mut fonts, "AV", INTER);
    assert_width(&pair, 52.462, "AV");
    let apart = layout(&mut fonts, "A", INTER).size().0 + layout(&mut fonts, "V", INTER).size().0;
    assert!((apart - 55.196).abs() < 0.01, "A and V: {apart}");

    // A letter and a combining accent are drawn as the accented letter.
    for (combined, single, width) in [("α\u{301}", "ά", 26.563), ("и\u{306}", "й", 23.652)] {
        assert_eq!(
            keys(&mut fonts, combined, INTER),
            vec![key(&mut fonts, single, INTER)]
        );
        assert_width(&layout(&mut fonts, combined, INTER), width, combined);
    }

    // From left to right, each letter its own glyph.
    for (word, width) in [("Ελληνικά", 181.095), ("Привет", 142.422)] {
        let letters: Vec<GlyphKey> = word
            .chars()
            .map(|letter| key(&mut fonts, &letter.to_string(), INTER))
            .collect();
        assert_eq!(keys(&mut fonts, word, INTER), letters, "{word}");
        let layout = layout(&mut fonts, word, INTER);
        assert_width(&layout, width, word);
        assert_complete(&mut fonts, &layout, word);
    }
}

#[test]
fn req_text_003_1_arabic_letters_join_and_run_from_right_to_left() {
    let mut fonts = common::fonts();
    // HarfBuzz draws a beh as a body and a dot. Three behs are an initial, a medial and a
    // final body, none of them the body of a beh alone, and three dots.
    let alone: HashSet<GlyphKey> = keys(&mut fonts, "ب", ARABIC).into_iter().collect();
    let two: HashSet<GlyphKey> = keys(&mut fonts, "بب", ARABIC).into_iter().collect();
    let three_keys = keys(&mut fonts, "ببب", ARABIC);
    let three: HashSet<GlyphKey> = three_keys.iter().copied().collect();
    assert_eq!(
        (alone.len(), two.len(), three_keys.len(), three.len()),
        (2, 3, 6, 4)
    );
    assert_eq!(
        alone.intersection(&three).count(),
        1,
        "only the dot is shared"
    );
    assert!(two.is_subset(&three), "the initial and the final body");
    assert_width(&layout(&mut fonts, "ب", ARABIC), 39.72, "ب");

    // The joined word is one stroke: every column of its picture has coverage. Apart, the
    // letters leave two runs of empty columns.
    let joined = layout(&mut fonts, "ببب", ARABIC);
    assert_width(&joined, 68.2, "ببب");
    assert_eq!(gaps(&drawn(&mut fonts, &joined)), 0, "joined");
    let apart = layout(&mut fonts, "ب ب ب", ARABIC);
    assert_eq!(gaps(&drawn(&mut fonts, &apart)), 2, "apart");
    assert_complete(&mut fonts, &apart, "ب ب ب");

    // Reh does not join the letter after it: the first letter, reh, is on the right.
    let reh = key(&mut fonts, "ر", ARABIC);
    let dal = key(&mut fonts, "د", ARABIC);
    assert_eq!(keys(&mut fonts, "رد", ARABIC), vec![dal, reh]);
    assert_width(&layout(&mut fonts, "رد", ARABIC), 32.56, "رد");

    let word = layout(&mut fonts, "مرحبا", ARABIC);
    assert_eq!(word.glyph_count(), 6);
    assert_width(&word, 84.16, "مرحبا");
    assert_complete(&mut fonts, &word, "مرحبا");
}

#[test]
fn req_text_003_1_hebrew_runs_from_right_to_left_in_a_left_to_right_line() {
    let mut fonts = common::fonts();
    let alef = key(&mut fonts, "א", HEBREW);
    let bet = key(&mut fonts, "ב", HEBREW);
    assert_eq!(keys(&mut fonts, "אב", HEBREW), vec![bet, alef]);
    assert_width(&layout(&mut fonts, "אב", HEBREW), 48.16, "אב");

    // The dagesh takes no room and is drawn inside the bet.
    let pointed = layout(&mut fonts, "בּ", HEBREW);
    assert_width(&pointed, 22.88, "bet with dagesh");
    let glyphs = drawn(&mut fonts, &pointed);
    let ink = |is_bet: bool| {
        glyphs
            .iter()
            .find(|g| (g.key == bet) == is_bet)
            .and_then(|g| g.ink)
    };
    let (outer, inner) = (ink(true).expect("a bet"), ink(false).expect("a dagesh"));
    assert!(
        outer[0] <= inner[0]
            && inner[2] <= outer[2]
            && outer[1] <= inner[1]
            && inner[3] <= outer[3],
        "the dagesh {inner:?} is inside the bet {outer:?}"
    );

    // In a Latin line, the Hebrew word keeps its own order.
    let latin = ["a", "b", "c", "d"].map(|letter| key(&mut fonts, letter, INTER));
    let expected = vec![latin[0], latin[1], bet, alef, latin[2], latin[3]];
    let line = layout(&mut fonts, "ab אב cd", INTER);
    let order: Vec<GlyphKey> = drawn(&mut fonts, &line)
        .iter()
        .map(|glyph| glyph.key)
        .filter(|key| expected.contains(key))
        .collect();
    assert_eq!(order, expected);
    assert_complete(&mut fonts, &line, "ab אב cd");
}

#[test]
fn req_text_003_1_devanagari_vowel_signs_move_and_conjuncts_form() {
    let mut fonts = common::fonts();
    let ka = key(&mut fonts, "क", DEVANAGARI);
    // The sign of the vowel i comes after ka and is drawn before it.
    let ki = layout(&mut fonts, "कि", DEVANAGARI);
    let glyphs = drawn(&mut fonts, &ki);
    assert_eq!(glyphs.len(), 2);
    assert!(glyphs[0].key != ka && glyphs[1].key == ka, "{glyphs:?}");
    let ink = |is_ka: bool| {
        glyphs
            .iter()
            .find(|g| (g.key == ka) == is_ka)
            .and_then(|g| g.ink)
    };
    let (sign, letter) = (ink(false).expect("a sign"), ink(true).expect("ka"));
    assert!(
        sign[0] < letter[0],
        "the sign {sign:?} starts left of ka {letter:?}"
    );
    assert_width(&ki, 41.08, "कि");

    // Ka, virama and ssa are one glyph.
    let kssa = layout(&mut fonts, "क्ष", DEVANAGARI);
    assert_eq!(kssa.glyph_count(), 1);
    assert_width(&kssa, 28.68, "क्ष");

    let word = layout(&mut fonts, "हिन्दी", DEVANAGARI);
    assert_eq!(word.glyph_count(), 5);
    assert_width(&word, 75.56, "हिन्दी");
    assert_complete(&mut fonts, &word, "हिन्दी");
}

/// The glyphs of a Thai text that are not among `known`.
fn other(fonts: &mut Fonts, text: &str, known: &[GlyphKey]) -> Vec<GlyphKey> {
    let keys = keys(fonts, text, THAI);
    keys.into_iter()
        .filter(|key| !known.contains(key))
        .collect()
}

#[test]
fn req_text_003_1_thai_marks_stack_above_their_letter() {
    let mut fonts = common::fonts();
    let ko = key(&mut fonts, "ก", THAI);
    let tone = other(&mut fonts, "ก่", &[ko]);
    let vowel = other(&mut fonts, "กิ", &[ko]);
    assert_eq!((tone.len(), vowel.len()), (1, 1));

    // Over the vowel, the tone mark is another, smaller glyph, drawn above the vowel. Marks
    // take no room.
    let stacked = layout(&mut fonts, "กิ่", THAI);
    assert_width(&stacked, 24.0, "กิ่");
    let raised = other(&mut fonts, "กิ่", &[ko, vowel[0]]);
    assert_eq!(raised.len(), 1);
    assert_ne!(raised[0], tone[0]);
    let glyphs = drawn(&mut fonts, &stacked);
    let ink = |key: GlyphKey| glyphs.iter().find(|g| g.key == key).and_then(|g| g.ink);
    let (above, below) = (ink(raised[0]).expect("ink"), ink(vowel[0]).expect("ink"));
    assert!(
        above[3] <= below[1],
        "the tone mark {above:?} is above the vowel {below:?}"
    );

    let word = layout(&mut fonts, "สวัสดี", THAI);
    assert_eq!(word.glyph_count(), 6);
    assert_width(&word, 90.08, "สวัสดี");
    assert_complete(&mut fonts, &word, "สวัสดี");
}

/// Asserts that each glyph of a text starts one advance after the one before.
fn assert_advances(fonts: &mut Fonts, text: &str, family: &str, advance: f32) {
    let layout = layout(fonts, text, family);
    let starts: Vec<f32> = drawn(fonts, &layout).iter().map(|glyph| glyph.x).collect();
    assert_eq!(starts.len(), text.chars().count(), "{text}");
    for (i, start) in starts.iter().enumerate() {
        assert!(
            (start - i as f32 * advance).abs() < 0.01,
            "{text}: {starts:?}"
        );
    }
    assert_width(&layout, advance * starts.len() as f32, text);
    assert_complete(fonts, &layout, text);
}

#[test]
fn req_text_003_1_chinese_japanese_and_korean_are_set_on_their_squares() {
    let mut fonts = common::fonts();
    assert_advances(&mut fonts, "中文汉字", CHINESE, 40.0);
    assert_advances(&mut fonts, "ひらがなカタカナ", JAPANESE, 40.0);
    assert_advances(&mut fonts, "한국어", KOREAN, 36.8);

    // Conjoining jamo are drawn as their syllable.
    let syllable = key(&mut fonts, "한", KOREAN);
    assert_eq!(
        keys(&mut fonts, "\u{1112}\u{1161}\u{11AB}", KOREAN),
        vec![syllable]
    );

    // A line may break between ideographs, but does not start with a full stop.
    let text = Text::new("日本語。", style(JAPANESE)).with_width(120.0);
    let widths: Vec<f32> = fonts
        .layout(&text)
        .lines()
        .iter()
        .map(|line| line.width)
        .collect();
    assert_eq!(widths, vec![80.0, 80.0]);
    assert_eq!(fonts.take_reports(), Vec::new());
}
