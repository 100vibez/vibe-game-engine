//! Text that fits its place: a path cut in its middle, and the letters and colour of the
//! picture of a project that has none of its own.

use egui::{Color32, FontId, Painter};

use crate::shell::theme::tokens;

/// The ellipsis that stands for the characters left out.
const ELLIPSIS: char = '\u{2026}';

/// The share of the characters kept at the end of a path that is cut: the end names the
/// project's folder, which tells two projects apart better than the start.
const END_SHARE: f32 = 0.6;

/// The colours of the pictures of projects, one chosen by the name: the colours of kinds,
/// on which [`tokens::TEXT_ON_KIND`] has a contrast of 7:1 or more.
const PICTURE_COLOURS: [Color32; 6] = [
    tokens::KIND_MESH,
    tokens::KIND_CAMERA,
    tokens::KIND_SKY,
    tokens::KIND_CHARACTER,
    tokens::KIND_MATERIAL,
    tokens::KIND_FOLDER,
];

/// `text` as it fits in `width` points in `font`: whole when it fits, and otherwise its
/// start and its end around an ellipsis.
pub(super) fn middle_ellipsis(painter: &Painter, text: &str, font: &FontId, width: f32) -> String {
    let fits = |shown: &str| {
        let galley = painter.layout_no_wrap(shown.to_owned(), font.clone(), Color32::WHITE);
        galley.size().x <= width
    };
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    // The most characters that fit, found by halving: more kept never takes less room.
    let (mut fitting, mut too_many) = (0, chars.len());
    while too_many - fitting > 1 {
        let kept = usize::midpoint(fitting, too_many);
        if fits(&cut(&chars, kept)) {
            fitting = kept;
        } else {
            too_many = kept;
        }
    }
    cut(&chars, fitting)
}

/// `chars` with only `kept` of them, from the start and the end, around an ellipsis.
fn cut(chars: &[char], kept: usize) -> String {
    let end = ((kept as f32) * END_SHARE).round() as usize;
    let start = kept - end;
    let mut shown: String = chars[..start].iter().collect();
    shown.push(ELLIPSIS);
    shown.extend(&chars[chars.len() - end..]);
    shown
}

/// The letters of the picture of a project named `name`: the first letter of its first two
/// words, in capitals.
pub(super) fn initials(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The colour of the picture of a project named `name`: always the same for one name.
pub(super) fn picture_colour(name: &str) -> Color32 {
    // FNV-1a, which spreads short names that differ in one letter.
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    PICTURE_COLOURS[hash as usize % PICTURE_COLOURS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_the_first_two_words() {
        assert_eq!(initials("Space Courtyard"), "SC");
        assert_eq!(initials("demo"), "D");
        assert_eq!(initials("my-big game three"), "MB");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn a_name_keeps_its_colour() {
        assert_eq!(picture_colour("Demo"), picture_colour("Demo"));
    }

    #[test]
    fn a_cut_keeps_more_of_the_end() {
        let chars: Vec<char> = "abcdefghij".chars().collect();
        assert_eq!(cut(&chars, 5), "ab\u{2026}hij");
        assert_eq!(cut(&chars, 0), "\u{2026}");
    }

    /// REQ-EDITOR-201: a long path keeps its start and its end and fits its width.
    #[test]
    fn req_editor_201_a_long_path_is_cut_in_its_middle_to_fit() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            let font = FontId::proportional(11.0);
            let path = "/Users/someone/Clients/Northwind/Prototypes/2026/Space Courtyard";
            let shown = middle_ellipsis(painter, path, &font, 200.0);
            assert!(shown.starts_with("/Users"), "{shown}");
            assert!(shown.ends_with("Space Courtyard"), "{shown}");
            assert!(shown.contains(ELLIPSIS), "{shown}");
            let galley = painter.layout_no_wrap(shown, font.clone(), Color32::WHITE);
            assert!(galley.size().x <= 200.0);
            assert_eq!(middle_ellipsis(painter, "/short", &font, 200.0), "/short");
        });
        // Nothing draws this test's frame.
        output.textures_delta.clear();
    }
}
