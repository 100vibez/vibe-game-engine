//! The theme's single-line text field (REQ-EDITOR-254, ADR-0109): egui's text field, styled by
//! the theme, that shows a text too long for it cut with an ellipsis while it does not have
//! the focus, at the end or, for a path, in the middle.

use std::cell::Cell;

use egui::text::{CCursor, CCursorRange, LayoutJob, TextWrapping};
use egui::{Color32, FontId, Painter, TextBuffer, Ui};

/// The ellipsis that stands for the characters left out.
const ELLIPSIS: char = '\u{2026}';

/// The share of the characters kept at the end of a path that is cut: the end names the
/// folder or the file, which tells two paths apart better than the start.
const END_SHARE: f32 = 0.6;

/// Where a text that does not fit its field is cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cut {
    /// At its end: a name.
    #[default]
    End,
    /// In its middle, keeping its start and its end: a path.
    Middle,
}

/// A single-line text field of the theme. Build it with [`TextField::new`], then draw it
/// with [`TextField::show`].
pub struct TextField<'t> {
    text: &'t mut String,
    id: Option<egui::Id>,
    hint: Option<&'t str>,
    width: f32,
    cut: Cut,
}

impl<'t> TextField<'t> {
    /// A field that edits `text`, as wide as the room left, cut at the end.
    pub fn new(text: &'t mut String) -> Self {
        Self {
            text,
            id: None,
            hint: None,
            width: f32::INFINITY,
            cut: Cut::End,
        }
    }

    /// The id of the field, to give it the focus.
    #[must_use]
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The text shown while the field is empty.
    #[must_use]
    pub fn hint(mut self, hint: &'t str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// The width of the field, in points.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Where a text that does not fit is cut.
    #[must_use]
    pub fn cut(mut self, cut: Cut) -> Self {
        self.cut = cut;
        self
    }

    /// Draws the field. Its response is that of egui's text field.
    pub fn show(self, ui: &mut Ui) -> egui::Response {
        let id = self.id.unwrap_or_else(|| {
            let id = ui.next_auto_id();
            ui.skip_ahead_auto_ids(1);
            id
        });
        let focused = ui.memory(|memory| memory.has_focus(id));
        let was_cut = Cell::new(false);
        let cut = self.cut;
        let mut layouter = |ui: &Ui, text: &dyn TextBuffer, width: f32| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let colour = ui.visuals().widgets.inactive.text_color();
            let text = text.as_str();
            let job = if focused {
                LayoutJob::simple_singleline(text.to_owned(), font, colour)
            } else {
                let (job, cut_off) = fitted(ui.painter(), text, font, colour, width, cut);
                was_cut.set(cut_off);
                job
            };
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let mut edit = egui::TextEdit::singleline(self.text)
            .id(id)
            .desired_width(self.width)
            .layouter(&mut layouter);
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        let response = ui.add(edit);
        if response.gained_focus() && was_cut.get() {
            cursor_to_end(ui, id, self.text.chars().count());
        }
        response
    }
}

/// The layout of `text` cut to fit `width` as `cut` says, and whether anything was left out.
fn fitted(
    painter: &Painter,
    text: &str,
    font: FontId,
    colour: Color32,
    width: f32,
    cut: Cut,
) -> (LayoutJob, bool) {
    match cut {
        Cut::Middle => {
            let shown = middle_ellipsis(painter, text, &font, width);
            let cut_off = shown != text;
            (LayoutJob::simple_singleline(shown, font, colour), cut_off)
        }
        Cut::End => {
            let whole = painter.layout_no_wrap(text.to_owned(), font.clone(), colour);
            let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
            job.wrap = TextWrapping {
                max_width: width,
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some(ELLIPSIS),
            };
            (job, whole.size().x > width)
        }
    }
}

/// Puts the cursor of the text field `id` after its last of `chars` characters: a click on a
/// cut text cannot tell where in the whole text it was.
fn cursor_to_end(ui: &Ui, id: egui::Id, chars: usize) {
    let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) else {
        return;
    };
    let end = CCursorRange::one(CCursor::new(chars));
    state.cursor.set_char_range(Some(end));
    egui::TextEdit::store_state(ui.ctx(), id, state);
}

/// `text` as it fits in `width` points in `font`: whole when it fits, and otherwise its
/// start and its end around an ellipsis.
#[must_use]
pub fn middle_ellipsis(painter: &Painter, text: &str, font: &FontId, width: f32) -> String {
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
        if fits(&middle_cut(&chars, kept)) {
            fitting = kept;
        } else {
            too_many = kept;
        }
    }
    middle_cut(&chars, fitting)
}

/// `chars` with only `kept` of them, from the start and the end, around an ellipsis.
fn middle_cut(chars: &[char], kept: usize) -> String {
    let end = ((kept as f32) * END_SHARE).round() as usize;
    let start = kept - end;
    let mut shown: String = chars[..start].iter().collect();
    shown.push(ELLIPSIS);
    shown.extend(&chars[chars.len() - end..]);
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_keeps_more_of_the_end() {
        let chars: Vec<char> = "abcdefghij".chars().collect();
        assert_eq!(middle_cut(&chars, 5), "ab\u{2026}hij");
        assert_eq!(middle_cut(&chars, 0), "\u{2026}");
    }

    #[test]
    fn req_editor_254_a_path_is_cut_in_its_middle() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            let font = FontId::proportional(12.5);
            let path = "/Users/someone/Developer/Projects/games/a-long-repository/demo/My Project";
            assert_eq!(middle_ellipsis(painter, "/short", &font, 400.0), "/short");
            let shown = middle_ellipsis(painter, path, &font, 160.0);
            assert!(shown.contains(ELLIPSIS), "{shown}");
            assert!(shown.starts_with("/Us"), "{shown}");
            assert!(shown.ends_with("Project"), "{shown}");
            let galley = painter.layout_no_wrap(shown, font.clone(), Color32::WHITE);
            assert!(galley.size().x <= 160.0, "{}", galley.size().x);
        });
        // Nothing draws this test's frame.
        output.textures_delta.clear();
    }
}
