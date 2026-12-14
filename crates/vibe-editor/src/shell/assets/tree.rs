//! The folder tree of the Assets pane.

use super::scan::Folder;
use super::{Action, Content};

/// Indentation of one tree level, in points.
const INDENT: f32 = 16.0;

/// Draws the content folder and the folders below it, down to the collapsed ones.
pub(super) fn show(ui: &mut egui::Ui, content: &Content, actions: &mut Vec<Action>) {
    egui::ScrollArea::both()
        .id_salt("assets_folder_tree")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            row(ui, content, &content.tree, 0, actions);
        });
}

fn row(
    ui: &mut egui::Ui,
    content: &Content,
    folder: &Folder,
    depth: usize,
    actions: &mut Vec<Action>,
) {
    let path = &folder.entry.path;
    let expanded = content.expanded.contains(path);
    {
        use crate::shell::theme::{self, ic};
        let selected = content.current == *path;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
        if selected {
            ui.painter().rect_filled(rect, 4, theme::SELECTION);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4, theme::BG_HOVER);
        }
        let x = rect.left() + 6.0 + INDENT * depth as f32;
        let mid = rect.center().y;
        if !folder.folders.is_empty() {
            let caret = if expanded { ic::COLLAPSE } else { ic::EXPAND };
            ui.painter().text(
                egui::pos2(x, mid),
                egui::Align2::LEFT_CENTER,
                caret.to_string(),
                egui::FontId::new(10.0, theme::icons()),
                theme::TEXT_2,
            );
        }
        let glyph = if expanded {
            ic::FOLDER_OPEN
        } else {
            ic::FOLDER
        };
        ui.painter().text(
            egui::pos2(x + 14.0, mid),
            egui::Align2::LEFT_CENTER,
            glyph.to_string(),
            egui::FontId::new(15.0, theme::icons_fill()),
            theme::FOLDER,
        );
        ui.painter().text(
            egui::pos2(x + 36.0, mid),
            egui::Align2::LEFT_CENTER,
            folder.entry.name.as_str(),
            egui::FontId::proportional(12.5),
            theme::TEXT,
        );
        if response.clicked() {
            if !folder.folders.is_empty()
                && response
                    .interact_pointer_pos()
                    .is_some_and(|p| p.x < x + 12.0)
            {
                actions.push(Action::Toggle(path.clone()));
            } else {
                actions.push(Action::Navigate(path.clone()));
            }
        }
    }
    if expanded {
        for child in &folder.folders {
            row(ui, content, child, depth + 1, actions);
        }
    }
}

/// The arrow that hides or shows the subfolders. A folder with none gets its space.
fn arrow(ui: &mut egui::Ui, folder: &Folder, expanded: bool, actions: &mut Vec<Action>) {
    let size = egui::Vec2::splat(ui.spacing().icon_width);
    if folder.folders.is_empty() {
        ui.allocate_exact_size(size, egui::Sense::hover());
        return;
    }
    let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let verb = if expanded { "Collapse" } else { "Expand" };
    response.widget_info(|| {
        let label = format!("{verb} {}", folder.entry.name);
        egui::WidgetInfo::labeled(egui::Role::Button, true, label)
    });
    let openness = if expanded { 1.0 } else { 0.0 };
    egui::collapsing_header::paint_default_icon(ui, openness, &response);
    if response.clicked() {
        actions.push(Action::Toggle(folder.entry.path.clone()));
    }
}
