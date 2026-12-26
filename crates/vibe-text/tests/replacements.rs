//! The order in which fonts give a character that the font of a text lacks: the built-in
//! font, then the others in the order in which they were added (REQ-TEXT-001, criterion 4;
//! REQ-UI-002, criterion 8 relies on it). No GPU and no font of the operating system.

use vibe_text::{FontFile, Fonts, Text, TextStyle};

const BOLD: &[u8] = include_bytes!("fonts/Inter-Bold.ttf");
const ITALIC: &[u8] = include_bytes!("fonts/Inter-Italic.ttf");

/// Characters that both faces of Inter have and the built-in font lacks. The two faces
/// draw them in different widths, so a width tells which font gave them.
const SHARED: &str = "\u{203b}\u{203b}\u{203b}\u{203b}";

fn file(bytes: &[u8]) -> FontFile {
    FontFile::new(bytes.to_vec()).expect("a font")
}

/// The width of the characters in the built-in font, which lacks them.
fn width(fonts: &mut Fonts) -> f32 {
    let text = Text::new(SHARED, TextStyle::new(40.0));
    fonts.layout(&text).size().0
}

/// The width when only this font can give the characters.
fn width_with_only(bytes: &[u8]) -> f32 {
    let mut fonts = Fonts::new();
    fonts.add_as("only", &file(bytes));
    let width = width(&mut fonts);
    assert!(fonts.take_reports().is_empty(), "it has the characters");
    width
}

/// The two widths, of the bold and of the italic face.
fn widths() -> (f32, f32) {
    let missing = width(&mut Fonts::new());
    let (bold, italic) = (width_with_only(BOLD), width_with_only(ITALIC));
    assert!((bold - italic).abs() > 1.0, "{bold} {italic}");
    assert!(bold != missing && italic != missing, "{missing}");
    (bold, italic)
}

/// The same font file with another name of the kind that programs read (the PostScript
/// name), in both spellings that a file holds it in. The length stays, so no table moves.
fn renamed(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let wide = |text: &str| -> Vec<u8> { text.bytes().flat_map(|byte| [0, byte]).collect() };
    let mut bytes = bytes.to_vec();
    let mut found = 0;
    for (from, to) in [
        (from.as_bytes().to_vec(), to.as_bytes().to_vec()),
        (wide(from), wide(to)),
    ] {
        let mut at = 0;
        while let Some(place) = bytes[at..]
            .windows(from.len())
            .position(|part| part == from)
        {
            bytes[at + place..at + place + to.len()].copy_from_slice(&to);
            at += place + to.len();
            found += 1;
        }
    }
    assert!(found > 0, "the file has the name");
    bytes
}

/// A file with two faces, made of two font files: the head of a collection, then each file
/// with the offsets of its tables moved to where the file lies.
fn collection(first: &[u8], second: &[u8]) -> Vec<u8> {
    let places = [20, 20 + first.len().next_multiple_of(4)];
    let mut file = b"ttcf\x00\x01\x00\x00\x00\x00\x00\x02".to_vec();
    for place in places {
        file.extend((place as u32).to_be_bytes());
    }
    for (place, font) in places.into_iter().zip([first, second]) {
        file.resize(place, 0);
        file.extend(font);
        let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
        for table in 0..tables {
            let field = place + 12 + table * 16 + 8;
            let offset: [u8; 4] = file[field..field + 4].try_into().expect("four bytes");
            let moved = u32::from_be_bytes(offset) + place as u32;
            file[field..field + 4].copy_from_slice(&moved.to_be_bytes());
        }
    }
    file
}

#[test]
fn req_text_001_the_font_that_was_added_first_gives_a_missing_character() {
    let (bold, italic) = widths();
    // The names are against the order of adding, and so would an order by name be.
    for (first, second, expected) in [(BOLD, ITALIC, bold), (ITALIC, BOLD, italic)] {
        let mut fonts = Fonts::new();
        fonts.add_as("z", &file(first));
        fonts.add_as("a", &file(second));
        assert_eq!(width(&mut fonts), expected);
        assert!(fonts.take_reports().is_empty());
    }
}

// The shaping library puts a font with "Emoji" in its name before all others, when it is not
// told an order.
#[test]
fn req_text_001_a_font_with_emoji_in_its_name_keeps_its_place() {
    let (bold, _) = widths();
    let emoji = renamed(ITALIC, "Inter-Italic", "Emoji-Italic");
    let mut fonts = Fonts::new();
    fonts.add_as("first", &file(BOLD));
    let families = fonts.load("emoji.ttf", emoji).expect("it loads");
    assert_eq!(families, ["Inter"]);
    // The italic face is taken for an upright text only as a replacement.
    assert_eq!(width(&mut fonts), bold);
}

// A file with several faces takes a place in the database of the shaping library for each,
// and frees them again: the font that is added next takes one of them.
#[test]
fn req_text_001_a_font_after_a_file_with_several_faces_keeps_its_place() {
    let (bold, italic) = widths();
    let both = FontFile::new(collection(BOLD, ITALIC)).expect("a collection");
    let mut fonts = Fonts::new();
    fonts.add_as("both", &both);
    fonts.add_as("after", &file(ITALIC));
    assert_eq!(width(&mut fonts), bold, "the first face of the file");

    let mut fonts = Fonts::new();
    fonts.add_as(
        "both",
        &FontFile::new(collection(ITALIC, BOLD)).expect("a collection"),
    );
    fonts.add_as("after", &file(BOLD));
    assert_eq!(width(&mut fonts), italic);
}
