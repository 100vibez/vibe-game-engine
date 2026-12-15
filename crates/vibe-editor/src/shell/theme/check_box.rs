//! The check box of the theme (`docs/editor/design.md`, "Inspector"; REQ-EDITOR-211): a box
//! of 14 points, inset like a field when off, filled with [`ACCENT_FILL`] and a tick when on,
//! and a bar when the selected entities differ. With a text, the text is part of it: a click
//! on the text turns it over too.

use egui::{Response, Sense, Ui};

use super::drop_down::paint_text;
use super::tokens::{
    ACCENT, ACCENT_FILL, BG_INPUT, FIELD_HEIGHT, FOCUS_RING_WIDTH, LINE_STRONG, SPACE_4, SPACE_6,
    TEXT_DISABLED, TEXT_PRIMARY, TEXT_SECONDARY,
};

/// The side of the box.
const BOX_SIDE: f32 = 14.0;
/// The corner radius of the box.
const BOX_RADIUS: u8 = 3;
/// The width of the tick and of the bar.
const MARK_WIDTH: f32 = 1.75;

/// A check box for `checked` with no text beside it, named `name` for assistive technology.
/// `mixed` shows a bar in place of a tick: the selected entities differ. A click turns it
/// over, also when mixed.
pub fn check_box(ui: &mut Ui, checked: &mut bool, name: &str, mixed: bool) -> Response {
    let size = egui::vec2(BOX_SIDE + SPACE_4, FIELD_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = toggle(ui, response, checked, name, mixed);
    let side = box_rect(rect);
    paint(ui, side, &response, *checked || mixed, mixed);
    response
}

/// A check box for `checked` with `text` at its right, as in a menu or a list of options.
pub fn check_box_text(ui: &mut Ui, checked: &mut bool, text: &str) -> Response {
    let font = egui::FontId::proportional(super::BODY_SIZE);
    let text_width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, TEXT_PRIMARY)
        .size()
        .x;
    let width = BOX_SIDE + SPACE_6 + text_width + SPACE_4;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, FIELD_HEIGHT), Sense::click());
    let response = toggle(ui, response, checked, text, false);
    let side = box_rect(rect);
    paint(ui, side, &response, *checked, false);
    let colour = if ui.is_enabled() {
        TEXT_PRIMARY
    } else {
        TEXT_DISABLED
    };
    let text_rect = rect.with_min_x(side.right() + SPACE_6);
    paint_text(ui, text_rect, text, colour);
    response
}

/// Turns `checked` over when `response` was clicked, and describes the box.
fn toggle(
    ui: &Ui,
    mut response: Response,
    checked: &mut bool,
    name: &str,
    mixed: bool,
) -> Response {
    if response.clicked() {
        *checked = if mixed { true } else { !*checked };
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    let shown = *checked;
    // A mixed box is neither on nor off.
    response.widget_info(|| {
        if mixed {
            egui::WidgetInfo::labeled(egui::Role::CheckBox, enabled, name)
        } else {
            egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, shown, name)
        }
    });
    response
}

/// The box in a widget of `rect`: at its left, centred in its height.
fn box_rect(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_center_size(
        egui::pos2(rect.left() + BOX_SIDE / 2.0, rect.center().y),
        egui::Vec2::splat(BOX_SIDE),
    )
}

/// The box, and its tick or its bar.
fn paint(ui: &Ui, side: egui::Rect, response: &Response, on: bool, mixed: bool) {
    let painter = ui.painter();
    let hot = ui.is_enabled() && (response.hovered() || response.has_focus());
    if on {
        let fill = if hot { ACCENT } else { ACCENT_FILL };
        let fill = if ui.is_enabled() { fill } else { TEXT_DISABLED };
        painter.rect_filled(side, BOX_RADIUS, fill);
    } else {
        let line = if hot { TEXT_SECONDARY } else { LINE_STRONG };
        painter.rect(
            side,
            BOX_RADIUS,
            BG_INPUT,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        let ring = egui::Stroke::new(FOCUS_RING_WIDTH, ACCENT);
        painter.rect_stroke(
            side.expand(2.0),
            BOX_RADIUS + 2,
            ring,
            egui::StrokeKind::Inside,
        );
    }
    let at = |x: f32, y: f32| side.min + egui::vec2(x, y) * BOX_SIDE;
    if mixed {
        let mark = egui::Stroke::new(MARK_WIDTH, TEXT_PRIMARY);
        painter.line_segment([at(0.28, 0.5), at(0.72, 0.5)], mark);
    } else if on {
        paint_tick(painter, side, TEXT_PRIMARY);
    }
}

/// A tick in the square `side`, in `colour`.
pub(super) fn paint_tick(painter: &egui::Painter, side: egui::Rect, colour: egui::Color32) {
    let at = |x: f32, y: f32| side.min + egui::vec2(x, y) * side.width();
    let tick = vec![at(0.24, 0.52), at(0.42, 0.7), at(0.76, 0.32)];
    painter.add(egui::Shape::line(
        tick,
        egui::Stroke::new(MARK_WIDTH, colour),
    ));
}
