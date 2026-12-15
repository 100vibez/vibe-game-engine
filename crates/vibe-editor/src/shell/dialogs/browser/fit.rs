//! Text that fits its place: a path cut in its middle, and the letters and colour of the
//! picture of a project that has none of its own.

use egui::{Color32, FontId, Painter};

use crate::shell::theme::tokens;

/// The ellipsis that stands for the characters left out.
const ELLIPSIS: char = '\u{2026}';

/// The share of the characters kept at the end of a path that is cut: the end names the
/// project's folder, which tells two projects apart better than the start.
const END_SHARE: f32 = 0.6;

/// The colours of the pictures of projects: the colours of kinds, on each of which
/// [`tokens::TEXT_ON_KIND`] has a contrast of 7:1 or more. The yellow of lights is left out,
/// as it is close to the gold of folders.
const PICTURE_COLOURS: [Color32; 7] = [
    tokens::KIND_MESH,
    tokens::KIND_CAMERA,
    tokens::KIND_SKY,
    tokens::KIND_CHARACTER,
    tokens::KIND_MATERIAL,
    tokens::KIND_FOLDER,
    tokens::KIND_SOUND,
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

/// Where the colour of a project named `name` is looked for first: always the same for one
/// name.
fn first_choice(name: &str) -> usize {
    // FNV-1a, which spreads short names that differ in one letter.
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    hash as usize % PICTURE_COLOURS.len()
}

/// The colours of the pictures of the projects named `names`, in the order of the list.
/// Each takes the colour its name chooses, or the next one that no project above it has,
/// so that no two share a colour while there are colours left.
pub(super) fn picture_colours<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Color32> {
    let mut taken = [false; PICTURE_COLOURS.len()];
    let mut colours = Vec::new();
    for name in names {
        let first = first_choice(name);
        let free = (0..PICTURE_COLOURS.len())
            .map(|step| (first + step) % PICTURE_COLOURS.len())
            .find(|&at| !taken[at]);
        if let Some(at) = free {
            taken[at] = true;
        }
        if taken.iter().all(|&used| used) {
            taken = [false; PICTURE_COLOURS.len()];
        }
        colours.push(PICTURE_COLOURS[free.unwrap_or(first)]);
    }
    colours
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

    /// REQ-EDITOR-201: a name keeps its colour, and the projects of a list do not share one
    /// while there are colours left.
    #[test]
    fn req_editor_201_the_pictures_of_a_list_have_colours_of_their_own() {
        assert_eq!(picture_colours(["Demo"]), picture_colours(["Demo"]));
        let names: Vec<String> = (0..PICTURE_COLOURS.len())
            .map(|n| format!("P{n}"))
            .collect();
        let colours = picture_colours(names.iter().map(String::as_str));
        for (at, colour) in colours.iter().enumerate() {
            assert!(!colours[..at].contains(colour), "{at}");
        }
        let same = picture_colours(["Same", "Same"]);
        assert_ne!(same[0], same[1], "even one name twice");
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
