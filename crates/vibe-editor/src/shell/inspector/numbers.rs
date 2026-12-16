//! How the Inspector shows a number (REQ-EDITOR-216): a real number with two decimals and a
//! whole number with none, at the left of its field with room at both of its ends; fewer
//! decimals only when the number does not fit, and all of them while the field is typed
//! into.

use egui::text::{CCursor, CCursorRange};

use super::drag;
use super::fields::{NumberSpec, MIXED};
use crate::shell::theme::tokens;

/// The decimals of a real number in every field of the Inspector.
pub(super) const REAL_DECIMALS: usize = 2;
/// The most decimals that a field shows while it is typed into, or for a value that would
/// otherwise show as zero; the value keeps them all.
const TYPED_DECIMALS: usize = 6;
/// The room between the text of a field of a vector and each of its ends, in points: as the
/// gap between the fields of a vector, so that "-16.25" fits a field of a vector in a pane
/// of the default width. A field of one number has the padding of text fields.
pub(super) const VECTOR_PADDING: f32 = tokens::SPACE_2 + 1.0;

/// The decimals that `value` needs at least so that it does not show as zero when it is
/// not: `most`, or more for a small value such as 0.001.
fn needed(value: f64, most: usize) -> usize {
    let smallest = 0.5 * 10f64.powi(-(most as i32));
    if value == 0.0 || !value.is_finite() || value.abs() >= smallest {
        return most;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = (-value.abs().log10()).ceil() as usize;
    first.clamp(most, TYPED_DECIMALS)
}

/// The decimals of each of `values` in fields where `fits` says what fits: as many as the
/// value that needs the most (at least `most`), fewer when one of them does not fit, but
/// never fewer than one for a real number.
pub(super) fn decimals(values: &[f64], most: usize, fits: impl Fn(&str) -> bool) -> usize {
    let most = values
        .iter()
        .map(|&v| needed(v, most))
        .max()
        .unwrap_or(most);
    let least = most.min(1);
    let fit = |decimals: usize| values.iter().all(|v| fits(&format!("{v:.decimals$}")));
    (least..=most).rev().find(|&d| fit(d)).unwrap_or(least)
}

/// Whether a text fits in a number field of `width` points of `ui`, between paddings of
/// `padding` points ([`super::fields::input_look`]).
fn fits_in(ui: &egui::Ui, width: f32, padding: f32) -> impl Fn(&str) -> bool + '_ {
    let font = ui.style().override_font_id.clone().unwrap_or_else(|| {
        let style = ui.style().drag_value_text_style.clone();
        style.resolve(ui.style())
    });
    let room = width - 2.0 * padding;
    move |text: &str| {
        let galley =
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), tokens::TEXT_PRIMARY);
        galley.size().x <= room
    }
}

/// The decimals of a row of `values` in number fields of `width` points: one count for the
/// whole row.
pub(super) fn row_decimals(ui: &egui::Ui, values: &[f64], most: usize, width: f32) -> usize {
    decimals(values, most, fits_in(ui, width, VECTOR_PADDING))
}

/// `value` with all of its decimals, up to [`TYPED_DECIMALS`]: the text of a field that is
/// typed into.
pub(super) fn all_decimals(value: f64) -> String {
    let text = format!("{value:.TYPED_DECIMALS$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// The number field of `value` as `spec` says, `width` points wide: its number with the
/// decimals that fit, all of them while it is typed into, or [`MIXED`]. A drag changes it at
/// the rate of `spec` (REQ-EDITOR-272).
pub(super) fn drag_value<'a, N: egui::emath::Numeric>(
    ui: &egui::Ui,
    value: &'a mut N,
    spec: &NumberSpec,
    width: f32,
) -> egui::DragValue<'a> {
    // The id that the field takes next, to know whether it is typed into or dragged.
    let id = ui.next_auto_id();
    let typed_into = ui.memory(|memory| memory.has_focus(id));
    let dragged = ui.ctx().is_being_dragged(id);
    let size = spec.size.unwrap_or_else(|| value.to_f64());
    // egui makes a drag with Shift ten times slower itself (REQ-EDITOR-272).
    let fast = ui.input(|input| drag::is_fast(input.modifiers));
    let speed =
        drag::per_point(ui, id, spec.rate, size, dragged) * if fast { drag::MODIFIER } else { 1.0 };
    let most = spec
        .decimals
        .unwrap_or(if N::INTEGRAL { 0 } else { REAL_DECIMALS });
    let padding = ui.spacing().button_padding.x;
    let shown = decimals(&[value.to_f64()], most, fits_in(ui, width, padding));
    let field = egui::DragValue::new(value)
        .speed(speed)
        .range(spec.range.clone())
        .clamp_existing_to_range(false)
        .update_while_editing(false);
    if spec.mixed {
        field.custom_formatter(|_, _| MIXED.to_owned())
    } else if typed_into {
        field.custom_formatter(|value, _| all_decimals(value))
    } else {
        field.custom_formatter(move |value, _| format!("{value:.shown$}"))
    }
}

/// After a click on a number field: selects the whole text that the field shows from the
/// next frame on, with all the decimals of `value`. egui selected the text it showed, which
/// may have fewer.
pub(super) fn select_all_decimals(ui: &egui::Ui, response: &egui::Response, value: f64) {
    let chars = all_decimals(value).chars().count();
    let mut state = egui::TextEdit::load_state(ui.ctx(), response.id).unwrap_or_default();
    let all = CCursorRange::two(CCursor::new(0), CCursor::new(chars));
    state.cursor.set_char_range(Some(all));
    egui::TextEdit::store_state(ui.ctx(), response.id, state);
}

#[cfg(test)]
mod tests {
    use super::{all_decimals, decimals, REAL_DECIMALS};

    #[test]
    fn req_editor_216_decimals_of_a_number() {
        let wide = |_: &str| true;
        assert_eq!(decimals(&[-16.25], REAL_DECIMALS, wide), 2);
        assert_eq!(decimals(&[0.0, 1.0, 1.0], REAL_DECIMALS, wide), 2);
        assert_eq!(decimals(&[3.0], 0, wide), 0);
        // A small value shows its first digit that is not zero.
        assert_eq!(decimals(&[0.001], REAL_DECIMALS, wide), 3);
        assert_eq!(decimals(&[0.004], REAL_DECIMALS, wide), 3);
        assert_eq!(decimals(&[0.006], REAL_DECIMALS, wide), 2);
        // Five characters fit: the row gives up one decimal for all, never the last one.
        let narrow = |text: &str| text.len() <= 5;
        assert_eq!(decimals(&[0.0, 1.5, -16.25], REAL_DECIMALS, narrow), 1);
        assert_eq!(decimals(&[-1234.5], REAL_DECIMALS, narrow), 1);
        assert_eq!(decimals(&[1234.0], 0, narrow), 0);
    }

    #[test]
    fn req_editor_216_a_typed_field_shows_all_decimals() {
        assert_eq!(all_decimals(1.234_56), "1.23456");
        assert_eq!(all_decimals(f64::from(0.1_f32)), "0.1");
        assert_eq!(all_decimals(2.0), "2");
        assert_eq!(all_decimals(-0.000_000_1), "0");
    }
}
