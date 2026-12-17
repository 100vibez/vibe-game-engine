//! The drop-down of the theme (`docs/editor/design.md`, "Inspector": "Choices are drop-downs
//! with a caret icon"; REQ-EDITOR-210): a box of the height of a field over the width it is
//! given, its value at the left, cut with an ellipsis when it does not fit, and the caret
//! icon at the right. A click opens the list under it, at least as wide as the box; the
//! current item has a tick.
//!
//! The editor draws it from the tokens rather than through egui's own combo box, whose
//! filled triangle and width that follows its text are not those of the design (ADR-0136).

use egui::{Align2, Response, Sense, Ui, WidgetInfo};

use super::style::BODY_SIZE;
use super::tokens::{
    ACCENT, BG_ACTIVE, BG_HOVER, BG_RAISED, FIELD_HEIGHT, FOCUS_RING_WIDTH, LINE_STRONG,
    RADIUS_FIELD, ROW_HEIGHT, SPACE_2, SPACE_6, SPACE_8, TEXT_DISABLED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use super::{icon_font, paint_tick};
use crate::shell::icons;

/// The size of the caret.
const CARET_SIZE: f32 = 12.0;
/// The room at the left of an item of the list for the tick of the current one.
const TICK_ROOM: f32 = 22.0;
/// The side of the tick of the current item.
const TICK_SIDE: f32 = 12.0;
/// The most items that the list shows before it scrolls.
const MOST_ROWS: f32 = 12.0;

/// A drop-down named `name` for assistive technology, which shows `shown`. It takes `width`
/// points, or the rest of the row. `items` draws the list while it is open; it returns what
/// was chosen there, which this returns with the response of the box.
pub fn drop_down<R>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    width: Option<f32>,
    items: impl FnOnce(&mut Ui) -> Option<R>,
) -> (Option<R>, Response) {
    drop_down_with_room(ui, (name, shown), width, 0.0, items)
}

/// A [`drop_down`] that keeps `room` points at the left of its value, where its caller
/// paints an icon, such as the kind of an asset.
pub fn drop_down_with_room<R>(
    ui: &mut Ui,
    (name, shown): (&str, &str),
    width: Option<f32>,
    room: f32,
    items: impl FnOnce(&mut Ui) -> Option<R>,
) -> (Option<R>, Response) {
    let width = width
        .unwrap_or_else(|| ui.available_width())
        .max(FIELD_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, FIELD_HEIGHT), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(egui::Role::ComboBox, enabled, name);
        info.current_text_value = Some(shown.to_owned());
        info
    });
    let popup_id = egui::Popup::default_response_id(&response);
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let mut cut = false;
    if ui.is_rect_visible(rect) {
        paint_box(ui, rect, &response, open);
        cut = paint_value(ui, rect.with_min_x(rect.left() + room), shown);
    }
    let chosen = egui::Popup::menu(&response)
        .width(width)
        .gap(SPACE_2)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .max_height(ROW_HEIGHT * MOST_ROWS)
                .show(ui, items)
                .inner
        })
        .and_then(|shown| shown.inner);
    // A value cut short is whole in the tooltip, unless the caller gives one of its own.
    let response = if cut && room == 0.0 {
        response.on_hover_text(shown)
    } else {
        response
    };
    (chosen, response)
}

/// One item of an open drop-down list, with a tick when it is the current one. Clicking it
/// closes the list.
pub fn drop_down_item(ui: &mut Ui, text: &str, current: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), Sense::click());
    response
        .widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), current, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() || response.has_focus() {
            painter.rect_filled(rect, RADIUS_FIELD, BG_HOVER);
        }
        if current {
            let side = egui::Rect::from_center_size(
                egui::pos2(rect.left() + TICK_ROOM / 2.0, rect.center().y),
                egui::Vec2::splat(TICK_SIDE),
            );
            paint_tick(painter, side, ACCENT);
        }
        let text_rect = rect.with_min_x(rect.left() + TICK_ROOM);
        paint_text(ui, text_rect, text, TEXT_PRIMARY);
    }
    if response.clicked() {
        ui.close();
    }
    response
}

/// A drop-down for `value` among `options`, each with its text. Returns the response of the
/// box, marked changed when another option was chosen.
pub fn choose<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    options: &[(T, &str)],
    width: Option<f32>,
) -> Response {
    let current = options.iter().find(|(option, _)| option == value);
    let shown = current.map_or("", |(_, text)| *text);
    let (chosen, mut response) = drop_down(ui, name, shown, width, |ui| {
        let mut chosen = None;
        for (option, text) in options {
            if drop_down_item(ui, text, option == value).clicked() {
                chosen = Some(*option);
            }
        }
        chosen
    });
    if let Some(option) = chosen.filter(|option| option != value) {
        *value = option;
        response.mark_changed();
    }
    response
}

/// The box: raised like a button, lighter under the pointer, pressed while its list is open,
/// with the focus ring when the keyboard moved the focus to it.
fn paint_box(ui: &Ui, rect: egui::Rect, response: &Response, open: bool) {
    let fill = if open {
        BG_ACTIVE
    } else if response.hovered() {
        BG_HOVER
    } else {
        BG_RAISED
    };
    let line = if response.has_focus() {
        egui::Stroke::new(FOCUS_RING_WIDTH, ACCENT)
    } else {
        egui::Stroke::new(1.0, LINE_STRONG)
    };
    let painter = ui.painter();
    painter.rect(rect, RADIUS_FIELD, fill, line, egui::StrokeKind::Inside);
    let colour = if ui.is_enabled() {
        TEXT_SECONDARY
    } else {
        TEXT_DISABLED
    };
    painter.text(
        egui::pos2(rect.right() - SPACE_6, rect.center().y),
        Align2::RIGHT_CENTER,
        icons::COLLAPSE,
        icon_font(CARET_SIZE, false),
        colour,
    );
}

/// The value in the box, between its left edge and the caret. Returns whether it was cut.
fn paint_value(ui: &Ui, rect: egui::Rect, shown: &str) -> bool {
    let right = rect.right() - SPACE_6 - CARET_SIZE - SPACE_6;
    let text_rect = egui::Rect::from_x_y_ranges(rect.left() + SPACE_8..=right, rect.y_range());
    let colour = if ui.is_enabled() {
        TEXT_PRIMARY
    } else {
        TEXT_DISABLED
    };
    paint_text(ui, text_rect, shown, colour)
}

/// `text` in body type at the left of `rect`, centred in its height, cut with an ellipsis
/// when it does not fit. Returns whether it was cut.
pub(super) fn paint_text(ui: &Ui, rect: egui::Rect, text: &str, colour: egui::Color32) -> bool {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(BODY_SIZE),
        colour,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(rect.left(), top), galley, colour);
    cut
}
