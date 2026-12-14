//! The empty states of the pane (REQ-EDITOR-117): no scene, an empty scene, and a search
//! that matches nothing. Each says what the pane is for and what to do next.

use egui::{Align2, Rect, Response, RichText, Sense};

use super::super::icons;
use super::super::theme::{self, tokens};

/// The radius of the circle behind the icon, in points.
const CIRCLE_RADIUS: f32 = 28.0;
/// The size of the icon, in points.
const ICON_SIZE: f32 = 28.0;
/// The widest the hint is, in points.
const HINT_WIDTH: f32 = 240.0;
/// About how tall an empty state is, to place it a little above the middle of the pane.
const HEIGHT: f32 = 140.0;

/// With no scene open.
pub(super) fn no_scene(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let hint = "Open a scene from Assets, or create one with File > New Scene";
    show(ui, rect, icons::SCENE, "No scene is open", hint);
}

/// With a scene that has no entity. The response is that of the whole area, for its context
/// menu and for models dropped on it.
pub(super) fn empty_scene(ui: &mut egui::Ui) -> Response {
    let rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(rect, Sense::click());
    let hint = "Add an entity with + or drop a model from Assets";
    show(ui, rect, icons::HIERARCHY, "This scene is empty", hint);
    response
}

/// With a search that matches no entity. Returns whether the user asked to clear the search.
pub(super) fn no_match(ui: &mut egui::Ui, search: &str) -> bool {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let title = format!("Nothing matches \u{201c}{search}\u{201d}");
    let mut clear = false;
    let inner = show(ui, rect, icons::SEARCH, &title, "");
    let builder = egui::UiBuilder::new().max_rect(inner).layout(centred());
    ui.scope_builder(builder, |ui| {
        clear = ui.link("Clear the search").clicked();
    });
    clear
}

fn centred() -> egui::Layout {
    egui::Layout::top_down(egui::Align::Center)
}

/// Draws an icon in a circle, a title and a hint in `rect`. Returns the space under them.
fn show(ui: &mut egui::Ui, rect: Rect, icon: char, title: &str, hint: &str) -> Rect {
    let top = rect.top() + ((rect.height() - HEIGHT) * 0.42).max(tokens::SPACE_24);
    let centre = egui::pos2(rect.center().x, top + CIRCLE_RADIUS);
    let painter = ui.painter();
    painter.circle_filled(centre, CIRCLE_RADIUS, tokens::BG_RAISED);
    let font = theme::icon_font(ICON_SIZE, false);
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        icon,
        font,
        tokens::TEXT_SECONDARY,
    );
    let below = rect.with_min_y(centre.y + CIRCLE_RADIUS + tokens::SPACE_12);
    let width = HINT_WIDTH
        .min(rect.width() - 2.0 * tokens::SPACE_16)
        .max(0.0);
    let text = Rect::from_center_size(
        egui::pos2(rect.center().x, below.center().y),
        egui::vec2(width, below.height()),
    );
    let builder = egui::UiBuilder::new().max_rect(text).layout(centred());
    let used = ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
        let title = RichText::new(title)
            .text_style(egui::TextStyle::Heading)
            .color(tokens::TEXT_PRIMARY);
        ui.add(egui::Label::new(title).wrap().selectable(false));
        if !hint.is_empty() {
            let hint = RichText::new(hint).color(tokens::TEXT_SECONDARY);
            ui.add(egui::Label::new(hint).wrap().selectable(false));
        }
    });
    text.with_min_y(used.response.rect.bottom() + tokens::SPACE_8)
}
