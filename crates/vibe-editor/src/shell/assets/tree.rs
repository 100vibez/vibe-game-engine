//! The folder tree of the Assets pane: rows of 24 points over the full width, each with the
//! caret of its subfolders, a folder icon in the folder colour, open when expanded, and the
//! folder's name. The folder the grid shows is selected.

mod disclosure;

use disclosure::Disclosure;
use egui::{Align2, Rect, Role, Sense, Ui, WidgetInfo};

use super::interact::{accept_file, entry_menu};
use super::scan::Folder;
use super::widgets::paint_icon;
use super::{Action, Content};
use crate::shell::icons;
use crate::shell::reveal::{reveal as reveal_row, Reveal};
use crate::shell::theme::{self, tokens};

/// The space at the left of a row of the first level, in points.
const ROW_PADDING: f32 = tokens::SPACE_4;
/// The width of the caret's column, in points.
const CARET_WIDTH: f32 = 16.0;
/// The size of the caret, in points.
const CARET_SIZE: f32 = 10.0;

/// Draws the content folder and the folders below it, down to the collapsed ones. The row of
/// the folder shown scrolls into view when it was just chosen.
pub(super) fn show(ui: &mut Ui, content: &mut Content, actions: &mut Vec<Action>) {
    let reveal = std::mem::take(&mut content.reveal);
    let content = &*content;
    egui::ScrollArea::vertical()
        .id_salt("assets_folder_tree")
        // A drag on a tile drags the asset or nothing; it does not scroll.
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR
                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut disclosure = Disclosure::begin(ui);
            row(
                ui,
                content,
                (&content.tree, 0),
                reveal,
                actions,
                &mut disclosure,
            );
            disclosure.show(ui);
        });
}

fn row<'a>(
    ui: &mut Ui,
    content: &Content,
    (folder, depth): (&'a Folder, usize),
    reveal: bool,
    actions: &mut Vec<Action>,
    disclosure: &mut Disclosure<'a>,
) {
    let path = &folder.entry.path;
    let expanded = content.expanded.contains(path) && !folder.folders.is_empty();
    let size = egui::vec2(ui.available_width(), tokens::ROW_HEIGHT);
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("assets_row", path)),
        Sense::click(),
    );
    let selected = content.current == *path;
    accept_file(&response, path, actions);
    response.context_menu(|ui| entry_menu(ui, &folder.entry, actions));
    let name = folder.entry.name.as_str();
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name));
    let left = rect.left() + ROW_PADDING + tokens::TREE_INDENT * depth as f32;
    if selected && reveal {
        reveal_row(ui, rect, Reveal::Middle);
    }
    if response.gained_focus() {
        reveal_row(ui, rect, Reveal::Near);
    }
    if ui.is_rect_visible(rect) {
        paint_row(ui, rect, &response, selected);
        let truncated = paint_folder(ui, rect, left, name, expanded);
        disclosure.observe(&response, name, truncated);
    }
    let toggled = caret(ui, folder, expanded, egui::pos2(left, rect.top()));
    if toggled || (response.double_clicked() && !folder.folders.is_empty()) {
        actions.push(Action::Toggle(path.clone()));
    } else if response.clicked() {
        actions.push(Action::Navigate(path.clone()));
    }
    if expanded {
        for child in &folder.folders {
            row(ui, content, (child, depth + 1), reveal, actions, disclosure);
        }
    }
}

/// The fill of a row: the selection with a bar of the accent at its left, or the hover fill.
fn paint_row(ui: &Ui, rect: Rect, response: &egui::Response, selected: bool) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0, tokens::SELECTION);
        let bar = Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        painter.rect_filled(bar, 0, tokens::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(rect, 0, tokens::BG_HOVER);
    }
    if response.has_focus() {
        let ring = egui::Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(rect, 0, ring, egui::StrokeKind::Inside);
    }
}

/// The folder icon, open when `expanded`, and the name, from `left` after the caret's column.
fn paint_folder(ui: &Ui, rect: Rect, left: f32, name: &str, expanded: bool) -> bool {
    let glyph = if expanded {
        icons::FOLDER_OPEN
    } else {
        icons::FOLDER
    };
    let icon_x = left + CARET_WIDTH + tokens::ICON_SIZE / 2.0;
    let centre = egui::pos2(icon_x, rect.center().y);
    paint_icon(ui, centre, glyph, tokens::KIND_FOLDER, true);
    let text_x = left + CARET_WIDTH + tokens::ICON_SIZE + tokens::SPACE_6;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = (rect.right() - tokens::SPACE_4 - text_x).max(0.0);
    let mut job =
        egui::text::LayoutJob::simple_singleline(name.to_owned(), font, tokens::TEXT_PRIMARY);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    let truncated = width == 0.0 || galley.elided;
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(text_x, top), galley, tokens::TEXT_PRIMARY);
    truncated
}

/// The caret that shows or hides the subfolders, at `min`. A folder with none gets its space
/// only. Returns whether it was clicked.
fn caret(ui: &mut Ui, folder: &Folder, expanded: bool, min: egui::Pos2) -> bool {
    if folder.folders.is_empty() {
        return false;
    }
    let rect = Rect::from_min_size(min, egui::vec2(CARET_WIDTH, tokens::ROW_HEIGHT));
    let id = ui.scope_id().with(("assets_caret", &folder.entry.path));
    let response = ui.interact(rect, id, Sense::click());
    let verb = if expanded { "Collapse" } else { "Expand" };
    response.widget_info(|| {
        let label = format!("{verb} {}", folder.entry.name);
        WidgetInfo::labeled(Role::Button, true, label)
    });
    let glyph = if expanded {
        icons::COLLAPSE
    } else {
        icons::EXPAND
    };
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        theme::icon_font(CARET_SIZE, true),
        colour,
    );
    response.clicked()
}

#[cfg(test)]
mod tests;
