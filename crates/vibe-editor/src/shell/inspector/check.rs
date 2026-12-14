//! The check box of the theme (`docs/editor/design.md`, "Inspector"): a box of 14 points,
//! inset like a field when off, filled with [`tokens::ACCENT_FILL`] and a tick when on, and a
//! bar when the selected entities differ.

use egui::Sense;

use crate::shell::theme::tokens;

/// The side of the box.
const BOX_SIDE: f32 = 14.0;
/// The corner radius of the box.
const BOX_RADIUS: u8 = 3;
/// The width of the tick and of the bar.
const MARK_WIDTH: f32 = 1.75;

/// A check box for `checked`, named `name` for assistive technology. `mixed` shows a bar in
/// place of a tick: the selected entities differ. A click turns it over, also when mixed.
pub(super) fn check_box(
    ui: &mut egui::Ui,
    checked: &mut bool,
    name: &str,
    mixed: bool,
) -> egui::Response {
    let size = egui::vec2(BOX_SIDE + tokens::SPACE_4, tokens::FIELD_HEIGHT);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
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
    let side = egui::Rect::from_center_size(
        egui::pos2(rect.left() + BOX_SIDE / 2.0, rect.center().y),
        egui::Vec2::splat(BOX_SIDE),
    );
    paint(ui, side, &response, *checked || mixed, mixed);
    response
}

/// The box, and its tick or its bar.
fn paint(ui: &egui::Ui, side: egui::Rect, response: &egui::Response, on: bool, mixed: bool) {
    let painter = ui.painter();
    let hot = response.hovered() || response.has_focus();
    if on {
        let fill = if hot {
            tokens::ACCENT
        } else {
            tokens::ACCENT_FILL
        };
        painter.rect_filled(side, BOX_RADIUS, fill);
    } else {
        let line = if hot {
            tokens::TEXT_SECONDARY
        } else {
            tokens::LINE_STRONG
        };
        painter.rect(
            side,
            BOX_RADIUS,
            tokens::BG_INPUT,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        let ring = egui::Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(
            side.expand(2.0),
            BOX_RADIUS + 2,
            ring,
            egui::StrokeKind::Inside,
        );
    }
    let mark = egui::Stroke::new(MARK_WIDTH, tokens::TEXT_PRIMARY);
    let at = |x: f32, y: f32| side.min + egui::vec2(x, y) * BOX_SIDE;
    if mixed {
        painter.line_segment([at(0.28, 0.5), at(0.72, 0.5)], mark);
    } else if on {
        let tick = vec![at(0.24, 0.52), at(0.42, 0.7), at(0.76, 0.32)];
        painter.add(egui::Shape::line(tick, mark));
    }
}
