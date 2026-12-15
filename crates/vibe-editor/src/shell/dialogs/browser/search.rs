//! The search of the recent projects: an inset field with the search icon inside, a
//! placeholder, and a button that clears it while it holds text.

use egui::{pos2, vec2, Align2, Id, Rect, Role, Sense, Stroke, Ui, WidgetInfo};

use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The placeholder of the field, which is also its accessible name.
pub(super) const PLACEHOLDER: &str = "Search projects";
/// The width of the button that clears the field, in points.
const CLEAR_WIDTH: f32 = 24.0;

/// The id of the field's text.
fn id() -> Id {
    Id::unique("project_browser_search")
}

/// Whether the field has the keyboard's focus.
pub(super) fn has_focus(ui: &Ui) -> bool {
    ui.memory(|memory| memory.has_focus(id()))
}

/// Gives the field the keyboard's focus.
pub(super) fn request_focus(ui: &Ui) {
    ui.memory_mut(|memory| memory.request_focus(id()));
}

/// Draws the field `width` points wide over `text`.
pub(super) fn show(ui: &mut Ui, text: &mut String, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, tokens::ROW_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_INPUT);
    let icon_space = tokens::ICON_SIZE + tokens::SPACE_8 + tokens::SPACE_6;
    let clear_space = if text.is_empty() { 0.0 } else { CLEAR_WIDTH };
    let edit_rect = Rect::from_min_max(
        pos2(rect.left() + icon_space, rect.top()),
        pos2(rect.right() - clear_space - tokens::SPACE_4, rect.bottom()),
    );
    let edit = egui::TextEdit::singleline(text)
        .id(id())
        .hint_text(PLACEHOLDER)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER)
        .desired_width(edit_rect.width());
    let response = ui.put(edit_rect, edit).accessible_name(PLACEHOLDER);
    let outline = if response.has_focus() {
        Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT)
    } else {
        Stroke::new(1.0, tokens::LINE_STRONG)
    };
    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        tokens::RADIUS_FIELD,
        outline,
        egui::StrokeKind::Inside,
    );
    painter.text(
        pos2(
            rect.left() + tokens::SPACE_8 + tokens::ICON_SIZE / 2.0,
            rect.center().y,
        ),
        Align2::CENTER_CENTER,
        icons::SEARCH,
        theme::icon_font(tokens::ICON_SIZE, false),
        tokens::TEXT_SECONDARY,
    );
    if !text.is_empty() && clear_button(ui, rect).clicked() {
        text.clear();
    }
}

/// The button at the right of the field that clears it.
fn clear_button(ui: &Ui, field: Rect) -> egui::Response {
    let rect = Rect::from_min_max(pos2(field.right() - CLEAR_WIDTH, field.top()), field.max);
    let response = ui.interact(rect, id().with("clear"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear the search"));
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::CLOSE,
        theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        colour,
    );
    response.on_hover_text("Clear the search")
}
