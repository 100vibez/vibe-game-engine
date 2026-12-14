//! The search field of the Assets pane: an inset field with the search icon inside, a
//! placeholder, and a button that clears it while it holds text.

use egui::{Rect, Sense, Stroke, Ui};

use super::widgets::{icon_button, paint_icon, ICON_BUTTON_WIDTH};
use crate::shell::icons;
use crate::shell::theme::tokens;

/// The placeholder of the field.
pub(super) const PLACEHOLDER: &str = "Search assets";

/// Draws the field `width` points wide over `text`. Returns whether the text changed.
pub(super) fn show(ui: &mut Ui, text: &mut String, width: f32) -> bool {
    let size = egui::vec2(width, tokens::ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_INPUT);
    let icon_space = tokens::ICON_SIZE + tokens::SPACE_8 + tokens::SPACE_6;
    let clear_space = if text.is_empty() {
        0.0
    } else {
        ICON_BUTTON_WIDTH
    };
    let edit_rect = Rect::from_min_max(
        egui::pos2(rect.left() + icon_space, rect.top()),
        egui::pos2(rect.right() - clear_space - tokens::SPACE_4, rect.bottom()),
    );
    let edit = egui::TextEdit::singleline(text)
        .hint_text(PLACEHOLDER)
        .frame(egui::Frame::NONE)
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(edit_rect.width());
    let response = ui.put(edit_rect, edit);
    paint_frame(ui, rect, response.has_focus());
    let mut changed = response.changed();
    if !text.is_empty() {
        let clear = Rect::from_min_size(
            egui::pos2(rect.right() - ICON_BUTTON_WIDTH, rect.top()),
            egui::vec2(ICON_BUTTON_WIDTH, tokens::ROW_HEIGHT),
        );
        let clicked = ui
            .put(clear, |ui: &mut Ui| icon_button(ui, icons::CLOSE, "Clear"))
            .clicked();
        if clicked {
            text.clear();
            changed = true;
        }
    }
    changed
}

/// The outline of the field, the accent's ring while it has the focus, and the search icon.
fn paint_frame(ui: &Ui, rect: Rect, focused: bool) {
    let outline = if focused {
        Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT)
    } else {
        Stroke::new(1.0, tokens::LINE_STRONG)
    };
    let kind = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(rect, tokens::RADIUS_FIELD, outline, kind);
    let icon_centre = egui::pos2(
        rect.left() + tokens::SPACE_8 + tokens::ICON_SIZE / 2.0,
        rect.center().y,
    );
    paint_icon(
        ui,
        icon_centre,
        icons::SEARCH,
        tokens::TEXT_SECONDARY,
        false,
    );
}
