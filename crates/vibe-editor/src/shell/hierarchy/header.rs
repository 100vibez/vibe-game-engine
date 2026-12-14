//! The header of the pane: the search field (REQ-EDITOR-112) and the Add button, which opens
//! the Create menu (REQ-EDITOR-116).

use egui::{Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};

use super::super::icons;
use super::super::theme::{self, tokens};
use super::{menu, Action, HierarchyState};

/// The width of the Add button, in points.
const ADD_WIDTH: f32 = 26.0;
/// The room at the left of the search text, for the icon, in points.
const SEARCH_ICON_ROOM: i8 = 26;
/// The room at the right of the search text, for the button that clears it, in points.
const CLEAR_ROOM: i8 = 22;

/// The id of the search field, so that Ctrl + F can give it the focus.
pub(super) fn search_id() -> Id {
    Id::unique("hierarchy_search")
}

/// The height of the header, in points.
pub(super) const HEIGHT: f32 = tokens::FIELD_HEIGHT + 2.0 * tokens::PANE_MARGIN_Y;

/// Draws the header at the top of `ui` and takes its place.
pub(super) fn show(ui: &mut egui::Ui, state: &mut HierarchyState, actions: &mut Vec<Action>) {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), HEIGHT));
    let inner = rect.shrink2(egui::vec2(tokens::PANE_MARGIN_X, tokens::PANE_MARGIN_Y));
    let add = Rect::from_min_size(
        egui::pos2(inner.right() - ADD_WIDTH, inner.top()),
        egui::vec2(ADD_WIDTH, tokens::FIELD_HEIGHT),
    );
    let field = inner.with_max_x(add.left() - tokens::SPACE_6);
    search_field(ui, field, state);
    add_button(ui, add, actions);
    let line = Stroke::new(1.0, tokens::LINE_SUBTLE);
    let bottom = rect.bottom() - 0.5;
    ui.painter().hline(rect.x_range(), bottom, line);
}

/// The search field: an icon at its left, a hint while it is empty, and a button that
/// clears it while it is not. Escape clears it too.
fn search_field(ui: &mut egui::Ui, rect: Rect, state: &mut HierarchyState) {
    let margin = egui::Margin {
        left: SEARCH_ICON_ROOM,
        right: CLEAR_ROOM,
        top: 3,
        bottom: 3,
    };
    let edit = egui::TextEdit::singleline(&mut state.search)
        .id(search_id())
        .hint_text("Search entities")
        .margin(margin)
        .align(Align2::LEFT_CENTER)
        .min_size(rect.size())
        .desired_width(rect.width());
    let response = ui.put(rect, edit).accessible_name("Search entities");
    if std::mem::take(&mut state.focus_search) {
        response.request_focus();
    }
    if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.search.clear();
    }
    let icon_at = egui::pos2(rect.left() + tokens::SPACE_8, rect.center().y);
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    let painter = ui.painter();
    painter.text(
        icon_at,
        Align2::LEFT_CENTER,
        icons::SEARCH,
        font,
        tokens::TEXT_SECONDARY,
    );
    if !state.search.is_empty() {
        clear_button(ui, rect, state);
    }
}

fn clear_button(ui: &mut egui::Ui, field: Rect, state: &mut HierarchyState) {
    let size = egui::vec2(f32::from(CLEAR_ROOM), field.height());
    let rect = Rect::from_min_size(egui::pos2(field.right() - size.x, field.top()), size);
    let response = ui.interact(rect, Id::unique("hierarchy_search_clear"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Clear the search"));
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::CLOSE,
        font,
        colour,
    );
    if response.on_hover_text("Clear the search").clicked() {
        state.search.clear();
    }
}

/// The Add button: a click opens the Create menu under it.
fn add_button(ui: &mut egui::Ui, rect: Rect, actions: &mut Vec<Action>) {
    let response = ui.interact(rect, Id::unique("hierarchy_add"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add entity"));
    let popup = egui::Popup::menu(&response)
        .id(Id::unique("hierarchy_add_menu"))
        .align(egui::RectAlign::BOTTOM_END);
    let open = popup.is_open();
    let fill = if open || response.is_pointer_button_down_on() {
        tokens::BG_ACTIVE
    } else if response.hovered() {
        tokens::BG_HOVER
    } else {
        tokens::BG_RAISED
    };
    let radius = CornerRadius::same(tokens::RADIUS_FIELD);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    let outline = Stroke::new(1.0, tokens::LINE_STRONG);
    painter.rect_stroke(rect, radius, outline, StrokeKind::Inside);
    let font = theme::icon_font(tokens::ICON_SIZE, false);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::ADD,
        font,
        tokens::TEXT_PRIMARY,
    );
    popup.show(|ui| menu::create_items(ui, actions));
    response.on_hover_text("Add an entity");
}
