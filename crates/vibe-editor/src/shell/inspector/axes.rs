//! The field of a vector and the field of a colour (REQ-EDITOR-121): one row each, every
//! vector of every component alike.
//!
//! A vector has a number field per element, of equal widths, each with the letter of its
//! axis on a strip of the axis colour at its left; dragging the strip drags the number. A
//! colour is a swatch that opens a picker, and its parts in the same row.

use egui::{Color32, Sense};
use uuid::Uuid;

use super::drag::Rate;
use super::fields::{NumberSpec, MIXED};
use super::{numbers, Fields, NumberChange};
use crate::shell::theme::{self, tokens};

/// The width of the strip with the letter of an axis.
const STRIP_WIDTH: f32 = 12.0;
/// The width of a number field of a vector under which its number takes a smaller type.
const NARROW_NUMBER: f32 = 34.0;
/// The size of the letter of an axis.
const LETTER_SIZE: f32 = 11.0;
/// How strongly the strip shows the colour of its axis, over the field.
const STRIP_TINT: f32 = 0.28;
/// The width of the bar of the axis colour at the left of a strip.
const BAR_WIDTH: f32 = 2.0;
/// The narrowest swatch of a colour.
const SWATCH_WIDTH: f32 = 20.0;
/// The width of a row under which a colour is drawn narrow.
const NARROW_COLOUR: f32 = 170.0;
/// The widest swatch of a colour.
const SWATCH_WIDEST: f32 = 64.0;
/// The share of the row that the swatch of a colour takes, between its narrowest and its
/// widest.
const SWATCH_SHARE: f32 = 0.25;
/// The names of the parts of a colour.
const PARTS: [&str; 4] = ["R", "G", "B", "A"];

/// How the numbers of a row are marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Letters {
    /// X, Y, Z and W: a vector.
    Axes,
    /// 1, 2, 3 and on: a list of numbers.
    Numbers,
}

/// The mark of the element `index` and its colour: X, Y and Z in the axis colours, W and
/// numbers in the colour of labels.
fn mark(index: usize, letters: Letters) -> (String, Color32) {
    match (letters, index) {
        (Letters::Axes, 0) => ("X".to_owned(), tokens::AXIS_X),
        (Letters::Axes, 1) => ("Y".to_owned(), tokens::AXIS_Y),
        (Letters::Axes, 2) => ("Z".to_owned(), tokens::AXIS_Z),
        (Letters::Axes, 3) => ("W".to_owned(), tokens::TEXT_SECONDARY),
        _ => ((index + 1).to_string(), tokens::TEXT_SECONDARY),
    }
}

/// A number field for each of `values`, side by side in equal widths with the letter of its
/// axis at its left, named `name` and the letter. `mixed` says which the selected entities
/// differ in. Returns the place of the number that changed, and the change.
pub(super) fn vector(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    values: &mut [f64],
    spec: &NumberSpec,
    letters: Letters,
    mixed: &[bool],
) -> Option<(usize, NumberChange)> {
    let count = values.len().max(1) as f32;
    let gap = tokens::SPACE_2 + 1.0;
    let width = ((ui.available_width() - gap * (count - 1.0)) / count).floor();
    let mut change = None;
    ui.spacing_mut().item_spacing.x = 0.0;
    // In a narrow pane the numbers take a smaller type, so that they stay in their fields.
    if width - STRIP_WIDTH < NARROW_NUMBER {
        ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::SMALL_SIZE));
    }
    let spec = row_spec(ui, spec, values, mixed, width - STRIP_WIDTH);
    for (index, value) in values.iter_mut().enumerate() {
        if index > 0 {
            ui.add_space(gap);
        }
        let is_mixed = mixed.get(index).copied().unwrap_or(false);
        let spec = spec
            .clone()
            .mixed(is_mixed)
            .width(width - STRIP_WIDTH)
            .joined();
        let (letter, colour) = mark(index, letters);
        let strip = strip(ui, &letter, colour);
        let dragged = fields.drag_by(ui, &strip, value, &spec);
        let typed = fields.number_with(ui, value, &spec, &format!("{name} {letter}"));
        if let Some(found) = typed.or(dragged) {
            change = Some((index, found));
        }
    }
    change
}

/// `spec` with one count of decimals for the row of `values` in fields of `width` points, so
/// that the numbers of a row line up (REQ-EDITOR-216), and one size for their drags: the
/// largest of them (REQ-EDITOR-272).
fn row_spec(
    ui: &egui::Ui,
    spec: &NumberSpec,
    values: &[f64],
    mixed: &[bool],
    width: f32,
) -> NumberSpec {
    let shown: Vec<f64> = values
        .iter()
        .enumerate()
        .filter(|(index, _)| !mixed.get(*index).copied().unwrap_or(false))
        .map(|(_, value)| *value)
        .collect();
    let most = spec.decimals.unwrap_or(numbers::REAL_DECIMALS);
    let mut spec = spec.clone();
    spec.decimals = Some(numbers::row_decimals(ui, &shown, most, width));
    spec.size = Some(row_size(&shown));
    spec
}

/// The size of a row of `values` for a drag: the largest of them, zero for none.
pub(super) fn row_size(values: &[f64]) -> f64 {
    values
        .iter()
        .filter(|value| value.is_finite())
        .fold(0.0, |largest: f64, value| largest.max(value.abs()))
}

/// The strip with the letter of an axis, at the left of its number field.
fn strip(ui: &mut egui::Ui, letter: &str, colour: Color32) -> egui::Response {
    let size = egui::vec2(STRIP_WIDTH, tokens::FIELD_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::drag());
    let radius = egui::CornerRadius {
        nw: tokens::RADIUS_FIELD,
        sw: tokens::RADIUS_FIELD,
        ne: 0,
        se: 0,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, radius, tokens::BG_INPUT);
    painter.rect_filled(rect, radius, colour.gamma_multiply(STRIP_TINT));
    let bar = egui::Rect::from_min_size(rect.min, egui::vec2(BAR_WIDTH, rect.height()));
    painter.rect_filled(bar, radius, colour);
    painter.text(
        rect.center() + egui::vec2(BAR_WIDTH / 2.0, 0.0),
        egui::Align2::CENTER_CENTER,
        letter,
        egui::FontId::new(LETTER_SIZE, theme::semibold()),
        colour,
    );
    response
}

/// A colour of three or four parts from 0 to 1: a swatch that opens a picker, and a number
/// field for each part, named R, G, B and A after `name`, all in one row. Returns the new
/// parts and the drag they belong to; every change made in one opening of the picker is one
/// undo step.
pub(super) fn colour(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    mixed: &[bool],
) -> Option<(Vec<f64>, Option<Uuid>)> {
    let count = items.len() as f32;
    let width = ui.available_width();
    // In a narrow pane the parts take a smaller type and less room between them, so that
    // the colour stays in one row.
    let narrow = width < NARROW_COLOUR;
    let gap = if narrow {
        tokens::SPACE_2
    } else {
        tokens::SPACE_4
    };
    let swatch_width = if narrow {
        SWATCH_WIDTH
    } else {
        (width * SWATCH_SHARE).clamp(SWATCH_WIDTH, SWATCH_WIDEST)
    };
    let part_width = ((width - swatch_width - gap * count) / count).floor();
    ui.spacing_mut().item_spacing.x = gap;
    if narrow {
        ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::SMALL_SIZE));
    }
    let any_mixed = mixed.iter().any(|mixed| *mixed);
    let mut change = swatch(fields, ui, name, items, swatch_width, any_mixed);
    let parts = 0.0..=1.0;
    let spec = NumberSpec::new(Rate::across(&parts))
        .range(parts)
        .width(part_width);
    let spec = row_spec(ui, &spec, items, mixed, part_width);
    for (index, item) in items.iter().enumerate() {
        let mut part = *item;
        let is_mixed = mixed.get(index).copied().unwrap_or(false);
        let label = format!("{name} {}", PARTS.get(index).copied().unwrap_or("?"));
        let spec = spec.clone().mixed(is_mixed);
        if let Some(typed) = fields.number_with(ui, &mut part, &spec, &label) {
            let mut parts = items.to_vec();
            parts[index] = part;
            change = Some((parts, typed.drag));
        }
    }
    change
}

/// The button that shows a colour of three or four parts and opens a picker.
fn swatch(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    width: f32,
    mixed: bool,
) -> Option<(Vec<f64>, Option<Uuid>)> {
    #[allow(clippy::cast_possible_truncation)]
    let part = |index: usize| items.get(index).copied().unwrap_or(1.0) as f32;
    let mut rgba = egui::Rgba::from_rgba_unmultiplied(part(0), part(1), part(2), part(3));
    let alpha = if items.len() > 3 {
        egui::color_picker::Alpha::OnlyBlend
    } else {
        egui::color_picker::Alpha::Opaque
    };
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size = egui::vec2(width, tokens::FIELD_HEIGHT);
            egui::color_picker::color_edit_button_rgba(ui, &mut rgba, alpha)
        })
        .inner
        .accessible_name(format!("{name} picker"));
    if mixed {
        let painter = ui.painter();
        painter.rect_filled(response.rect.shrink(1.0), 3.0, tokens::BG_INPUT);
        painter.text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            MIXED,
            egui::FontId::proportional(theme::BODY_SIZE),
            tokens::TEXT_SECONDARY,
        );
    }
    if response.clicked() {
        fields.state.picker = Some(Uuid::new_v4());
    }
    if !response.changed() {
        return None;
    }
    let parts = rgba.to_rgba_unmultiplied();
    let colour = parts.iter().take(items.len()).map(|part| f64::from(*part));
    Some((colour.collect(), fields.state.picker))
}
