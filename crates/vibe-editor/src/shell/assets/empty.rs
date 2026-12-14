//! The empty states of the Assets pane (`docs/editor/design.md`, "Empty states"): an icon in
//! a circle, a title and a hint that says what to do next, centred in the space they fill.

use egui::{Align2, Galley, Rect, Role, Sense, Ui, WidgetInfo};
use std::sync::Arc;

use crate::shell::theme::{self, tokens};

/// The size of the icon of an empty state, in points.
const ICON_SIZE: f32 = 28.0;
/// The diameter of the circle behind the icon, in points.
const CIRCLE: f32 = 56.0;

/// What an empty state says.
pub(super) struct EmptyState<'a> {
    pub glyph: char,
    pub title: &'a str,
    pub hint: &'a str,
    /// Words that act, shown as a link under the hint.
    pub link: Option<&'a str>,
}

/// Paints `state` in the middle of `rect`. Returns whether its link was clicked.
pub(super) fn show(ui: &mut Ui, rect: Rect, state: &EmptyState<'_>) -> bool {
    let painter = ui.painter();
    let title_font = egui::TextStyle::Heading.resolve(ui.style());
    let hint_font = egui::TextStyle::Body.resolve(ui.style());
    let title = painter.layout_no_wrap(state.title.to_owned(), title_font, tokens::TEXT_PRIMARY);
    let hint = painter.layout(
        state.hint.to_owned(),
        hint_font,
        tokens::TEXT_SECONDARY,
        (rect.width() - 2.0 * tokens::SPACE_16).max(80.0),
    );
    let link_height = if state.link.is_some() {
        tokens::ROW_HEIGHT
    } else {
        0.0
    };
    let height =
        CIRCLE + tokens::SPACE_12 + title.size().y + tokens::SPACE_4 + hint.size().y + link_height;
    let mut y = rect.center().y - height / 2.0;
    let centre_x = rect.center().x;
    let circle = egui::pos2(centre_x, y + CIRCLE / 2.0);
    painter.circle_filled(circle, CIRCLE / 2.0, tokens::BG_RAISED);
    painter.text(
        circle,
        Align2::CENTER_CENTER,
        state.glyph,
        theme::icon_font(ICON_SIZE, false),
        tokens::TEXT_SECONDARY,
    );
    y += CIRCLE + tokens::SPACE_12;
    y += text(ui, title, centre_x, y, state.title) + tokens::SPACE_4;
    y += text(ui, hint, centre_x, y, state.hint);
    let Some(link) = state.link else {
        return false;
    };
    let link_rect = Rect::from_center_size(
        egui::pos2(centre_x, y + tokens::ROW_HEIGHT / 2.0),
        egui::vec2(rect.width().min(240.0), tokens::ROW_HEIGHT),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(link_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    child.link(link).clicked()
}

/// Paints `galley` centred on `centre_x` from `top`, as a label that a screen reader reads as
/// `words`. Returns its height.
fn text(ui: &Ui, galley: Arc<Galley>, centre_x: f32, top: f32, words: &str) -> f32 {
    let size = galley.size();
    let rect = Rect::from_min_size(egui::pos2(centre_x - size.x / 2.0, top), size);
    let colour = galley
        .job
        .sections
        .first()
        .map_or(tokens::TEXT_PRIMARY, |section| section.format.color);
    ui.painter().galley(rect.min, galley, colour);
    let response = ui.interact(rect, ui.scope_id().with(("empty", words)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    size.y
}
