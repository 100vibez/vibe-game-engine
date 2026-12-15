//! A row of the list of recent projects: the project's picture, its name, its folder cut in
//! the middle to fit, when it was last opened, and a button that removes it from the list.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Galley, Rect, Role, Sense, Stroke, Ui, WidgetInfo,
};

use super::fit;
use crate::recent_projects::{format_relative_time, RecentProject};
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of a row, in points.
pub(super) const HEIGHT: f32 = 56.0;
/// The size of a project's picture, in points.
const PICTURE_SIZE: f32 = 36.0;
/// The size of the letters of a picture, in points.
const INITIALS_SIZE: f32 = 14.0;
/// The width of the button that removes a project from the list, in points.
const REMOVE_WIDTH: f32 = 26.0;
/// The width of the selection's bar at the left, in points.
const SELECTION_BAR: f32 = 2.0;
/// How far the name's line is above the middle of the row, and the folder's below, in points.
const LINE_OFFSET: f32 = 9.0;
/// The word beside the name of a project whose folder is gone.
const MISSING: &str = "Missing";

/// How a row is drawn.
pub(super) struct Look {
    pub selected: bool,
    /// The colour of the project's picture.
    pub colour: Color32,
    pub missing: bool,
    /// Every second row has a faint stripe.
    pub stripe: bool,
}

/// What the user did with a row.
pub(super) enum RowEvent {
    Select,
    Open,
    Forget,
}

/// Draws `project` in `rect`.
pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    project: &RecentProject,
    look: &Look,
) -> Option<RowEvent> {
    let id = ui.scope_id().with(("recent_project", &project.path));
    let response = ui.interact(rect, id, Sense::click());
    let name = project.name.as_str();
    response.widget_info(|| WidgetInfo::selected(Role::ListItem, true, look.selected, name));
    paint_background(ui, rect, look, response.hovered());
    let inner = rect.shrink2(vec2(tokens::SPACE_12, 0.0));
    picture(ui, inner.left_center(), name, look);
    let remove_shown = response.hovered() || look.selected || look.missing;
    let remove_rect = Rect::from_center_size(
        pos2(inner.right() - REMOVE_WIDTH / 2.0, rect.center().y),
        vec2(REMOVE_WIDTH, tokens::ROW_HEIGHT),
    );
    let text_left = inner.left() + PICTURE_SIZE + tokens::SPACE_12;
    let time_right = remove_rect.left() - tokens::SPACE_8;
    let name_line = pos2(text_left, rect.center().y - LINE_OFFSET);
    let time_left = time(ui, id, pos2(time_right, name_line.y), project);
    name_and_chip(ui, id, name_line, name, time_left - tokens::SPACE_16, look);
    path(ui, id, rect, text_left, time_right, project, look.missing);
    let mut event = None;
    if remove_shown && remove_button(ui, id, remove_rect, name).clicked() {
        event = Some(RowEvent::Forget);
    }
    if response.double_clicked() {
        event = Some(RowEvent::Open);
    } else if response.clicked() {
        event = event.or(Some(RowEvent::Select));
    }
    response.context_menu(|ui| {
        if ui.button("Open").clicked() {
            event = Some(RowEvent::Open);
        }
        if ui.button("Remove from List").clicked() {
            event = Some(RowEvent::Forget);
        }
    });
    event
}

fn paint_background(ui: &Ui, rect: Rect, look: &Look, hovered: bool) {
    let fill = if look.selected {
        Some(tokens::SELECTION)
    } else if hovered {
        Some(tokens::BG_HOVER)
    } else if look.stripe {
        Some(tokens::BG_STRIPE)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, tokens::RADIUS_FIELD, fill);
    }
    if look.selected {
        let bar = Rect::from_min_size(rect.min, vec2(SELECTION_BAR, rect.height()));
        ui.painter().rect_filled(bar, 0.0, tokens::ACCENT);
    }
}

/// The picture of a project: its initials on a tile of its colour, grey when its folder is
/// gone.
fn picture(ui: &Ui, left_centre: egui::Pos2, name: &str, look: &Look) {
    let tile = Rect::from_min_size(
        pos2(left_centre.x, left_centre.y - PICTURE_SIZE / 2.0),
        vec2(PICTURE_SIZE, PICTURE_SIZE),
    );
    let (fill, text) = if look.missing {
        (tokens::BG_RAISED, tokens::TEXT_DISABLED)
    } else {
        (look.colour, tokens::TEXT_ON_KIND)
    };
    let painter = ui.painter();
    painter.rect_filled(tile, tokens::RADIUS_MENU, fill);
    painter.text(
        tile.center(),
        Align2::CENTER_CENTER,
        fit::initials(name),
        FontId::new(INITIALS_SIZE, theme::semibold()),
        text,
    );
}

/// The name, cut at its end when it is too long, and the word "Missing" after the name of
/// a project whose folder is gone.
fn name_and_chip(
    ui: &Ui,
    id: egui::Id,
    left_centre: egui::Pos2,
    name: &str,
    right: f32,
    look: &Look,
) {
    let chip_width = if look.missing { 80.0 } else { 0.0 };
    let width = (right - left_centre.x - chip_width).max(0.0);
    let colour = if look.missing {
        tokens::TEXT_SECONDARY
    } else {
        tokens::TEXT_PRIMARY
    };
    let font = FontId::new(theme::BODY_SIZE, theme::medium());
    let galley = line(ui, name, font, colour, width);
    let top = left_centre.y - galley.size().y / 2.0;
    let name_right = left_centre.x + galley.size().x;
    ui.painter()
        .galley(pos2(left_centre.x, top), galley, colour);
    if !look.missing {
        return;
    }
    let icon_centre = pos2(name_right + tokens::SPACE_8 + 7.0, left_centre.y);
    let painter = ui.painter();
    painter.text(
        icon_centre,
        Align2::CENTER_CENTER,
        icons::WARNING,
        theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        tokens::STATE_WARNING,
    );
    let word = painter.text(
        pos2(icon_centre.x + 7.0 + tokens::SPACE_4, left_centre.y),
        Align2::LEFT_CENTER,
        MISSING,
        FontId::proportional(theme::SMALL_SIZE),
        tokens::STATE_WARNING,
    );
    let chip = ui.interact(word, id.with("missing"), Sense::hover());
    chip.widget_info(|| WidgetInfo::labeled(Role::Label, true, MISSING));
    chip.on_hover_text("No project is in this folder any more");
}

/// The folder of the project in small text, cut in its middle to fit. Its accessible name
/// is the whole path.
fn path(
    ui: &Ui,
    id: egui::Id,
    row: Rect,
    left: f32,
    right: f32,
    project: &RecentProject,
    missing: bool,
) {
    let full = project.path.display().to_string();
    let font = FontId::proportional(theme::SMALL_SIZE);
    let shown = fit::middle_ellipsis(ui.painter(), &full, &font, (right - left).max(0.0));
    let colour = if missing {
        tokens::TEXT_DISABLED
    } else {
        tokens::TEXT_SECONDARY
    };
    let drawn = ui.painter().text(
        pos2(left, row.center().y + LINE_OFFSET),
        Align2::LEFT_CENTER,
        shown,
        font,
        colour,
    );
    let label = ui.interact(drawn, id.with("path"), Sense::hover());
    label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &full));
    label.on_hover_text(&full);
}

/// When the project was last opened, right-aligned at `right_centre`. Returns its left.
fn time(ui: &Ui, id: egui::Id, right_centre: egui::Pos2, project: &RecentProject) -> f32 {
    let text = format_relative_time(project.last_opened);
    let drawn = ui.painter().text(
        right_centre,
        Align2::RIGHT_CENTER,
        &text,
        FontId::proportional(theme::SMALL_SIZE),
        tokens::TEXT_SECONDARY,
    );
    let label = ui.interact(drawn, id.with("time"), Sense::hover());
    label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    drawn.left()
}

/// The button that removes the project from the list.
fn remove_button(ui: &Ui, id: egui::Id, rect: Rect, name: &str) -> egui::Response {
    let response = ui.interact(rect, id.with("remove"), Sense::click());
    let accessible = format!("Remove {name} from the list");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &accessible));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_ACTIVE);
    }
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::CLOSE,
        theme::icon_font(tokens::ICON_SIZE, false),
        colour,
    );
    if response.has_focus() {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(rect, tokens::RADIUS_FIELD, ring, egui::StrokeKind::Inside);
    }
    response.on_hover_text("Remove from the list (Delete)")
}

/// `text` on one line, cut at its end to fit `width`.
fn line(ui: &Ui, text: &str, font: FontId, colour: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}
